// 動画編集タブ(2026-12-04): クリップを並べて切り出し・加工し、1本の動画に書き出す。
// 書き出しの本体は src-tauri/src/engine/editor.rs。テロップはここで透明PNGにして渡す(同梱の日本語フォントを使う)。
import { drawTitle, initVisual, titleAnchor } from "./editor-visual.js";

const { invoke, convertFileSrc } = window.__TAURI__.core;
const dialog = window.__TAURI__.dialog;

const $ = (id) => document.getElementById(id);
const VIDEO_EXT = ["mp4", "mkv", "avi", "mov", "webm", "mpg", "mpeg", "vob", "m2ts", "ts", "wmv", "m4v"];
const AUDIO_EXT = ["mp3", "wav", "flac", "aac", "m4a", "ogg", "opus"];
const KEY = "open-media.editor";

let state = { clips: [], titles: [], bgm: "" };
let selected = -1;
let exporting = false;
let previewToken = 0;
let playUntil = null;
let visual = null;
let playingAll = false;
let previewing = false;
let frameMode = false; // WebViewで再生できない形式は、静止画を1コマずつ作って表示する(全体の変換はしない)
let framePos = 0;
let frameTimer = 0;
let history = [];
let lastSaved = "";
// WebViewでそのまま開いてみる形式(開けなければ静止画表示に切り替える)
const DIRECT_EXT = ["mp4", "webm", "m4v", "mov", "mkv"];
const AUDIO_FORMATS = {
  mp3: { ext: "mp3", rates: [44100, 48000], depths: [], kbps: [320, 256, 192, 128] },
  wav: { ext: "wav", rates: [44100, 48000, 88200, 96000, 176400, 192000, 352800, 384000], depths: [[16, "16bit"], [24, "24bit"], [32, "32bit整数 / 32-bit int"], [33, "32bit浮動小数点 / 32-bit float"]], kbps: [] },
  flac: { ext: "flac", rates: [44100, 48000, 88200, 96000, 176400, 192000, 352800, 384000], depths: [[16, "16bit"], [24, "24bit"]], kbps: [] },
  alac: { ext: "m4a", rates: [44100, 48000, 88200, 96000, 176400, 192000], depths: [[16, "16bit"], [24, "24bit"]], kbps: [] },
  aac: { ext: "m4a", rates: [44100, 48000, 88200, 96000], depths: [], kbps: [320, 256, 192, 128] },
  opus: { ext: "opus", rates: [48000], depths: [], kbps: [320, 256, 192, 128] },
};

const video = $("ed-video");
const status = (m) => { $("ed-status").textContent = m; };
const baseName = (p) => p.split(/[\\/]/).pop();
const num = (id, fallback) => { const v = parseFloat($(id).value); return Number.isFinite(v) ? v : fallback; };

export function fmtTime(s) {
  const t = Math.max(0, Math.round(s * 100));
  const h = Math.floor(t / 360000), m = Math.floor(t / 6000) % 60, sec = (t % 6000) / 100;
  return `${h ? h + ":" : ""}${String(m).padStart(h ? 2 : 1, "0")}:${sec.toFixed(2).padStart(5, "0")}`;
}
export function parseTime(text) {
  const parts = String(text).trim().split(":");
  if (!parts.length || parts.length > 3 || parts.some((p) => !/^\d+(\.\d+)?$/.test(p))) return NaN;
  return parts.reduce((a, p) => a * 60 + Number(p), 0);
}

const clipLength = (c) => Math.max(0, (c.endSecs - c.startSecs) / c.speed);
function totalLength() {
  const t = state.clips.length > 1 ? num("ed-transition", 0) : 0;
  return state.clips.reduce((a, c) => a + clipLength(c), 0) - t * Math.max(0, state.clips.length - 1);
}

function persist() {
  const now = JSON.stringify(state);
  if (lastSaved && now !== lastSaved) {
    history.push(lastSaved);
    if (history.length > 50) history.shift();
  }
  lastSaved = now;
  $("ed-undo").disabled = !history.length;
  try { localStorage.setItem(KEY, now); } catch (_) { /* 保存できなくても動く */ }
}

function undo() {
  const prev = history.pop();
  if (!prev) return;
  state = JSON.parse(prev);
  lastSaved = prev;
  select(Math.min(Math.max(selected, 0), state.clips.length - 1));
  status("元に戻しました / Undone");
}

function button(text, title, onClick, disabled = false) {
  const b = document.createElement("button");
  b.type = "button";
  b.textContent = text;
  b.title = title;
  b.disabled = disabled;
  b.addEventListener("click", (e) => { e.stopPropagation(); onClick(); });
  return b;
}

function move(i, d) {
  const j = i + d;
  [state.clips[i], state.clips[j]] = [state.clips[j], state.clips[i]];
  if (selected === i) selected = j; else if (selected === j) selected = i;
  render();
}

function renderList() {
  const ul = $("ed-clips");
  ul.textContent = "";
  state.clips.forEach((c, i) => {
    const li = document.createElement("li");
    li.className = "ed-clip" + (i === selected ? " selected" : "");
    const name = button(`${i + 1}. ${baseName(c.path)}`, c.path, () => select(i));
    name.className = "ed-name";
    const info = document.createElement("span");
    info.textContent = `${fmtTime(c.startSecs)} → ${fmtTime(c.endSecs)}(${fmtTime(clipLength(c))})`;
    li.append(
      name, info,
      button("↑", "上へ / Up", () => move(i, -1), i === 0),
      button("↓", "下へ / Down", () => move(i, 1), i === state.clips.length - 1),
      button("複製 / Copy", "複製 / Duplicate", () => { state.clips.splice(i + 1, 0, { ...c }); render(); }),
      button("削除 / Delete", "一覧から外す(元のファイルは消えません) / Remove from list (file is kept)", () => {
        state.clips.splice(i, 1);
        if (selected >= state.clips.length) selected = state.clips.length - 1;
        else if (i < selected) selected -= 1;
        render();
        select(selected);
      }),
    );
    ul.appendChild(li);
  });
  $("ed-total").textContent = state.clips.length
    ? `完成動画の長さ / Total: ${fmtTime(totalLength())}(${state.clips.length} クリップ / clips)`
    : "「動画を追加」から始めてください。 / Start with “Add videos”.";
  const busy = exporting || previewing || !state.clips.length;
  $("ed-export").disabled = busy;
  $("ed-a-export").disabled = busy;
  $("ed-l-export").disabled = busy;
  $("ed-l-predict").disabled = busy;
  for (const id of ["ed-play-head", "ed-play-tail", "ed-play-range"]) $(id).disabled = exporting || previewing;
  $("ed-play-join").disabled = exporting || previewing || selected < 0 || selected >= state.clips.length - 1;
}

function renderForm() {
  const c = state.clips[selected];
  $("ed-panel").hidden = !c;
  if (!c) return;
  $("ed-start").value = fmtTime(c.startSecs);
  $("ed-end").value = fmtTime(c.endSecs);
  for (const [id, k] of [["ed-speed", "speed"], ["ed-volume", "volume"], ["ed-rotate", "rotate"], ["ed-brightness", "brightness"], ["ed-contrast", "contrast"], ["ed-saturation", "saturation"]]) $(id).value = String(c[k]);
  $("ed-flip").checked = c.flipH;
  $("ed-seek").max = String(c.durationSecs);
  drawPosition();
}

function renderTitles() {
  const ul = $("ed-titles");
  ul.textContent = "";
  state.titles.forEach((t, i) => {
    const li = document.createElement("li");
    li.className = "ed-clip";
    const span = document.createElement("span");
    span.textContent = `「${t.text}」`;
    const field = (label, value, size, apply) => {
      const l = document.createElement("label"), input = document.createElement("input");
      input.type = "text";
      input.size = size;
      input.value = value;
      input.addEventListener("change", () => { if (!apply(input.value)) status("値が不正です / Invalid value"); render(); });
      l.append(label, input);
      return l;
    };
    const a = titleAnchor(t);
    const time = (key) => (v) => { const x = parseTime(v), next = { startSecs: t.startSecs, endSecs: t.endSecs, [key]: x }; if (!(next.endSecs > next.startSecs)) return false; t[key] = x; return true; };
    const part = (key, lo, hi, scale) => (v) => { const x = Number(v); if (v.trim() === "" || !(x >= lo && x <= hi)) return false; t[key] = x / scale; return true; };
    li.append(
      span,
      field("開始 / From ", fmtTime(t.startSecs), 7, time("startSecs")),
      field("終了 / To ", fmtTime(t.endSecs), 7, time("endSecs")),
      field("X% ", (a.x * 100).toFixed(1), 4, part("x", 0, 100, 100)),
      field("Y% ", (a.y * 100).toFixed(1), 4, part("y", 0, 100, 100)),
      field("大きさ% / Size ", String(t.sizePercent), 3, part("sizePercent", 2, 30, 1)),
      button("削除 / Delete", "テロップを削除 / Remove title", () => { state.titles.splice(i, 1); render(); }),
    );
    ul.appendChild(li);
  });
}

function render() {
  renderList();
  renderForm();
  renderTitles();
  visual?.draw();
  $("ed-bgm-name").textContent = state.bgm ? baseName(state.bgm) : "なし / none";
  persist();
}

// 直接再生できない形式は、再生している間だけ一区間ずつ代わりの動画を作って流す(proxy)。
let proxy = null;
const PROXY_SECS = 10;
const getPos = () => (proxy?.ready ? proxy.from + video.currentTime : frameMode ? framePos : video.currentTime);
const isPlaying = () => (frameMode ? Boolean(proxy) : !video.paused);

function stopProxy(at) {
  if (!proxy) return;
  framePos = at ?? getPos();
  proxy = null;
  video.pause();
  video.hidden = true;
  video.removeAttribute("src");
  video.load();
  $("ed-frame").hidden = false;
  showFrame();
}

const proxyFile = (path, from, to) => invoke("editor_proxy", { path, from, secs: Math.min(PROXY_SECS, to - from) });

async function playProxy(from, to) {
  const c = state.clips[selected], token = previewToken;
  if (!c) return;
  const run = { from, to, ready: false };
  proxy = run;
  framePos = from;
  status("再生の準備中... / Preparing playback...");
  try {
    const file = await proxyFile(c.path, from, to);
    if (proxy !== run || token !== previewToken) return;
    video.addEventListener("loadedmetadata", () => {
      if (proxy !== run) return;
      run.ready = true;
      run.next = Math.min(to, from + PROXY_SECS);
      video.hidden = false;
      $("ed-frame").hidden = true;
      video.playbackRate = c.speed;
      video.volume = Math.min(1, c.volume);
      video.play().then(() => status("")).catch((e) => { stopProxy(from); status(`再生できません / Cannot play: ${e}`); });
      if (run.next < to - 0.05) proxyFile(c.path, run.next, to).catch(() => {}); // 次の区間を先に作る
    }, { once: true });
    video.src = convertFileSrc(file);
  } catch (e) {
    if (proxy === run) { proxy = null; playingAll = false; status(`再生できません / Cannot play: ${e}`); drawPosition(); }
  }
}

/** 代わりの動画の一区間が終わった: 続きがあれば次の区間、無ければ停止して次のクリップへ。 */
function proxyEnded() {
  const run = proxy;
  if (!run?.ready) return;
  if (run.next < run.to - 0.05) { playProxy(run.next, run.to); return; }
  stopProxy(run.to);
  if (playingAll) playFrom(selected + 1);
  else drawPosition();
}

function drawPosition() {
  const c = state.clips[selected];
  if (!c) return;
  const t = Math.min(getPos(), c.durationSecs);
  $("ed-time").textContent = fmtTime(t);
  $("ed-seek").value = String(t);
  const pct = (v) => `${(100 * Math.min(1, v / c.durationSecs)).toFixed(3)}%`;
  $("ed-wave-pos").style.left = pct(t);
  $("ed-wave-range").style.left = pct(c.startSecs);
  $("ed-wave-range").style.width = pct(c.endSecs - c.startSecs);
  visual?.draw();
}

function showFrame() {
  clearTimeout(frameTimer);
  const c = state.clips[selected], token = previewToken;
  if (!c) return;
  const at = Math.max(0, Math.min(framePos, c.durationSecs - 1 / c.fps));
  frameTimer = setTimeout(async () => { // つまみを動かしている間は作らない
    try {
      const [file] = await invoke("editor_frames", { path: c.path, times: [at], width: 640 });
      if (token === previewToken && Math.abs(at - Math.min(framePos, c.durationSecs - 1 / c.fps)) < 1e-6) $("ed-frame").src = convertFileSrc(file);
    } catch (e) {
      if (token === previewToken) status(`静止画を表示できません / Cannot show the frame: ${e}`);
    }
  }, 120);
}

function seek(t) {
  const c = state.clips[selected];
  if (!c || !Number.isFinite(t)) return;
  const v = Math.max(0, Math.min(c.durationSecs, t));
  playUntil = null;
  if (frameMode) { stopProxy(v); framePos = v; showFrame(); } else { video.pause(); video.currentTime = v; }
  drawPosition();
}

function useFrameMode(at) {
  frameMode = true;
  framePos = at;
  video.hidden = true;
  video.removeAttribute("src");
  video.load();
  $("ed-frame").hidden = false;
  showFrame();
  drawPosition();
}

async function loadTimeline(c, token) {
  const strip = $("ed-strip");
  strip.textContent = "";
  $("ed-wave-box").hidden = true;
  const count = 10;
  const times = Array.from({ length: count }, (_, i) => Math.round(((i + 0.5) * c.durationSecs * 100) / count) / 100);
  const cells = times.map((t) => {
    const b = button(fmtTime(t), `${fmtTime(t)} へ移動 / Jump`, () => seek(t));
    strip.appendChild(b);
    return b;
  });
  invoke("editor_waveform", { path: c.path }).then((file) => {
    if (token !== previewToken || !file) return;
    $("ed-wave").src = convertFileSrc(file);
    $("ed-wave-box").hidden = false;
    drawPosition();
  }).catch(() => { /* 音声の無い動画は波形を出さない */ });
  let next = 0;
  const worker = async () => { // 4枚ずつ並行して作り、できた順に表示する
    while (next < count && token === previewToken) {
      const i = next++;
      try {
        const [file] = await invoke("editor_frames", { path: c.path, times: [times[i]], width: 160 });
        if (token !== previewToken) return;
        const img = document.createElement("img");
        img.src = convertFileSrc(file);
        img.alt = "";
        cells[i].prepend(img);
      } catch (_) { /* この1枚は時刻の表示だけにする */ }
    }
  };
  await Promise.all([worker(), worker(), worker(), worker()]);
}

function loadPreview(c) {
  const token = ++previewToken;
  proxy = null;
  video.dataset.path = c.path;
  $("ed-check").hidden = true;
  $("ed-check").pause();
  $("ed-frame").removeAttribute("src");
  if (DIRECT_EXT.includes(c.path.split(".").pop().toLowerCase())) {
    frameMode = false;
    video.hidden = false;
    $("ed-frame").hidden = true;
    video.src = convertFileSrc(c.path);
    video.addEventListener("loadedmetadata", () => { if (token === previewToken) seek(c.startSecs); }, { once: true });
  } else {
    useFrameMode(c.startSecs);
  }
  loadTimeline(c, token);
}

function select(i) {
  const same = state.clips[i] && video.dataset.path === state.clips[i].path;
  stopProxy();
  selected = i;
  playUntil = null;
  render();
  const c = state.clips[i];
  if (!c) { previewToken++; delete video.dataset.path; video.removeAttribute("src"); video.load(); return; }
  if (same) seek(c.startSecs);
  else loadPreview(c);
}

async function addPaths(paths) {
  const failed = [];
  for (const path of paths) {
    if (!VIDEO_EXT.includes(path.split(".").pop().toLowerCase())) { failed.push(`${baseName(path)}(動画ではありません / not a video)`); continue; }
    try {
      const m = await invoke("probe_media", { path });
      if (!m.width || !(m.duration_secs > 0)) throw new Error("映像か長さが読めません / no video or duration");
      state.clips.push({ path, durationSecs: m.duration_secs, startSecs: 0, endSecs: Math.floor(m.duration_secs * 100) / 100, speed: 1, volume: 1, rotate: 0, flipH: false, brightness: 0, contrast: 1, saturation: 1, width: m.width, height: m.height, fps: m.fps || 30 });
    } catch (e) {
      failed.push(`${baseName(path)}: ${e}`);
    }
  }
  if (selected < 0 && state.clips.length) select(0); else render();
  status(failed.length ? `追加できなかったファイル / Not added: ${failed.join(" , ")}` : "");
}

function setTime(key, value) {
  const c = state.clips[selected];
  if (!c) return;
  const v = Math.round(value * 100) / 100;
  const next = { startSecs: c.startSecs, endSecs: c.endSecs, [key]: v };
  if (!Number.isFinite(v) || v < 0 || v > c.durationSecs + 0.01 || next.endSecs - next.startSecs < 0.1) {
    status("時刻が不正です(開始は終了より0.1秒以上前、長さの範囲内) / Invalid time (start must be at least 0.1 s before end, within the clip)");
  } else {
    c[key] = v;
    status("");
  }
  render();
}

function split() {
  const c = state.clips[selected];
  if (!c) return;
  const at = Math.round(getPos() * 100) / 100;
  if (at <= c.startSecs + 0.1 || at >= c.endSecs - 0.1) {
    status("分割は、再生位置をクリップの開始と終了の間に置いてください / Move the playhead inside the clip to split");
    return;
  }
  state.clips.splice(selected, 1, { ...c, endSecs: at }, { ...c, startSecs: at });
  render();
  status(`${fmtTime(at)} で分割しました / Split`);
}

function outputSize() {
  const v = $("ed-size").value;
  if (v !== "source") return v.split("x").map(Number);
  const c = state.clips[0];
  const turned = c.rotate === 90 || c.rotate === 270;
  const even = (n) => Math.max(16, Math.round(n / 2) * 2);
  return turned ? [even(c.height), even(c.width)] : [even(c.width), even(c.height)];
}

/** テロップ1件を、書き出し解像度の透明PNG(base64)にする。長い行は画面の幅に収まるように折り返す。 */
export async function titlePng(t, width, height) {
  await document.fonts.load('700 32px "Noto Sans JP Bundled"', t.text);
  const cv = document.createElement("canvas");
  cv.width = width;
  cv.height = height;
  drawTitle(cv.getContext("2d"), t, width, height);
  return cv.toDataURL("image/png").split(",")[1];
}

function addTitle() {
  const text = $("ed-title-text").value.trim();
  const start = parseTime($("ed-title-start").value), end = parseTime($("ed-title-end").value);
  if (!text || !(end > start)) { status("テロップの文字と、開始より後の終了時刻を入れてください / Enter text, and an end time after the start"); return; }
  state.titles.push({ text, startSecs: start, endSecs: end, position: $("ed-title-pos").value, sizePercent: num("ed-title-size", 7), color: $("ed-title-color").value });
  $("ed-title-text").value = "";
  status("");
  render();
}

function cutOut() {
  const c = state.clips[selected];
  if (!c) return;
  const from = Math.max(c.startSecs, parseTime($("ed-cut-from").value));
  const to = Math.min(c.endSecs, parseTime($("ed-cut-to").value));
  if (!(to - from >= 0.01)) { status("削除する区間の開始と終了を、クリップの範囲内で指定してください / Set a section inside the clip"); return; }
  const keep = [];
  if (from - c.startSecs >= 0.1) keep.push({ ...c, endSecs: Math.round(from * 100) / 100 });
  if (c.endSecs - to >= 0.1) keep.push({ ...c, startSecs: Math.round(to * 100) / 100 });
  if (!keep.length) { status("クリップ全体になります。一覧の「削除」を使ってください / That is the whole clip; use Delete in the list"); return; }
  state.clips.splice(selected, 1, ...keep);
  $("ed-cut-from").value = "";
  $("ed-cut-to").value = "";
  render();
  seek(from);
  status(`${fmtTime(from)} 〜 ${fmtTime(to)} をカットしました(「次とのつなぎ目」で確認できます) / Cut out`);
}

async function buildProject(outputPath) {
  const [width, height] = outputSize();
  const fpsSel = $("ed-fps").value;
  const fps = fpsSel === "source" ? Math.min(120, Math.max(1, state.clips[0].fps || 30)) : Number(fpsSel);
  const clips = state.clips.map(({ path, startSecs, endSecs, speed, volume, rotate, flipH, brightness, contrast, saturation }) => ({ path, startSecs, endSecs, speed, volume, rotate, flipH, brightness, contrast, saturation }));
  return { clips, titles: [], width, height, fps, transitionSecs: num("ed-transition", 0), fadeInSecs: num("ed-fade-in", 0), fadeOutSecs: num("ed-fade-out", 0), bgmPath: state.bgm || null, bgmVolume: num("ed-bgm-volume", 0.5), crf: Number($("ed-quality").value), outputPath };
}

/** 必要な数秒だけの確認用動画を作って再生する。`clips`は書き出し用のクリップの並び。 */
async function playShort(clips, transition) {
  if (exporting || previewing) return;
  previewing = true;
  renderList();
  status("確認用の数秒を作っています... / Making a short preview...");
  const token = previewToken;
  try {
    const p = await buildProject("");
    const scale = Math.min(1, 640 / Math.max(p.width, p.height));
    const even = (n) => Math.max(16, Math.round((n * scale) / 2) * 2);
    Object.assign(p, { clips, width: even(p.width), height: even(p.height), transitionSecs: transition, fadeInSecs: 0, fadeOutSecs: 0, bgmPath: null, crf: 28 });
    const r = await invoke("editor_preview", { project: p });
    if (token === previewToken) {
      const check = $("ed-check");
      check.hidden = false;
      check.src = convertFileSrc(r.outputPath);
      check.play().catch(() => {});
      status("");
    }
  } catch (e) {
    status(String(e));
  } finally {
    previewing = false;
    renderList();
  }
}

const bare = ({ path, startSecs, endSecs, speed, volume, rotate, flipH, brightness, contrast, saturation }) => ({ path, startSecs, endSecs, speed, volume, rotate, flipH, brightness, contrast, saturation });

function playPart(from, to) {
  const c = state.clips[selected];
  if (!c) return;
  if (frameMode) { playShort([{ ...bare(c), startSecs: from, endSecs: Math.min(to, from + 30 * c.speed) }], 0); return; }
  video.currentTime = from;
  video.playbackRate = c.speed;
  video.volume = Math.min(1, c.volume);
  playUntil = to;
  video.play().catch((e) => status(`再生できません / Cannot play: ${e}`));
}

function playJoin() {
  const a = state.clips[selected], b = state.clips[selected + 1];
  if (!a || !b) return;
  const t = num("ed-transition", 0);
  const secs = Math.min(10, Math.max(3, t * 2 + 1)); // つなぎ効果の2倍より長くする
  playShort([
    { ...bare(a), startSecs: Math.max(a.startSecs, a.endSecs - secs * a.speed) },
    { ...bare(b), endSecs: Math.min(b.endSecs, b.startSecs + secs * b.speed) },
  ], t);
}

/** 現在の位置の前後のキーフレームへ移動する(必要な範囲のパケット情報だけを読む)。 */
async function jumpKeyframe(direction) {
  const c = state.clips[selected];
  if (!c) return;
  const at = getPos(), token = previewToken;
  try {
    for (const span of [20, 120, c.durationSecs]) {
      const list = await invoke("editor_keyframes", { path: c.path, from: Math.max(0, direction < 0 ? at - span : at), to: direction < 0 ? at : at + span });
      if (token !== previewToken) return;
      const found = direction < 0 ? list.filter((k) => k < at - 0.005).pop() : list.find((k) => k > at + 0.005);
      if (found !== undefined) { seek(found); status(`キーフレーム / Keyframe: ${fmtTime(found)}`); return; }
    }
    status("これより先にキーフレームはありません / No more keyframes in this direction");
  } catch (e) {
    status(String(e));
  }
}

async function predictCut() {
  if (exporting || previewing || !state.clips.length) return;
  const box = $("ed-l-prediction");
  previewing = true;
  renderList();
  box.textContent = "予測しています... / Predicting...";
  try {
    const project = await buildProject("");
    for (const t of state.titles) project.titles.push({ pngBase64: "", startSecs: t.startSecs, endSecs: t.endSecs });
    let llmUrl = "http://127.0.0.1:4600";
    try { llmUrl = localStorage.getItem("make-disk.aruaruLlmUrl") || llmUrl; } catch (_) { /* 既定のまま */ }
    const r = await invoke("editor_predict", { project, llmUrl });
    const lines = r.clips.map((c, i) => `${i + 1}. ${fmtTime(c.startSecs)} → ${fmtTime(c.endSecs)}: 作り直し / re-encode ${c.headFrames + c.tailFrames} コマ、コピー / copy ${c.copyFrames} コマ / frames`);
    const advice = r.advice === "full" ? "全部作り直す(通常の書き出し) / Re-encode everything (normal export)" : "境目だけ作り直す / Smart cut";
    box.textContent = `${lines.join("\n")}\n作り直すのは全体の / Re-encoded: ${r.reencodedFrames} / ${r.totalFrames}、予想時間 / estimated: 約 / about ${r.estimatedSecs.toFixed(1)} 秒 / s(x264 ${r.encoderPreset}、${r.cpuFeatures.slice(0, 4).join(", ")})\nおすすめ / Suggested: ${advice}(判断 / by: ${r.adviceBy === "llm" ? "aruaru-llm" : "規則 / rule"})`;
  } catch (e) {
    box.textContent = String(e);
  } finally {
    previewing = false;
    renderList();
  }
}

async function exportLossless() {
  if (exporting || previewing || !state.clips.length) return;
  const exact = $("ed-l-exact").checked;
  const ext = state.clips[0].path.split(".").pop().toLowerCase();
  let others = ["ts", "m2ts", "mpg", "mkv"].includes(ext) ? [ext] : [ext, "mkv"];
  if (exact) others = ["mp4", "mov", "m4v", "mkv"].includes(ext) ? [...new Set([ext, "mp4", "mkv"])] : ["mp4", "mkv"];
  const outputPath = await dialog.save({ defaultPath: `cut.${others[0]}`, filters: [{ name: "Video", extensions: others }] });
  if (!outputPath) return;
  exporting = true;
  const bar = $("ed-progress");
  bar.hidden = false;
  bar.value = 0;
  $("ed-cancel").disabled = false;
  render();
  status("カットを書き出し中... / Cutting...");
  try {
    const project = await buildProject(outputPath);
    for (const t of state.titles) project.titles.push({ pngBase64: "", startSecs: t.startSecs, endSecs: t.endSecs }); // テロップがあれば理由を表示して断る
    const r = await invoke(exact ? "editor_export_smart" : "editor_export_lossless", { project, merge: $("ed-l-merge").checked });
    bar.value = 1;
    const lines = exact
      ? r.clips.map((c, i) => `${i + 1}. ${fmtTime(c.startSecs)} → ${fmtTime(c.endSecs)}(作り直し / re-encoded ${c.headFrames + c.tailFrames} コマ、コピー / copied ${c.copyFrames})`)
      : r.segments.map((s, i) => `${i + 1}. 開始 / start ${fmtTime(s.requestedStartSecs)} → ${fmtTime(s.actualStartSecs)}、終了 / end ${fmtTime(s.endSecs)}`);
    status(`${exact ? "書き出しました(コマ単位) / Exported (frame-exact)" : "書き出しました(再圧縮なし) / Exported without re-encoding"}: ${r.outputPaths.join(" , ")}(${fmtTime(r.durationSecs)})\n${lines.join("\n")}`);
  } catch (e) {
    bar.hidden = true;
    status(String(e));
  } finally {
    exporting = false;
    $("ed-cancel").disabled = true;
    renderList();
  }
}

function fillAudioOptions() {
  const f = AUDIO_FORMATS[$("ed-a-format").value];
  const fill = (id, items, selectedValue) => {
    const s = $(id), before = s.value;
    s.textContent = "";
    for (const [v, label] of items) s.add(new Option(label, String(v)));
    s.value = items.some(([v]) => String(v) === before) ? before : String(selectedValue);
  };
  const hz = (r) => [r, `${r / 1000} kHz${r > 48000 ? "(ハイレゾ / hi-res)" : ""}`];
  fill("ed-a-rate", [[0, "元の音に合わせる / Match the source"], ...f.rates.map(hz)], 0);
  fill("ed-a-depth", f.depths, 24);
  fill("ed-a-kbps", f.kbps.map((k) => [k, `${k} kbps`]), f.kbps[0] || "");
  $("ed-a-depth-box").hidden = !f.depths.length;
  $("ed-a-kbps-box").hidden = !f.kbps.length;
}

/** 書き出し(動画・音声で共通)。`audio`があれば音声だけを抜き出す。 */
async function runExport(audio) {
  if (exporting || previewing || !state.clips.length) return;
  const ext = audio ? AUDIO_FORMATS[audio.format].ext : null;
  const outputPath = await dialog.save(audio
    ? { defaultPath: `audio.${ext}`, filters: [{ name: "Audio", extensions: [ext] }] }
    : { defaultPath: "edited.mp4", filters: [{ name: "Video", extensions: ["mp4", "mkv", "mov"] }] });
  if (!outputPath) return;
  exporting = true;
  const bar = $("ed-progress");
  bar.hidden = false;
  bar.value = 0;
  $("ed-cancel").disabled = false;
  render();
  status("書き出し中... / Exporting...");
  try {
    const project = await buildProject(outputPath);
    if (!audio) for (const t of state.titles) project.titles.push({ pngBase64: await titlePng(t, project.width, project.height), startSecs: t.startSecs, endSecs: t.endSecs });
    const r = audio ? await invoke("editor_export_audio", { project, audio }) : await invoke("editor_export", { project });
    bar.value = 1;
    status(`書き出しました / Exported: ${r.outputPath}(${fmtTime(r.durationSecs)})`);
  } catch (e) {
    bar.hidden = true;
    status(String(e));
  } finally {
    exporting = false;
    $("ed-cancel").disabled = true;
    renderList();
  }
}

const exportAudio = () => {
  const format = $("ed-a-format").value, f = AUDIO_FORMATS[format];
  return runExport({ format, sampleRate: Number($("ed-a-rate").value), bitDepth: f.depths.length ? Number($("ed-a-depth").value) : 0, bitrateKbps: f.kbps.length ? Number($("ed-a-kbps").value) : 0 });
};

/** 現在の再生位置が、完成した動画の何秒目か。使わない部分にいるときはnull。 */
function outputTime() {
  const c = state.clips[selected];
  if (!c) return null;
  const at = getPos();
  if (at < c.startSecs - 0.02 || at > c.endSecs + 0.02) return null;
  const t = state.clips.length > 1 ? num("ed-transition", 0) : 0;
  const before = state.clips.slice(0, selected).reduce((sum, x) => sum + clipLength(x) - t, 0);
  return before + (at - c.startSecs) / c.speed;
}

function selection() {
  const a = parseTime($("ed-cut-from").value), b = parseTime($("ed-cut-to").value);
  return b > a ? [a, b] : null;
}

function startPlaying() {
  const c = state.clips[selected];
  if (!c) return;
  if (frameMode) {
    const at = framePos >= c.startSecs && framePos < c.endSecs - 0.1 ? framePos : c.startSecs;
    $("ed-check").hidden = true;
    $("ed-check").pause();
    playProxy(at, c.endSecs).then(drawPosition);
    return;
  }
  video.playbackRate = c.speed;
  video.volume = Math.min(1, c.volume);
  video.play().catch((e) => status(`再生できません / Cannot play: ${e}`));
}

function togglePlay() {
  if (frameMode) {
    if (proxy) { playingAll = false; stopProxy(); drawPosition(); } else startPlaying();
    return;
  }
  if (video.paused) startPlaying();
  else { playingAll = false; video.pause(); }
}

/** 指定のクリップを先頭から再生し、終わりに来たら次のクリップへ進む(カットした所は飛ぶ)。 */
function playFrom(i) {
  const c = state.clips[i];
  if (!c) { playingAll = false; status("最後まで再生しました / Reached the end"); return; }
  select(i);
  const go = () => {
    if (!playingAll) return;
    if (frameMode) { stopProxy(); framePos = c.startSecs; startPlaying(); return; }
    if (video.readyState < 1) { setTimeout(go, 50); return; }
    video.currentTime = c.startSecs;
    playUntil = c.endSecs;
    startPlaying();
  };
  playingAll = true;
  setTimeout(go, 30);
}

/** 再生中はタイムラインとテロップを毎フレーム動かし、区間の終わりを正確に止める。 */
function tick() {
  if (proxy?.ready && !video.paused) drawPosition();
  if (!frameMode && !video.paused) {
    if (playUntil !== null && video.currentTime >= playUntil - 0.01) {
      playUntil = null;
      if (playingAll) playFrom(selected + 1);
      else video.pause();
    }
    drawPosition();
  }
  window.requestAnimationFrame(tick);
}

/** いま見ている位置の1コマを、元の解像度の画像として保存する。 */
async function saveStill() {
  const c = state.clips[selected];
  if (!c) return;
  const at = Math.min(getPos(), c.durationSecs - 1 / (c.fps || 30));
  const outputPath = await dialog.save({ defaultPath: "frame.png", filters: [{ name: "Image", extensions: ["png", "jpg"] }] });
  if (!outputPath) return;
  try {
    await invoke("editor_save_still", { path: c.path, time: Math.max(0, at), outputPath });
    status(`静止画を保存しました / Saved: ${outputPath}(${fmtTime(at)})`);
  } catch (e) {
    status(String(e));
  }
}

function initEditorVisual() {
  visual = initVisual({
    clip: () => state.clips[selected],
    titles: () => state.titles,
    pos: getPos,
    seek: (t) => { playingAll = false; seek(t); },
    selection,
    setSelection: (a, b) => { $("ed-cut-from").value = a === null ? "" : fmtTime(a); $("ed-cut-to").value = a === null ? "" : fmtTime(b); visual?.draw(); },
    syncInputs: () => {
      const c = state.clips[selected];
      if (!c) return;
      $("ed-start").value = fmtTime(c.startSecs);
      $("ed-end").value = fmtTime(c.endSecs);
      drawPosition();
    },
    commit: () => render(),
    outputTime,
    outputSize,
    togglePlay,
    setStartHere: () => setTime("startSecs", getPos()),
    setEndHere: () => setTime("endSecs", getPos()),
    format: fmtTime,
    parse: parseTime,
    playing: isPlaying,
    exactFrame: async (at) => {
      const c = state.clips[selected], [width, height] = outputSize();
      const project = { clips: [{ ...bare(c), startSecs: at, endSecs: at + 0.12 }], width, height, fps: c.fps || 30, crf: Number($("ed-quality").value), outputPath: "" };
      return convertFileSrc(await invoke("editor_exact_frame", { project }));
    },
    frame: async (path, at) => convertFileSrc((await invoke("editor_frames", { path, times: [at], width: 160 }))[0]),
  });
  video.addEventListener("pause", () => visual.draw());
  $("ed-still").addEventListener("click", saveStill);
  $("ed-playpause").addEventListener("click", togglePlay);
  $("ed-play-all").addEventListener("click", () => playFrom(0));
  $("ed-mute").addEventListener("change", (e) => { video.muted = e.target.checked; });
  for (const id of ["ed-cut-from", "ed-cut-to"]) $(id).addEventListener("input", () => visual.draw());
  for (const id of ["ed-size", "ed-transition"]) $(id).addEventListener("change", () => visual.draw());
  window.requestAnimationFrame(tick);
}

function init() {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) || "null");
    if (saved && Array.isArray(saved.clips)) state = { clips: saved.clips, titles: saved.titles || [], bgm: saved.bgm || "" };
  } catch (_) { /* 壊れていたら空から */ }

  $("ed-add").addEventListener("click", async () => {
    const r = await dialog.open({ multiple: true, filters: [{ name: "Video", extensions: VIDEO_EXT }] });
    if (r) await addPaths(Array.isArray(r) ? r : [r]);
  });
  $("ed-clear").addEventListener("click", () => {
    if (!state.clips.length && !state.titles.length) return;
    if ($("ed-clear").dataset.armed !== "1") { // 2回押しで消去(押し間違い防止)
      $("ed-clear").dataset.armed = "1";
      status("もう一度押すと、編集内容を消去します(元のファイルは消えません) / Press again to clear the project (files are kept)");
      setTimeout(() => { $("ed-clear").dataset.armed = ""; }, 4000);
      return;
    }
    $("ed-clear").dataset.armed = "";
    state = { clips: [], titles: [], bgm: "" };
    select(-1);
    status("");
  });
  $("ed-start").addEventListener("change", (e) => setTime("startSecs", parseTime(e.target.value)));
  $("ed-end").addEventListener("change", (e) => setTime("endSecs", parseTime(e.target.value)));
  $("ed-set-start").addEventListener("click", () => setTime("startSecs", getPos()));
  $("ed-set-end").addEventListener("click", () => setTime("endSecs", getPos()));
  $("ed-seek").addEventListener("input", (e) => seek(Number(e.target.value)));
  $("ed-goto-btn").addEventListener("click", () => seek(parseTime($("ed-goto").value)));
  $("ed-goto").addEventListener("keydown", (e) => { if (e.key === "Enter") seek(parseTime(e.target.value)); });
  document.querySelectorAll("#ed-panel [data-step]").forEach((b) => b.addEventListener("click", () => seek(getPos() + Number(b.dataset.step))));
  document.querySelectorAll("#ed-panel [data-frame]").forEach((b) => b.addEventListener("click", () => seek(getPos() + Number(b.dataset.frame) / (state.clips[selected]?.fps || 30))));
  $("ed-wave").addEventListener("click", (e) => {
    const r = e.target.getBoundingClientRect(), c = state.clips[selected];
    if (c && r.width) seek(((e.clientX - r.left) / r.width) * c.durationSecs);
  });
  $("ed-cut-from-here").addEventListener("click", () => { $("ed-cut-from").value = fmtTime(getPos()); });
  $("ed-cut-to-here").addEventListener("click", () => { $("ed-cut-to").value = fmtTime(getPos()); });
  $("ed-cut").addEventListener("click", cutOut);
  $("ed-undo").addEventListener("click", undo);
  $("ed-split").addEventListener("click", split);
  const part = (pick) => () => { const c = state.clips[selected]; if (c) playPart(...pick(c)); };
  $("ed-play-range").addEventListener("click", part((c) => [c.startSecs, c.endSecs]));
  $("ed-play-head").addEventListener("click", part((c) => [c.startSecs, Math.min(c.endSecs, c.startSecs + 3 * c.speed)]));
  $("ed-play-tail").addEventListener("click", part((c) => [Math.max(c.startSecs, c.endSecs - 3 * c.speed), c.endSecs]));
  $("ed-play-join").addEventListener("click", playJoin);
  video.addEventListener("timeupdate", () => {
    if (frameMode) return;
    drawPosition(); // 区間の終わりの停止は tick が行う(画面が隠れていると tick は止まるため、ここでも見る)
    if (document.hidden && playUntil !== null && video.currentTime >= playUntil) { video.pause(); playUntil = null; }
  });
  video.addEventListener("pause", () => { video.playbackRate = 1; });
  video.addEventListener("ended", proxyEnded);
  video.addEventListener("error", () => {
    if (proxy) { stopProxy(proxy.from); status("再生できません / Cannot play"); drawPosition(); return; }
    if (state.clips[selected] && video.getAttribute("src")) useFrameMode(state.clips[selected].startSecs);
  });
  for (const [id, k] of [["ed-speed", "speed"], ["ed-volume", "volume"], ["ed-rotate", "rotate"], ["ed-brightness", "brightness"], ["ed-contrast", "contrast"], ["ed-saturation", "saturation"]]) {
    $(id).addEventListener("change", (e) => {
      const c = state.clips[selected];
      const v = parseFloat(e.target.value);
      if (c && Number.isFinite(v)) c[k] = Math.min(Number(e.target.max || v), Math.max(Number(e.target.min || v), v));
      render();
    });
  }
  $("ed-flip").addEventListener("change", (e) => { const c = state.clips[selected]; if (c) c.flipH = e.target.checked; render(); });
  $("ed-transition").addEventListener("change", renderList);
  $("ed-title-add").addEventListener("click", addTitle);
  $("ed-bgm-pick").addEventListener("click", async () => {
    const r = await dialog.open({ multiple: false, filters: [{ name: "Audio", extensions: [...AUDIO_EXT, ...VIDEO_EXT] }] });
    if (r) { state.bgm = r; render(); }
  });
  $("ed-bgm-remove").addEventListener("click", () => { state.bgm = ""; render(); });
  $("ed-export").addEventListener("click", () => runExport(null));
  $("ed-l-export").addEventListener("click", exportLossless);
  $("ed-l-predict").addEventListener("click", predictCut);
  document.querySelectorAll("#ed-panel [data-key]").forEach((b) => b.addEventListener("click", () => jumpKeyframe(Number(b.dataset.key))));
  $("ed-a-format").addEventListener("change", fillAudioOptions);
  $("ed-a-export").addEventListener("click", exportAudio);
  fillAudioOptions();
  $("ed-cancel").addEventListener("click", () => { invoke("cancel_conversion"); status("中止しています... / Cancelling..."); });

  const ev = window.__TAURI__.event;
  if (ev) ev.listen("make-disk-progress", (e) => {
    const { kind, payload: p } = e.payload || {};
    if (kind !== "edit-progress" || !p || !exporting) return;
    $("ed-progress").value = p.total ? p.done / p.total : 0;
    if (p.lossless) { status(`カットを書き出し中... / Cutting: ${p.done + 1} / ${p.total}`); return; }
    status(`書き出し中 / Exporting: ${fmtTime(p.done)} / ${fmtTime(p.total)}、残り約 / about ${fmtTime(p.eta_secs)}`);
  });

  if (/Android/i.test(navigator.userAgent)) { // Android版にはffmpegを同梱していないので、操作させない
    $("ed-add").disabled = true;
    $("ed-android").hidden = false;
  }
  window.openMediaEditor = { add: addPaths };
  initEditorVisual();
  persist();
  if (state.clips.length) select(0); else render();
}

init();
