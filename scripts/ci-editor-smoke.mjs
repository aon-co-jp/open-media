// CI専用: 起動中のアプリ(WebView2のデバッグポート9333)で、編集タブへ動画を入れて書き出す。音は鳴らさない。
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const ffmpeg = process.argv[2];
const dir = fs.mkdtempSync(path.join(os.tmpdir(), "om-ci-"));
const input = path.join(dir, "in.avi"), output = path.join(dir, "out.mp4");
execFileSync(ffmpeg, ["-y", "-v", "error", "-f", "lavfi", "-i", "testsrc2=s=640x360:r=30:d=4", "-f", "lavfi", "-i", "sine=d=4", "-shortest", "-c:v", "mpeg4", input]);

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let page;
for (let i = 0; i < 90 && !page; i++) {
  try { page = (await (await fetch("http://127.0.0.1:9333/json")).json()).find((t) => t.type === "page"); } catch (_) { /* 起動待ち */ }
  await sleep(1000);
}
if (!page) throw new Error("app did not open a page");
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((r) => (ws.onopen = r));
let id = 0;
const waiting = new Map();
ws.onmessage = (e) => { const m = JSON.parse(e.data); waiting.get(m.id)?.(m); };
const run = async (expression) => {
  const m = await new Promise((r) => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method: "Runtime.evaluate", params: { expression, awaitPromise: true, returnByValue: true } })); });
  if (m.result.exceptionDetails) throw new Error(m.result.exceptionDetails.exception?.description);
  return m.result.result.value;
};
for (let i = 0; i < 60 && !(await run("Boolean(window.openMediaEditor)")); i++) await sleep(500);
const result = await run(`(async () => {
  const $ = (i) => document.getElementById(i), wait = (ms) => new Promise((r) => setTimeout(r, ms));
  document.querySelector('.tabbar button[data-tab="edit"]').click();
  $("ed-mute").checked = true; $("ed-mute").dispatchEvent(new Event("change"));
  await window.openMediaEditor.add([${JSON.stringify(input)}]);
  await wait(1500);
  $("ed-playpause").click();
  let played = 0;
  for (let i = 0; i < 60 && played < 0.5; i++) { await wait(250); played = $("ed-video").currentTime; }
  $("ed-playpause").click();
  window.__TAURI__.dialog.save = async () => ${JSON.stringify(output)};
  $("ed-export").click();
  for (let i = 0; i < 120 && !/書き出しました|失敗/.test($("ed-status").textContent); i++) await wait(500);
  return { played, status: $("ed-status").textContent };
})()`);
console.log(result);
ws.close();
if (!(result.played >= 0.5) || !fs.existsSync(output) || fs.statSync(output).size < 1000) process.exit(1);
