// 動画を見ながらの編集(2026-12-05): マウスで掴んで動かすタイムライン、映像への効果の即時表示、テロップのドラッグ。
// 状態は editor.js が持つ。ここは表示と操作の入口だけで、`api` を通して読み書きする。

const $ = (id) => document.getElementById(id);
const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
const round2 = (v) => Math.round(v * 100) / 100;

const FONT = (size) => `700 ${size}px "Noto Sans JP Bundled", system-ui, sans-serif`;

/** テロップの中心位置(画面に対する割合)。数値の指定が無ければ「上・中央・下」から決める。 */
export function titleAnchor(t) {
  const y = t.position === "top" ? 0.12 : t.position === "middle" ? 0.5 : 0.88;
  return { x: Number.isFinite(t.x) ? t.x : 0.5, y: Number.isFinite(t.y) ? t.y : y };
}

/** テロップを描く(プレビューと書き出しで同じ関数を使うので、見たとおりに焼き込まれる)。戻り値は描いた範囲。 */
export function drawTitle(g, t, width, height) {
  const size = Math.max(4, (height * t.sizePercent) / 100);
  g.font = FONT(size);
  g.textAlign = "center";
  g.textBaseline = "middle";
  g.lineJoin = "round";
  const lines = [];
  for (const raw of t.text.split("\n")) {
    let line = "";
    for (const ch of raw) {
      if (line && g.measureText(line + ch).width > width * 0.92) { lines.push(line); line = ""; }
      line += ch;
    }
    lines.push(line);
  }
  const lh = size * 1.3, block = lines.length * lh, a = titleAnchor(t);
  const cx = a.x * width, top = a.y * height - block / 2;
  g.lineWidth = Math.max(1, size * 0.16);
  g.strokeStyle = "rgba(0,0,0,0.85)";
  g.fillStyle = t.color;
  let widest = 0;
  lines.forEach((l, i) => {
    const y = top + lh * (i + 0.5);
    g.strokeText(l, cx, y);
    g.fillText(l, cx, y);
    widest = Math.max(widest, g.measureText(l).width);
  });
  return { x: cx - widest / 2, y: top, w: widest, h: block };
}

/** ffmpegの`eq`と同じ計算を、2段の色の行列にする。1段目でYUVの値にして明るさ等を掛け(値の頭打ちも
 *  ffmpegと同じくYUVの段で起きる)、2段目でRGBへ戻す。heightで色の規格(709 / 601)を選ぶ。 */
export function eqMatrix(c, height) {
  const [kr, kb] = height >= 720 ? [0.2126, 0.0722] : [0.299, 0.114];
  const k = [kr, 1 - kr - kb, kb];
  const luma = [...k.map((v) => (c.contrast * 219 * v) / 255), 0, (c.contrast * (16 - 127.5) + 127.5) / 255 + c.brightness];
  const chroma = (axis, kk) => [...k.map((v, j) => (c.saturation * 224 * ((j === axis ? 1 : 0) - v)) / (255 * 2 * (1 - kk))), 0, 128 / 255];
  const y = 255 / 219, pr = (255 / 224) * 2 * (1 - kr), pb = (255 / 224) * 2 * (1 - kb);
  const gr = (-pr * kr) / k[1], gb = (-pb * kb) / k[1];
  const row = (u, v) => [y, u, v, 0, -(16 / 255) * y - (128 / 255) * (u + v)];
  const matrix = (rows) => [...rows.flat(), 0, 0, 0, 1, 0].map((n) => +n.toFixed(6)).join(" ");
  return {
    toYuv: matrix([luma, chroma(2, kb), chroma(0, kr)]),
    toRgb: matrix([row(0, pr), row(gb, gr), row(pb, 0)]),
    black: Math.max(0, Math.min(1, (luma[4] - 16 / 255) * y)),
  };
}

const adjusted = (c) => c.brightness !== 0 || c.contrast !== 1 || c.saturation !== 1;

export function initVisual(api) {
  const stage = $("ed-stage"), overlay = $("ed-overlay"), track = $("ed-tl");
  const video = $("ed-video"), frame = $("ed-frame");
  let view = { from: 0, to: 1 };
  let drag = null;     // タイムライン上の操作
  let titleDrag = null;
  let boxes = [];      // いま映像上に出ているテロップの範囲

  // ── 映像: 書き出しと同じ縦横比の枠、回転・反転・色をその場で表示 ──
  function drawStage() {
    const c = api.clip();
    if (!c) return;
    const [ow, oh] = api.outputSize();
    stage.style.aspectRatio = `${ow} / ${oh}`;
    stage.style.maxWidth = `${Math.round((420 * ow) / oh)}px`;
    const w = stage.clientWidth, h = stage.clientHeight;
    if (!w || !h) return;
    const turned = c.rotate === 90 || c.rotate === 270;
    for (const el of [video, frame]) {
      el.style.width = `${turned ? h : w}px`;
      el.style.height = `${turned ? w : h}px`;
      el.style.left = `${(w - (turned ? h : w)) / 2}px`;
      el.style.top = `${(h - (turned ? w : h)) / 2}px`;
      el.style.transform = `${c.flipH ? "scaleX(-1) " : ""}rotate(${c.rotate}deg)`;
      // 動いている間は、書き出し(ffmpegのeq)と同じ計算の行列で表示する。停止すると本物の1コマに置き換える。
      el.style.filter = adjusted(c) ? "url(#ed-eq)" : "none";
    }
    const m = eqMatrix(c, c.height || oh);
    $("ed-eq-yuv").setAttribute("values", m.toYuv);
    $("ed-eq-rgb").setAttribute("values", m.toRgb);
    // 黒帯にも書き出しと同じ明るさの変化を出す。
    stage.style.background = adjusted(c) ? `rgb(${[0, 0, 0].map(() => Math.round(m.black * 255)).join(",")})` : "";
    drawExact(c);
    drawTitles(w, h);
  }

  // ── 停止中は、書き出しと同じ処理で作った1コマに自動で置き換える ──
  const exact = $("ed-exact"), exactState = $("ed-exact-state");
  let exactKey = "", exactTimer = 0;
  function drawExact(c) {
    const fps = c.fps || 30, n = Math.floor(api.pos() * fps + 1e-3);
    const on = $("ed-exact-on").checked && adjusted(c) && !api.playing() && !drag;
    const [w, h] = api.outputSize();
    const key = on ? [c.path, n, c.rotate, c.flipH, c.brightness, c.contrast, c.saturation, w, h].join("|") : "";
    if (key === exactKey) return;
    exactKey = key;
    clearTimeout(exactTimer);
    exact.hidden = true;
    exactState.textContent = "";
    if (!on) return;
    exactTimer = setTimeout(async () => {
      exactState.textContent = "色を確認中... / Checking colour...";
      try {
        const src = await api.exactFrame(Math.max(0, n / fps - 0.001));
        if (exactKey !== key) return;
        exact.onloadeddata = () => {
          if (exactKey !== key) return;
          exact.hidden = false;
          exactState.textContent = "書き出しと同じ色を表示中 / Showing the exported colour";
        };
        exact.src = src;
      } catch (e) {
        if (exactKey === key) exactState.textContent = `近似の色を表示中 / Approximate colour: ${e}`;
      }
    }, 350);
  }
  $("ed-exact-on").addEventListener("change", () => drawStage());

  function drawTitles(w = stage.clientWidth, h = stage.clientHeight) {
    const ratio = window.devicePixelRatio || 1;
    overlay.width = Math.round(w * ratio);
    overlay.height = Math.round(h * ratio);
    const g = overlay.getContext("2d");
    g.scale(ratio, ratio);
    const now = api.outputTime();
    boxes = [];
    if (now === null) return;
    api.titles().forEach((t, i) => {
      if (now < t.startSecs || now > t.endSecs) return;
      const b = drawTitle(g, t, w, h);
      boxes.push({ ...b, i });
      if (titleDrag && titleDrag.i === i) { g.strokeStyle = "#4a8cff"; g.lineWidth = 1; g.strokeRect(b.x - 4, b.y - 2, b.w + 8, b.h + 4); }
    });
  }

  const point = (e, el) => { const r = el.getBoundingClientRect(); return { x: e.clientX - r.left, y: e.clientY - r.top, w: r.width, h: r.height }; };
  const hit = (p) => [...boxes].reverse().find((b) => p.x >= b.x - 6 && p.x <= b.x + b.w + 6 && p.y >= b.y - 4 && p.y <= b.y + b.h + 4);

  overlay.addEventListener("pointerdown", (e) => {
    const p = point(e, overlay), b = hit(p);
    if (!b) { api.togglePlay(); return; }
    const a = titleAnchor(api.titles()[b.i]);
    titleDrag = { i: b.i, dx: a.x * p.w - p.x, dy: a.y * p.h - p.y };
    overlay.setPointerCapture(e.pointerId);
    drawTitles();
  });
  overlay.addEventListener("pointermove", (e) => {
    const p = point(e, overlay);
    if (!titleDrag) { overlay.style.cursor = hit(p) ? "move" : "pointer"; return; }
    const t = api.titles()[titleDrag.i];
    t.x = Math.round(clamp((p.x + titleDrag.dx) / p.w, 0, 1) * 1000) / 1000;
    t.y = Math.round(clamp((p.y + titleDrag.dy) / p.h, 0, 1) * 1000) / 1000;
    drawTitles();
  });
  const endTitle = () => { if (titleDrag) { titleDrag = null; api.commit(); } };
  overlay.addEventListener("pointerup", endTitle);
  overlay.addEventListener("pointercancel", endTitle);

  // ── タイムライン ──
  function updateView() {
    const c = api.clip();
    if (!c) return;
    const span = Number($("ed-zoom").value) || c.durationSecs;
    if (span >= c.durationSecs) { view = { from: 0, to: c.durationSecs }; return; }
    const at = api.pos();
    if (drag) return; // 掴んでいる間は目盛りを動かさない
    if (view.to - view.from !== span || at < view.from || at > view.to) {
      const from = clamp(at - span / 2, 0, c.durationSecs - span);
      view = { from, to: from + span };
    }
  }

  const percent = (t) => ((t - view.from) / (view.to - view.from)) * 100;
  function place(el, from, to) {
    const a = clamp(percent(from), 0, 100), b = clamp(percent(to), 0, 100);
    el.style.left = `${a}%`;
    el.style.width = `${Math.max(0, b - a)}%`;
  }
  function handle(el, t) {
    const p = percent(t);
    el.hidden = p < -0.01 || p > 100.01;
    el.style.left = `${clamp(p, 0, 100)}%`;
  }

  function drawTimeline() {
    const c = api.clip();
    if (!c) return;
    updateView();
    place($("tl-range"), c.startSecs, c.endSecs);
    handle($("tl-start"), c.startSecs);
    handle($("tl-end"), c.endSecs);
    handle($("tl-play"), api.pos());
    const sel = api.selection();
    for (const id of ["tl-sel", "tl-sel-from", "tl-sel-to"]) $(id).hidden = !sel;
    if (sel) {
      place($("tl-sel"), sel[0], sel[1]);
      handle($("tl-sel-from"), sel[0]);
      handle($("tl-sel-to"), sel[1]);
    }
    const ruler = $("ed-ruler");
    ruler.textContent = "";
    for (let i = 0; i <= 4; i++) {
      const s = document.createElement("span");
      s.textContent = api.format(view.from + ((view.to - view.from) * i) / 4);
      ruler.appendChild(s);
    }
  }

  const timeAt = (e) => {
    const p = point(e, track), c = api.clip();
    const t = view.from + clamp(p.x / p.w, 0, 1) * (view.to - view.from);
    const fps = c.fps || 30;
    return clamp(round2(Math.round(t * fps) / fps), 0, c.durationSecs); // コマの位置にそろえる
  };

  function apply(e) {
    const c = api.clip(), t = timeAt(e);
    if (drag.kind === "start") { c.startSecs = round2(clamp(t, 0, c.endSecs - 0.1)); api.seek(c.startSecs); }
    else if (drag.kind === "end") { c.endSecs = round2(clamp(t, c.startSecs + 0.1, c.durationSecs)); api.seek(c.endSecs); }
    else if (drag.kind === "sel-from" || drag.kind === "sel-to" || drag.kind === "new") {
      if (drag.kind === "new" && Math.abs(e.clientX - drag.x) < 5) { api.seek(t); return; }
      const other = drag.anchor;
      api.setSelection(Math.min(t, other), Math.max(t, other));
      api.seek(t);
    } else api.seek(t);
    api.syncInputs();
  }

  track.addEventListener("pointerdown", (e) => {
    if (!api.clip() || e.button !== 0) return;
    const id = e.target.id, sel = api.selection();
    const kind = { "tl-start": "start", "tl-end": "end", "tl-play": "play", "tl-sel-from": "sel-from", "tl-sel-to": "sel-to" }[id] || "new";
    drag = { kind, x: e.clientX, anchor: kind === "sel-from" ? sel[1] : kind === "sel-to" ? sel[0] : timeAt(e) };
    track.setPointerCapture(e.pointerId);
    track.focus();
    if (kind === "new") { api.setSelection(null); api.seek(drag.anchor); }
    e.preventDefault();
  });
  track.addEventListener("pointermove", (e) => { if (drag) apply(e); });
  const endDrag = () => {
    if (!drag) return;
    const kind = drag.kind;
    drag = null;
    if (kind === "start" || kind === "end") api.commit(); // 放したときに1回だけ記録(元に戻すは1回分)
    else { drawTimeline(); drawFrames(); }
  };
  track.addEventListener("pointerup", endDrag);
  track.addEventListener("pointercancel", endDrag);

  const step = (e, frames) => {
    const c = api.clip();
    if (c) api.seek(api.pos() + (e.shiftKey ? frames : frames / (c.fps || 30)));
  };
  track.addEventListener("wheel", (e) => { e.preventDefault(); step(e, e.deltaY > 0 ? 1 : -1); }, { passive: false });
  track.addEventListener("keydown", (e) => {
    const key = e.key.toLowerCase();
    if (key === "arrowleft") step(e, -1);
    else if (key === "arrowright") step(e, 1);
    else if (key === "i") api.setStartHere();
    else if (key === "o") api.setEndHere();
    else if (key === " ") api.togglePlay();
    else return;
    e.preventDefault();
    e.stopPropagation(); // 再生タブ用のショートカットへ渡さない
  });
  $("ed-zoom").addEventListener("change", () => { view = { from: 0, to: 0 }; drawTimeline(); });

  // ── 時刻の入力欄: 上下キーで1コマ(Shiftで1秒)ずつ増減し、その位置の映像を表示 ──
  for (const id of ["ed-start", "ed-end", "ed-cut-from", "ed-cut-to", "ed-goto"]) {
    $(id).addEventListener("keydown", (e) => {
      if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
      const c = api.clip(), v = api.parse(e.target.value);
      if (!c) return;
      e.preventDefault();
      const next = clamp((Number.isFinite(v) ? v : api.pos()) + (e.key === "ArrowUp" ? 1 : -1) * (e.shiftKey ? 1 : 1 / (c.fps || 30)), 0, c.durationSecs);
      e.target.value = api.format(next);
      if (id !== "ed-goto") e.target.dispatchEvent(new Event("change"));
      api.seek(next);
    });
  }

  // ── 前後のコマを静止画で並べる(見比べて切る位置を決める) ──
  let framesTimer = 0, framesKey = "";
  function drawFrames() {
    const box = $("ed-frames"), c = api.clip();
    box.hidden = !$("ed-frames-on").checked;
    if (!c || box.hidden) return;
    const fps = c.fps || 30, at = Math.round(api.pos() * fps);
    const key = `${c.path}|${at}|${c.startSecs}|${c.endSecs}`;
    if (key === framesKey) return;
    clearTimeout(framesTimer);
    if (api.playing() || drag) return; // 動いている間は作らない
    framesTimer = setTimeout(async () => {
      framesKey = key;
      const last = Math.max(0, Math.ceil(c.durationSecs * fps) - 1);
      const times = [-3, -2, -1, 0, 1, 2, 3].map((d) => at + d).filter((n) => n >= 0 && n <= last).map((n) => n / fps);
      try {
        const files = await Promise.all(times.map((t) => api.frame(c.path, Math.max(0, t - 0.001))));
        if (framesKey !== key) return;
        box.textContent = "";
        times.forEach((t, i) => {
          const b = document.createElement("button"), img = document.createElement("img"), label = document.createElement("span");
          b.type = "button";
          const used = t >= c.startSecs - 0.001 && t < c.endSecs - 0.001;
          b.className = `${Math.round(t * fps) === at ? "now " : ""}${used ? "" : "unused"}`;
          b.title = used ? "このコマへ移動 / Jump here" : "このコマは使いません(範囲の外) / Outside the range";
          img.src = files[i];
          img.alt = "";
          label.textContent = api.format(t);
          b.append(img, label);
          b.addEventListener("click", () => api.seek(t));
          box.appendChild(b);
        });
      } catch (_) { framesKey = ""; }
    }, 250);
  }
  $("ed-frames-on").addEventListener("change", () => { framesKey = ""; drawFrames(); });

  new ResizeObserver(() => { drawStage(); drawTimeline(); }).observe(stage);
  document.fonts.load(FONT(32), "あA").then(drawStage).catch(() => {});

  return { draw() { drawStage(); drawTimeline(); drawFrames(); } };
}
