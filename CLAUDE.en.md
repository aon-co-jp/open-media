# Development policy & environment rules (open-media)

<!-- status-2026-11-19 -->
## Where things stand (2026-11-19, in plain words)

- **v0.1.11 is out.** It has installers for Windows, Mac and Linux.
- **AI surround got faster.** The order it tries is "GPU, then onnxruntime (CPU), then tract". onnxruntime is the stepping stone when the GPU fails. It is about 5.6 times faster than tract and gives almost the same answers. The Windows installer includes onnxruntime, and we opened it to check.
- **Not fixed yet**: (1) the Windows ARM64 build (the step that fetches ffmpeg is missing for it); (2) the Android APK (we are still looking for the cause); (3) why this model will not run on the GPU (we still do not know).

<!-- plain-language-2026-11-19 -->
## In plain words (for the next person or AI)

**This repository joins "make-disk" (disc tools) and "open-bar" (the player) into one.** If you are lost, read the "In plain words" section of the README first.

Please keep these rules (said simply):
1. **Before saying "it works", test it for real.** Passing CI (automatic tests) is not proof. Check on a real machine with real data, then report.
2. **Write "I do not know" when you do not know.** For example, the reason the GPU does not work is not settled yet (as of 2026-11-19). Mark guesses as guesses.
3. **Do not edit files containing Japanese with PowerShell.** It garbles the text. Use Python (UTF-8) or the editor tools.
4. **Publish (push and tag) by the agreed steps.** Keep the version equal in `package.json`, `tauri.conf.json` and `Cargo.toml`, and run `scripts/sync-doc-versions.sh` so the README matches.

### Key points for experts
- The real-machine test (`gpu_matches_cpu_on_real_model`) runs with `-- --ignored --nocapture`. Patch the model with `tract-onnx-patch` and put it in `MAKE_DISK_DEMUCS_MODEL_DIR`.
- onnxruntime is bundled by `scripts/fetch-onnxruntime.sh` (Windows x64 only) and `resources` in `tauri.windows.conf.json`.

**Languages**: [日本語](CLAUDE.md) (authoritative) | English (this page)
See also: [`PORTING.en.md`](PORTING.en.md) (moving to another PC, per-OS status) / [`README.en.md`](README.en.md)
Detailed make-disk-era records (engine design, AI features, past bugs) are kept in [`docs/make-disk-legacy/`](docs/make-disk-legacy/).

## What this repository is

**open-media = [make-disk](https://github.com/aon-co-jp/make-disk) + [open-bar](https://github.com/aon-co-jp/open-bar)**: one GUI app
(Rust + Tauri 2, one codebase for Windows / macOS / Linux / Android) that combines disc burning/conversion (make-disk) with a hi-fi
player (open-bar). make-disk is frozen at its final release; development continues here. **The Windows build is primary; the Ubuntu (WSL) build is for testing.**

## Layout

- `src/` — UI (plain JS): `index.html`, `main.js` (features), `ux.js` (tabs, folded hints, remembered settings, shortcuts, drag & drop), `styles.css`, `fonts/` (bundled Japanese font)
- `src-tauri/src/lib.rs` — Tauri command entry points. **There are two `generate_handler!` lists** (Android and desktop). Add every new command to **both**.
- `src-tauri/src/engine/` — implementation
  - `bar_player.rs` (open-bar playback engine) / `bridge.rs` (system-audio bridge, Windows) / `disc_player.rs` (disc items, conversion for playback)
  - `autoplay.rs` (Windows AutoPlay registration) / `assoc.rs` (file associations) / `cdda.rs` (audio CD) / `burn.rs`, `iso.rs` (burning)
  - `convert.rs` etc. (conversion and AI features; see the legacy docs)
  - UI: `src/editor.js` (state and actions) and `src/editor-visual.js` (timeline, on-video preview, title drawing; **preview and export share the title drawing function**)
  - `smartcut.rs` (frame-exact cut and prediction: re-encode edges only and join with the copied part; join video and audio separately, or seam timestamps break. The real-ffmpeg test compares every frame by pixels)
  - `lossless.rs` (lossless cut. It checks that the output starts at the intended keyframe; keep that check, because ffmpeg seeking in MKV can land one keyframe early)
  - `editor.rs` (video editor export; UI in `src/editor.js`; titles are rendered to transparent PNGs in the UI and overlaid. End-to-end test: `cargo test --lib editor:: -- --include-ignored`, needs ffmpeg/ffprobe)
- `src-tauri/capabilities/` — `default.json` (common) / `desktop.json` (**updater permissions, desktop only**)
- `src-tauri/gen/android/` — Android project (the package name stays `jp.co.aon.make_disk` for compatibility)
- `installer/installer.nsi` — Windows installer template (default install dir `%LOCALAPPDATA%\open-easy-web\open-media`)
- `linux/pipewire/` — config that upsamples all apps' audio on Linux (**untested**)
- `scripts/` — `sync-doc-versions.sh` (version consistency check), `android-local-build.ps1`, `doctor.ps1` (environment check), etc.
- `.github/workflows/release.yml` — a pushed `v*` tag builds all OSes + APK and attaches them to the release

## Working rules

1. **Be honest.** Never write "done" for something unverified. Keep the README's "Status and known limitations" in line with reality after every check.
2. **Verify on real hardware before claiming completion** (a green CI is not a test). Take screenshots and look at them (see "How to test").
3. **Never process DRM-protected audio/video** (no protection-stripping code). The system-audio bridge only re-renders what it can capture, at higher quality, to another DAC; what cannot be captured (silent) stays as is.
4. **Never change user settings silently.** AutoPlay defaults and file associations change only when the user presses the button; record the previous value so "Undo" restores it. Ask before anything that needs admin rights (e.g. removing an MSI).
5. **Windows is primary, Ubuntu (WSL) is for tests.** Run Ubuntu tests with the Windows app closed and stop the Ubuntu app right after (`pkill -x open-media`). The two must not run at the same time. The Windows app is single-instance.
6. Secrets (updater signing key, tokens, SSH keys) **never go into the repository**; never print their values to the screen, commits or logs. Locations: see "Secrets".
7. Keep versions equal in `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, and sync the README version text with `bash scripts/sync-doc-versions.sh` (any other `x.y.z`-looking number in the README fails the check).
8. Write Japanese and English side by side (UI, README, CLAUDE, PORTING). The Japanese text is authoritative.
9. End commit messages with `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`.

## Release procedure

1. Bump the version (rule 7) → commit → `git push origin main`
2. `git tag vX.Y.Z && git push origin vX.Y.Z` → GitHub Actions builds Windows / macOS (2) / Linux / Android and attaches `latest.json` and signatures (`.sig`).
3. **Check completion yourself** with `gh run view <id> -R aon-co-jp/open-media --json status,conclusion,jobs` (notifications and `gh run watch` were unreliable).
4. Install on real hardware, launch and play.
- Auto-update: at startup the app reads `latest.json` and, if a newer version exists, updates after confirmation. The private key is the repository secret `TAURI_SIGNING_PRIVATE_KEY` (no password); the public key is in `tauri.conf.json`.

## How to test

- **Build**: `cd src-tauri && cargo check` (2–4 min). Executable: `npm run tauri build -- --no-bundle` (~17 min). Installer: `--bundles nsis` (it ends with a "missing private key" error at the signing step, but the installer itself is produced).
- **Unit tests**: `cargo test --lib <name>`. Hardware tests are `#[ignore]`; run them with `-- --ignored --nocapture`.
  - `real_cd` (audio CD → exclusive + upsampling; needs an audio CD in D:) / `app_sequence` (same steps as the app) / `loopback_real` (in open-bar; the bridge) / `assoc_real` (register → unregister) / `autoplay_real` (enable → restore)
- **UI checks**: in a browser, serve a test page with a stub for `window.__TAURI__` from a static server. For the real app, take screenshots with PowerShell. **On 4K / scaled displays call `SetProcessDPIAware()` before capturing** (otherwise only the top-left part is captured).
- **Update tests**: **a `--no-bundle` executable picks the `.msi` for updates** (installer builds pick `nsis`). Test updates with an `--bundles nsis` installer. To keep an update check from interfering, start the app with `HTTPS_PROXY=http://127.0.0.1:9`.
- **Android**: for a USB device use `scripts/android-local-build.ps1 -Install`. CI APKs and local APKs have different signatures, so uninstall first when switching.
- **Ubuntu (WSL)**: install the `.deb` and launch it. WSLg windows belong to `msrdc` (title `open-media (Ubuntu)`).

## Pitfalls found (do not repeat)

- Without the updater permissions (`updater:default`, `process:allow-restart`) the update check is silently denied → `capabilities/desktop.json`.
- "Command … not found" after adding a command → it was missing from the **other** `generate_handler!` list.
- Changing only `src/` still needs a **Rust rebuild** (the UI is embedded) on Android and desktop; bump the mtime of `lib.rs`.
- Right after playback starts the engine reports "stopped" for a moment; do not treat that as the end (`barSeenPlaying`). When playback starts the message becomes empty, so write "Playing" explicitly.
- **While exclusive mode is active the DAC is in use**; other code fails with `0x8889000A`. Stop the app before tests.
- Windows AutoPlay gives priority to `EventHandlersDefaultSelection` (PowerDVD etc. write themselves there); `UserChosenExecuteHandlers` alone loses. Backups are under `HKCU\Software\open-media\AutoplayBackup*`.
- On Japanese Windows `reg query` prints the default value as `(既定)`, not `(Default)`; handle both.
- Japanese text shows as boxes on Ubuntu → no Japanese font installed. Fixed with a bundled font (`src/fonts/`, Noto Sans JP, SIL OFL).
- CI Windows poppler fetch failed → backslashes in `RUNNER_TEMP` and a changed zip layout (fixed with `cygpath` and a `share/poppler` search).
- In PowerShell, quoted `gh ... --jq '...'` gets mangled. Call it from bash.
- When rewriting files from Python keep their line endings (double conversion produces `\r\r\n`).

## Secrets (values are never written here)

- Updater signing key: `F:\open-media-updater.key` and `.pub` (**keep another copy elsewhere**; if lost, updates can no longer be shipped). Registered as the GitHub secret `TAURI_SIGNING_PRIVATE_KEY`.
- GitHub: `gh auth` login (organization `aon-co-jp`).
- VPS: `ssh conoha` (`~/.ssh/config`). A token for private GitHub repos is already set up on the VPS.

## Status and next steps (2026-10-14)

- Released: `v0.1.10` (auto-update, single instance, bundled Japanese font, file associations, AutoPlay).
- Verified: Windows hardware (install, update, CD playback, bridge), Android device (MP4/FLAC), Ubuntu on WSL (Japanese rendering).
- Open:
  1. Result of re-inserting the CD for the PowerDVD-takes-priority issue (the fix is in `v0.1.8` and later)
  2. Real DVD / Blu-ray playback; the AutoPlay event name for Blu-ray
  3. macOS hardware, Android TV hardware
  4. Real listening comparison of the loopback bridge for YouTube etc. (music only)

## Keeping docs current

Update the README "Status", this file and `PORTING.en.md` in **both languages** whenever features or verification change, commit and push (and `git pull` in `/root/repository/open-media` on the VPS).

## Public site (easy-web.tokyo) hand-off (2026-11-07)
- `/open-media/` = `webpage/index.html` (shows the latest release from the GitHub API), served by `open-media-web.service` (`python3 -m http.server 8117`, working dir `/root/easy-web.tokyo/open-media/webpage`) plus the `open-web-server` `domains.toml` entry (`path_prefix="/open-media"`, `strip_prefix=true`, `127.0.0.1:8117`). Deploy = `git pull --ff-only` on the VPS (no restart).
- `/open-media/demo/` = `webpage/demo/` (**generated from `src/` with `python scripts/build-demo.py`**; engine stand-in `webpage/demo-src/demo-stub.js`). Re-run and commit after UI changes. In tests the browser may cache an old stub → `fetch(url,{cache:'reload'})`.
- **The top-page intro card is done (2026-11-07)**: `media_banner_html()` in `open-easy-web-app/server/src/main.rs` (commit `6b01170`). Building on the VPS needs the sibling `vps-tidy` (`/root/repository/vps-tidy`). Steps: `cd /root/repository/open-easy-web-app/server && cargo build --release -j 2` → `systemctl restart open-easy-web.service` → confirm `open-media-intro` on the top page. No admin OTP is needed for a static public page (use the existing open-easy-web OTP when adding an admin page).
- Unverified: whether open-media opens before PowerDVD (re-insert a CD), real DVD/Blu-ray discs, macOS and Android TV hardware.

## 2026-11-17 Resume message (open-media)

Repositories to resume: `F:\open-media` (aon-co-jp/open-media) and `F:\runo` (meta index). VPS: `ssh conoha`, `/root/easy-web.tokyo/open-media`, `/root/repository/open-media`, `/root/repository/open-easy-web-app`. First `git pull --ff-only`, then read open-media's `CLAUDE.en.md` ("Public site (easy-web.tokyo) hand-off") and `PORTING.en.md` chapter 9. Verified (2026-11-07 to 17): `/open-media/` and `/open-media/demo/` return 200, the top-page intro card (`media_banner_html()`, open-easy-web-app `6b01170`) is deployed, docs `1eeec5c`. Open / unverified: (1) whether open-media (not PowerDVD) opens on CD re-insert (the owner checks on the real PC), (2) real DVD / Blu-ray discs, (3) macOS and Android TV hardware, (4) intro pages for other projects not yet on easy-web.tokyo (survey first), (5) only if an admin page is added, put it behind open-easy-web's existing e-mail OTP (not needed for static public pages). Notes: after editing the UI (`src/`) re-run `python scripts/build-demo.py` and commit; never print secret values (`F:\open-media-updater.key` etc.); Windows is primary, Ubuntu (WSL) is test-only and must not run at the same time.

## 2026-12-04 依存の更新(version-control 通知)/ Dependency updates
**日本語**: lopdf 0.47→0.48(`Object::Real` が f64 になったため試験の1か所を修正)。実測(Windows): `cargo test` 159件成功(20件は対象外)。
**English**: lopdf 0.47→0.48 (`Object::Real` is now f64; one test line changed). Verified on Windows: `cargo test` passes 159 tests (20 ignored).

## 2026-12-05 Addendum: automatic colour correction, full playback for AVI, platform checks
New commands: `editor_exact_frame` (replaces the paused picture with a short clip made by the export pipeline) and `editor_proxy` (a 10-second stand-in for formats that cannot play directly). Playback colour uses two SVG matrices equal to ffmpeg's `eq` (with an identity `feComponentTransfer` between them; without it values are not clipped). Mean on-screen difference (0-255) against the exported frame: 720p mild 4.2→1.3, strong 10.6→2.6; SD mild 7.7→3.4, strong 21.5→17.7 (strong settings on SD still differ during playback and match when paused). HD sources without colour tags are treated as BT.709 for stills and stand-in clips. A 35-second AVI played through the chunk boundaries (about 0.5 s lag at a boundary) and mouse editing was checked. Touch was checked with emulated touch input in the Windows app, not with a finger. On a real Android 15 phone the local build crashed at launch; the script was fixed (`WRY_ANDROID_*`), launch and the notice were checked, and the test app was uninstalled. Android has no bundled ffmpeg, so editing is unavailable there. `build.rs` now rebuilds when `../src` changes. macOS and the Windows installer are checked by `.github/workflows/editor-check.yml`; the existing install on the owner's PC was not touched. Open: release; upscaling SD on export may change how colours look (not investigated); the old REST call in `engine/ai_playback.rs`.

## 2026-12-05 Addendum: CI results
`editor-check` (run 47489944589) passed on all three. The `editor::`, `lossless::` and `smartcut::` tests ran with real ffmpeg on Windows, macOS and ubuntu-22.04. On the Windows runner the NSIS installer was installed silently, the app started, an AVI was added, played and exported, and it was uninstalled. Unverified: the signed release build and auto-update, upgrading over an existing install on a user PC, UI operation on macOS / Linux, touch with a real finger.
