# 開発方針＆開発環境ルール(open-media)

<!-- status-2026-11-19 -->
## いまの状態(2026-11-19、やさしく)

- **v0.1.11 を公開しました。** Windows・Mac・Linux 用のインストーラーが入っています。
- **AI サラウンドが速くなりました。** 動く順番は「GPU → onnxruntime(CPU)→ tract」です。onnxruntime は、つまずいたときの中継ぎで、tract より約5.6倍速く、答えもほぼ同じです。Windows のインストーラーには onnxruntime を入れてあり、中身を開いて確かめました。
- **まだ直っていないこと**: ① Windows ARM64 版(ffmpeg を取ってくる手順が足りない)、② Android の APK(原因を調べ中)、③ GPU でこのモデルが動かない理由(わからないまま)。

<!-- plain-language-2026-11-19 -->
## やさしい説明(次に作業する人・AI へ)

**このリポジトリは「make-disk(ディスクの道具)」と「open-bar(プレーヤー)」を1つにしたものです。** 迷ったら、まず README の「やさしい説明」を読んでください。

守ってほしいこと(やさしく言うと):
1. **「動いた」と言う前に、本物で確かめる。** CI(自動テスト)が通っただけでは「動いた」とは言えません。実際の機械・実際のデータで確かめてから報告します。
2. **わからないことは「わからない」と書く。** たとえば GPU が動かない理由は、まだ決めつけられません(2026-11-19 時点)。推測は推測と書きます。
3. **日本語を含むファイルを PowerShell で書き換えない。** 文字が壊れます。Python(UTF-8)か、エディタ用ツールを使います。
4. **push やタグ(公開)は、決められた手順で。** バージョンは `package.json`・`tauri.conf.json`・`Cargo.toml` をそろえ、`scripts/sync-doc-versions.sh` で README も合わせます。

### 専門家向けの要点
- 実機テスト(`gpu_matches_cpu_on_real_model`)は `-- --ignored --nocapture`。モデルは `tract-onnx-patch` でパッチして `MAKE_DISK_DEMUCS_MODEL_DIR` に置く。
- onnxruntime の同梱は `scripts/fetch-onnxruntime.sh`(Windows x64 のみ)と `tauri.windows.conf.json` の `resources`。

**言語 / Languages**: 日本語(このページ・正本) | [English](CLAUDE.en.md)
関連: [`PORTING.md`](PORTING.md)(引っ越し・OS別の状況) / [`README.md`](README.md)
make-disk 時代の詳細な開発記録(エンジンの設計・AI機能・過去の不具合)は [`docs/make-disk-legacy/`](docs/make-disk-legacy/) に残してある。

## このリポジトリの役割

**open-media = [make-disk](https://github.com/aon-co-jp/make-disk) + [open-bar](https://github.com/aon-co-jp/open-bar)**。
CD/DVD/Blu-ray の書き込み・変換(make-disk)と、高音質プレーヤー(open-bar)を1つのアプリにまとめた、
Windows / macOS / Linux / Android 共通コードの GUI アプリ(Rust + Tauri 2)。make-disk は最終版で止め、開発は本リポジトリで続ける。
**基本はWindows版。Ubuntu(WSL)版はテスト用**。

## 構成

- `src/` … 画面(素のJS)。`index.html` / `main.js`(機能) / `ux.js`(タブ・折りたたみ・設定の記憶・ショートカット・ドロップ) / `styles.css` / `fonts/`(同梱の日本語フォント)
- `src-tauri/src/lib.rs` … Tauri の命令(コマンド)の入口。**命令の登録一覧(`generate_handler!`)は2か所**(Android用とデスクトップ用)。新しい命令は**両方**へ足す。
- `src-tauri/src/engine/` … 実装
  - `bar_player.rs`(open-barの再生エンジン) / `bridge.rs`(システム音声の橋渡し、Windows) / `disc_player.rs`(ディスクの項目・再生用の変換)
  - `autoplay.rs`(Windowsの自動再生の登録) / `assoc.rs`(拡張子の関連付け) / `cdda.rs`(音楽CD) / `burn.rs`・`iso.rs`(書き込み)
  - `convert.rs` ほか(変換・AI機能。詳細は legacy 文書)
  - 画面は`src/editor.js`(状態と操作)と`src/editor-visual.js`(タイムライン・映像上の表示・テロップ描画。**テロップの描画はプレビューと書き出しで同じ関数**)
  - `smartcut.rs`(コマ単位のカットと予測。端だけ作り直してコピー部分と結合。映像と音声は別々につなぐ〈まとめてつなぐと境目の時刻が崩れる〉。実機相当の試験は全コマを画素で照合)
  - `lossless.rs`(再圧縮なしのカット。出力の先頭が目的のキーフレームかを照合する。MKVはffmpegの位置指定が1つ前へずれるため、この照合を外さないこと)
  - `editor.rs`(動画編集の書き出し。画面は`src/editor.js`。テロップは画面側で透明PNGにして重ねる。通し試験: `cargo test --lib editor:: -- --include-ignored`、ffmpeg/ffprobeが必要)
- `src-tauri/capabilities/` … `default.json`(共通) / `desktop.json`(**更新の権限。デスクトップだけ**)
- `src-tauri/gen/android/` … Androidプロジェクト(パッケージ名は互換のため `jp.co.aon.make_disk` のまま)
- `installer/installer.nsi` … Windowsのインストーラーの雛形(既定の置き場所は `%LOCALAPPDATA%\open-easy-web\open-media`)
- `linux/pipewire/` … Linuxで全アプリの音を高品質に変換する設定(**未検証**)
- `scripts/` … `sync-doc-versions.sh`(版番号の同期検査) / `android-local-build.ps1` / `doctor.ps1`(環境診断) ほか
- `.github/workflows/release.yml` … `v*` タグの push で全OS+APKをビルドしてリリースへ添付

## 運用ルール

1. **正直に書く**。確認していないことを「完了」と書かない。READMEの「現状と既知の制限」を、確認の都度、実態に合わせる。
2. **完成を言う前に実機で確かめる**(CIの成功は動作確認ではない)。画面は撮って目で見る(下の「試験の作法」)。
3. **DRMで保護された音声・映像は加工しない**(保護を外す処理は作らない)。システム音声の橋渡しは、受け取れたものを高品質に変換して別のDACへ出すだけで、受け取れない(無音になる)ものはそのまま。
4. **利用者の設定を勝手に変えない**。自動再生の既定・関連付けの登録は、画面のボタンを押したときだけ。変えるときは以前の値を控え、「解除」で戻せるようにする。管理者権限が要る操作(MSIの削除など)は、許可を得てから。
5. **Windows版が本命、Ubuntu(WSL)はテスト用**。Ubuntuのテストは Windows 版を閉じてから行い、終わったらすぐ止める(`pkill -x open-media`)。同時に起動しない。Windows版は `single-instance` で1つだけ起動する。
6. 秘密(更新の署名鍵・トークン・SSH鍵)は**リポジトリに入れない**。値を画面・コミット・ログに出さない。置き場所は下の「秘密情報」。
7. 版番号は `package.json` / `src-tauri/tauri.conf.json` / `src-tauri/Cargo.toml` を揃え、`README.md` / `README.en.md` の版表記も `bash scripts/sync-doc-versions.sh` で揃える(READMEに別の `x.y.z` 形式の数字を書くと検査が落ちる)。
8. 日本語と英語の両方を併記する(画面・README・CLAUDE・PORTING)。文書の正本は日本語。
9. コミットの末尾に `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>` を付ける。

## リリース手順

1. 版を上げる(上の7)→ コミット → `git push origin main`
2. `git tag vX.Y.Z && git push origin vX.Y.Z` → GitHub Actions が Windows / macOS(2種) / Linux / Android を作り、`latest.json` と署名(`.sig`)も添付する。
3. 完了は `gh run view <id> -R aon-co-jp/open-media --json status,conclusion,jobs` で**自分で確認する**(通知や `gh run watch` は当てにならないことがあった)。
4. 実機で、インストーラーを入れて起動・再生を確かめる。
- 自動更新: 起動時に `latest.json` を見て、新しい版があれば確認のうえ更新する。署名の秘密鍵はリポジトリのシークレット `TAURI_SIGNING_PRIVATE_KEY`(パスワード無し)。公開鍵は `tauri.conf.json`。

## 試験の作法

- **ビルド**: `cd src-tauri && cargo check`(約2〜4分)。実行ファイルは `npm run tauri build -- --no-bundle`(約17分)。インストーラーは `--bundles nsis`(署名のところで「秘密鍵が無い」と出るが、インストーラー本体はできる)。
- **単体テスト**: `cargo test --lib <名前>`。実機が要るものは `#[ignore]` で、`-- --ignored --nocapture` を付けて走らせる。
  - `real_cd`(音楽CD→排他+アップサンプルで再生、D:に音楽CDが必要) / `app_sequence`(アプリと同じ手順) / `loopback_real`(open-bar側、橋渡し) / `assoc_real`(関連付けの登録→解除) / `autoplay_real`(自動再生の有効化→元に戻す)
- **画面の確認**: ブラウザで見る場合は、`window.__TAURI__` の代役(スタブ)を付けた試験用ページを静的サーバーで配る。実アプリの画面は、PowerShellで撮る。**4K・拡大表示の画面では、撮影前に `SetProcessDPIAware()` を呼ぶ**(呼ばないと左上の一部しか写らない)。
- **更新の試験**: **`--no-bundle` で作った実行ファイルは更新に `.msi` を選んでしまう**(インストーラー版は `nsis` を選ぶ)。更新の試験は `--bundles nsis` のインストーラーを入れて行う。更新を割り込ませたくない試験は、環境変数 `HTTPS_PROXY=http://127.0.0.1:9` を付けて起動する。
- **Android**: 実機(USB)は `scripts/android-local-build.ps1 -Install`。CIが作るAPKとローカルのAPKは署名が違うので、入れ替えには先にアンインストールが要る。
- **Ubuntu(WSL)**: `.deb` を入れて起動。WSLgのウィンドウは `msrdc` が持つ(タイトル `open-media (Ubuntu)`)。

## 見つけた落とし穴(再発させない)

- 更新の権限(`updater:default` と `process:allow-restart`)が無いと、更新確認は黙って拒否される → `capabilities/desktop.json`。
- 命令を足したのに「Command … not found」→ `generate_handler!` の**もう一方の一覧**へ足し忘れ。
- 画面(`src/`)だけを変えても、Android・デスクトップとも**Rustの再ビルド**が要る(画面は埋め込み)。`lib.rs` の更新日時を進める。
- 再生開始直後、エンジンは一瞬「停止」と報告する。そこで終了と判断しない(`barSeenPlaying`)。再生が始まるとメッセージが空になるので、「再生中」を明示的に書き直す。
- **排他モードの間は、DACが使用中**で、別の処理は `0x8889000A` で開けない。テストの前に、アプリを止める。
- Windowsの自動再生は `EventHandlersDefaultSelection` が優先される(PowerDVDなどが自分を書く)。`UserChosenExecuteHandlers` だけでは負ける。控えは `HKCU\Software\open-media\AutoplayBackup*`。
- 日本語のWindowsの `reg query` は、既定値を `(既定)` と出す(英語の `(Default)` ではない)。両方に対応する。
- Ubuntuで日本語が四角(□)になる → 日本語フォントが無い。同梱フォント(`src/fonts/`、Noto Sans JP、SIL OFL)で解消。
- CIでWindowsのpopplerの取得が失敗 → `RUNNER_TEMP` のバックスラッシュと、zipの配置の変更(`cygpath` と `share/poppler` の探索で解消)。
- PowerShellで `gh ... --jq '...'` を引用符つきで渡すと崩れる。bash から呼ぶ。
- Pythonでファイルを書き換えるときは改行(CRLF/LF)を保つ(二重に変換すると `\r\r\n` になる)。

## 秘密情報(値は書かない)

- 更新の署名鍵: `F:\open-media-updater.key` と `.pub`(**別の場所にも保管**。無くすと更新を配れない)。GitHubのシークレット `TAURI_SIGNING_PRIVATE_KEY` に登録済み。
- GitHub: `gh auth` のログイン(組織 `aon-co-jp`)。
- VPS: `ssh conoha`(`~/.ssh/config`)。VPSでGitHubのprivate repoを取るトークンは設定済み。

## 現状と次にやること(2026-10-14)

- 公開: `v0.1.10`(自動更新・1つだけ起動・日本語フォント同梱・関連付け・自動再生)。
- 確認済み: Windows実機(インストール・更新・CD再生・橋渡し)、Android実機(MP4/FLAC)、Ubuntu(WSL、日本語の表示)。
- 未了:
  1. PowerDVDが先に開く件の、CDを入れ直した結果(本体の修正は `v0.1.8` 以降に入っている)
  2. DVD / Blu-rayの実ディスク再生、Blu-rayの自動再生のイベント名
  3. macOS実機、Android TV実機
  4. YouTube等へのループバック(音楽向けのみ)の実際の聴き比べ

## 文書の更新ルール

READMEの「現状」・本書・`PORTING.md` は、機能や確認が変わるたびに、日本語と英語の両方を更新し、コミットして push する(VPSの `/root/repository/open-media` も `git pull` で追従)。

## API 方針: REST 全廃・gRPC / Connect へ (2026-11-04)

### 日本語
- **REST は全廃する。新しい API は REST で作らない。** ブラウザや `curl` から呼ぶ API は **Connect の単純呼び出し**(`POST /<パッケージ>.<Service>/<Method>`、`content-type: application/json`、本文は JSON)、サービス間は **gRPC / gRPC-web**(RPoem の管理API `open_runo.admin.v1.Admin` と同じ流儀)。ストリーミングは、必要になってから。
- **既存の REST は、触るときに順に移す。** 移したら旧 REST の経路は消す。移行が終わるまで残るが、**新規には追加しない**。
- **JSON は RS-JSON に統一**する(読み込みは `from_str_secure` / `parse_secure` でサイズ・深さ・重複キーの上限つき、書き出しは `rust_json::fast`)。ブラウザの WASM に `prost` は入れない(サイズが増えるため)。
- **例外(自分たちの API ではなく、相手の規格が決めているもの)**: ACME、OAuth/OIDC のコールバック、第三者(GitHub など)からの Webhook、ヘルスチェック、静的ファイル配信、OTLP など。これらは規格どおりの HTTP を受ける。
- 参考実装: `RPoem`(`open_runo.admin.v1.Admin`)、`open-easy-web`(`server/src/connect.rs`、`proto/open_easy_web/admin/v1/admin.proto`)。
- ※ このリポジトリのコードが既に方針どおりかどうかは、各リポジトリの現状による。この節は方針の記録であり、コードの変更を意味しない。

### English
- **REST is being abolished. New APIs are not built as REST.** APIs called from browsers or `curl` use **Connect unary calls** (`POST /<package>.<Service>/<Method>`, `content-type: application/json`, JSON body); service-to-service calls use **gRPC / gRPC-web** (the same style as RPoem's admin API `open_runo.admin.v1.Admin`). Streaming only when it is actually needed.
- **Existing REST endpoints are migrated one by one, when they are touched.** The old REST route is removed once migrated. Until migration is finished they remain, but **no new ones are added**.
- **JSON is unified on RS-JSON**: reading with `from_str_secure` / `parse_secure` (size, depth and duplicate-key limits), writing with `rust_json::fast`. `prost` is not put into browser WASM (it would grow the binary).
- **Exceptions (shapes dictated by someone else's standard, not our own API)**: ACME, OAuth/OIDC callbacks, webhooks from third parties (e.g. GitHub), health checks, static file serving, OTLP, and so on. These accept plain HTTP as the standard requires.
- Reference implementations: `RPoem` (`open_runo.admin.v1.Admin`) and `open-easy-web` (`server/src/connect.rs`, `proto/open_easy_web/admin/v1/admin.proto`).
- Note: whether the code in a given repository already follows this policy depends on that repository. This section records the policy; it does not mean the code has been changed.

### Deutsch (KI-Übersetzung, redaktionell überarbeitet; noch nicht von Muttersprachlern geprüft)
- **REST wird vollständig abgeschafft; neue APIs entstehen nicht mehr als REST.** APIs, die aus dem Browser oder per `curl` aufgerufen werden, verwenden **unäre Connect-Aufrufe** (`POST /<Paket>.<Service>/<Methode>`, `content-type: application/json`, JSON-Body). Zwischen Diensten kommen **gRPC bzw. gRPC-web** zum Einsatz, im selben Stil wie die Admin-API von RPoem (`open_runo.admin.v1.Admin`). Streaming wird erst ergänzt, wenn es tatsächlich gebraucht wird.
- **Bestehende REST-Endpunkte werden schrittweise umgestellt, und zwar immer dann, wenn man ohnehin an ihnen arbeitet.** Sobald ein Endpunkt umgestellt ist, wird die alte REST-Route entfernt. Bis zum Abschluss der Migration bleiben die übrigen bestehen, es werden aber **keine neuen mehr hinzugefügt**.
- **JSON wird einheitlich über RS-JSON verarbeitet**: Gelesen wird mit `from_str_secure` bzw. `parse_secure` (mit Obergrenzen für Größe, Verschachtelungstiefe und doppelte Schlüssel), geschrieben mit `rust_json::fast`. `prost` wird nicht in das Browser-WASM aufgenommen, da es die Datei vergrößern würde.
- **Ausnahmen (Schnittstellen, deren Form ein fremder Standard vorgibt und die nicht zu unserer eigenen API gehören)**: ACME, OAuth/OIDC-Callbacks, Webhooks von Drittanbietern (z. B. GitHub), Health-Checks, die Auslieferung statischer Dateien, OTLP und Ähnliches. Diese nehmen, wie vom jeweiligen Standard verlangt, gewöhnliches HTTP entgegen.
- Referenzimplementierungen: `RPoem` (`open_runo.admin.v1.Admin`) und `open-easy-web` (`server/src/connect.rs`, `proto/open_easy_web/admin/v1/admin.proto`).
- Hinweis: Ob der Code eines einzelnen Repositorys diese Richtlinie bereits erfüllt, hängt vom jeweiligen Repository ab. Dieser Abschnitt dokumentiert lediglich die Richtlinie; er besagt nicht, dass der Code schon angepasst wurde.

### Русский (перевод выполнен с помощью ИИ и отредактирован; носителями языка пока не проверен)
- **От REST мы полностью отказываемся; новые API больше не создаются в стиле REST.** API, к которым обращаются из браузера или через `curl`, используют **унарные вызовы Connect** (`POST /<пакет>.<Service>/<Method>`, `content-type: application/json`, тело запроса — JSON). Для взаимодействия между сервисами применяются **gRPC и gRPC-web** — в том же стиле, что и административный API RPoem (`open_runo.admin.v1.Admin`). Потоковая передача данных добавляется лишь тогда, когда в ней действительно возникает необходимость.
- **Существующие REST-эндпоинты переводятся поэтапно — по мере того, как с ними приходится работать.** После перевода старый REST-маршрут удаляется. Пока миграция не завершена, оставшиеся эндпоинты сохраняются, но **новые не добавляются**.
- **Работа с JSON унифицирована на основе RS-JSON**: чтение — через `from_str_secure` или `parse_secure` (с ограничениями на размер, глубину вложенности и повторяющиеся ключи), запись — через `rust_json::fast`. `prost` в браузерный WASM не включается, поскольку это увеличило бы размер файла.
- **Исключения (интерфейсы, форму которых определяет чужой стандарт, а не наш собственный API)**: ACME, обратные вызовы OAuth/OIDC, вебхуки сторонних сервисов (например, GitHub), проверки работоспособности, раздача статических файлов, OTLP и тому подобное. Такие интерфейсы принимают обычный HTTP, как того требует соответствующий стандарт.
- Эталонные реализации: `RPoem` (`open_runo.admin.v1.Admin`) и `open-easy-web` (`server/src/connect.rs`, `proto/open_easy_web/admin/v1/admin.proto`).
- Примечание: соответствует ли код конкретного репозитория этой политике, зависит от самого репозитория. Данный раздел лишь фиксирует политику и не означает, что код уже изменён.

## API 方針の補足: 用語の整理と使い分け (2026-11-04)

### 日本語
**1つに統一するものではなく、別の層の話です。** 「REST の代わり」になるのは Connect・gRPC・GraphQL だけで、WASM は画面を作る技術です。

| 用語 | 何か | REST の代わりか |
|---|---|---|
| REST | URL と HTTP メソッドで操作を表す API の作り方 | 全廃する側 |
| **Connect** | `POST /サービス名/メソッド名` に JSON を送る形式。`curl` でもブラウザの `fetch` でも呼べる | はい(**採用**) |
| **gRPC** | 同じ「サービス/メソッド」の考え方を、バイナリ(protobuf)と HTTP/2 で行う形式。速く、ストリーミングも得意 | はい(**サービス同士に採用**) |
| gRPC-web | gRPC のブラウザ向けの変形版 | はい(必要なら) |
| GraphQL | 欲しい項目を問い合わせる形式 | 一部だけ(**問い合わせ(読み取り)専用**) |
| WASM | Rust をブラウザの中で動かす仕組み | いいえ(画面を作る技術) |

- **ブラウザの画面や `curl` から呼ぶ API は Connect**(POST、JSON を RS-JSON で読み書き)。ブラウザの WASM は素の gRPC を話せず、Connect なら `fetch` のままで、`prost` を足さずに済む(画面のサイズも増えない)。
- **サービス同士の通信(サーバー間、重い処理、ストリーミング)は gRPC。** 多くは Connect で足りるので、ストリーミングが必要になった所だけ gRPC に上げる。
- **GraphQL は、まとめて問い合わせたいときの読み取り専用。** 書き込み(操作)には使わない。
- **WASM は画面を作る技術として、そのまま使う。** 画面から呼ぶ API が Connect になっただけ。
- 外部の規格が形を決めるもの(ACME、OAuth のコールバック、第三者の Webhook、ヘルスチェック、静的ファイル、OTLP)は、規格どおりの HTTP のまま。
- **迷ったら Connect。**

### English
**These are not alternatives to unify; they sit at different layers.** Only Connect, gRPC and GraphQL can replace REST; WASM is a way to build the UI.

| Term | What it is | Replaces REST? |
|---|---|---|
| REST | API style that expresses operations through URLs and HTTP methods | The thing being abolished |
| **Connect** | `POST /Service/Method` with a JSON body; callable from `curl` and from a browser `fetch` | Yes (**adopted**) |
| **gRPC** | The same service/method idea over binary (protobuf) and HTTP/2; fast, good at streaming | Yes (**for service-to-service**) |
| gRPC-web | A browser-friendly variant of gRPC | Yes (if needed) |
| GraphQL | A query language: ask for exactly the fields you want | Partly (**read-only queries**) |
| WASM | Runs Rust inside the browser | No (a UI technology) |

- **APIs called from browser screens or `curl` use Connect** (POST, JSON read and written with RS-JSON). Browser WASM cannot speak plain gRPC; with Connect it stays a `fetch`, and `prost` is not needed (the binary does not grow).
- **Service-to-service calls (server to server, heavy work, streaming) use gRPC.** Connect is enough in most places; move a call to gRPC only where streaming is actually needed.
- **GraphQL is read-only**, for queries that gather several pieces of data. It is not used for writes (operations).
- **WASM stays as the way to build the UI.** The API it calls simply became Connect.
- Interfaces whose shape an outside standard dictates (ACME, OAuth callbacks, third-party webhooks, health checks, static files, OTLP) stay plain HTTP.
- **When in doubt, use Connect.**

### Deutsch (KI-Übersetzung, sprachlich überarbeitet; noch nicht von Muttersprachlern geprüft)
**Es geht nicht darum, eine einzige Technik auszuwählen – die Begriffe liegen auf unterschiedlichen Ebenen.** Als Ersatz für REST kommen nur Connect, gRPC und GraphQL in Frage; WASM dagegen ist eine Technik, mit der die Benutzeroberfläche gebaut wird.

| Begriff | Was ist das? | Ersatz für REST? |
|---|---|---|
| REST | Ein API-Stil, bei dem Operationen über URLs und HTTP-Methoden ausgedrückt werden | wird abgeschafft |
| **Connect** | `POST /Dienst/Methode` mit JSON im Body; aufrufbar mit `curl` ebenso wie mit `fetch` im Browser | ja (**gewählt**) |
| **gRPC** | Dasselbe Prinzip aus Dienst und Methode, aber über binäres protobuf und HTTP/2; schnell und gut für Streaming geeignet | ja (**zwischen Diensten**) |
| gRPC-web | Eine für den Browser angepasste Variante von gRPC | ja (bei Bedarf) |
| GraphQL | Abfragesprache, mit der man genau die benötigten Felder anfordert | teilweise (**nur für lesende Abfragen**) |
| WASM | Führt Rust-Code direkt im Browser aus | nein (Technik für die Oberfläche) |

- **APIs, die von Browseroberflächen oder per `curl` aufgerufen werden, verwenden Connect** (POST; JSON wird mit RS-JSON gelesen und geschrieben). WASM im Browser kann kein reines gRPC sprechen. Mit Connect bleibt es bei einem gewöhnlichen `fetch`, und `prost` ist nicht nötig – die WASM-Datei wird dadurch nicht größer.
- **Für die Kommunikation zwischen Diensten (Server zu Server, rechenintensive Aufgaben, Streaming) wird gRPC eingesetzt.** In den meisten Fällen reicht Connect aus; auf gRPC wird nur dort umgestellt, wo Streaming tatsächlich gebraucht wird.
- **GraphQL dient ausschließlich lesenden Abfragen**, wenn mehrere Informationen gebündelt abgefragt werden sollen. Für Schreibzugriffe (Operationen) wird es nicht verwendet.
- **WASM bleibt die Technik für die Oberfläche.** Geändert hat sich lediglich, dass die aufgerufene API nun auf Connect beruht.
- Schnittstellen, deren Form durch einen externen Standard festgelegt ist (ACME, OAuth-Callbacks, Webhooks von Drittanbietern, Health-Checks, statische Dateien, OTLP), bleiben gewöhnliches HTTP.
- **Im Zweifel: Connect.**

### Русский (перевод выполнен с помощью ИИ и литературно отредактирован; носителями языка пока не проверен)
**Это не варианты, из которых нужно выбрать один, а технологии разных уровней.** Заменить REST могут только Connect, gRPC и GraphQL; WASM же — это способ создания пользовательского интерфейса.

| Термин | Что это | Заменяет REST? |
|---|---|---|
| REST | Стиль построения API, при котором операции выражаются через URL и HTTP-методы | отменяется |
| **Connect** | `POST /Сервис/Метод` с телом в формате JSON; вызывается как из `curl`, так и из браузерного `fetch` | да (**выбран**) |
| **gRPC** | Тот же принцип «сервис — метод», но поверх двоичного формата protobuf и HTTP/2; работает быстро и хорошо подходит для потоковой передачи | да (**для связи между сервисами**) |
| gRPC-web | Адаптированный для браузера вариант gRPC | да (при необходимости) |
| GraphQL | Язык запросов: клиент запрашивает ровно те поля, которые ему нужны | частично (**только запросы на чтение**) |
| WASM | Позволяет выполнять код на Rust прямо в браузере | нет (технология для интерфейса) |

- **API, которые вызываются из браузерных интерфейсов или через `curl`, строятся на Connect** (POST; JSON читается и записывается через RS-JSON). Браузерный WASM не умеет работать с «чистым» gRPC. С Connect достаточно обычного `fetch`, а `prost` не требуется — размер WASM-файла не увеличивается.
- **Для обмена между сервисами (сервер — сервер, ресурсоёмкие задачи, потоковая передача) применяется gRPC.** В большинстве случаев достаточно Connect; на gRPC переходят только там, где потоковая передача действительно необходима.
- **GraphQL используется только для чтения**, когда нужно получить сразу несколько связанных данных. Для записи (операций) он не применяется.
- **WASM по-прежнему остаётся технологией для интерфейса.** Изменилось лишь то, что вызываемый им API теперь построен на Connect.
- Интерфейсы, форма которых задана внешним стандартом (ACME, обратные вызовы OAuth, вебхуки сторонних сервисов, проверки работоспособности, статические файлы, OTLP), остаются обычным HTTP.
- **Если есть сомнения — выбирайте Connect.**

## 公開サイト(easy-web.tokyo)の引き継ぎ(2026-11-07)
- `/open-media/` = `webpage/index.html`(最新リリースをGitHub APIから自動表示)。`open-media-web.service`(`python3 -m http.server 8117`、`WorkingDirectory=/root/easy-web.tokyo/open-media/webpage`)+ `open-web-server` の `domains.toml`(`path_prefix="/open-media"`、`strip_prefix=true`、`127.0.0.1:8117`)。VPSは `git pull --ff-only` だけで反映(再起動不要)。
- `/open-media/demo/` = `webpage/demo/`(**`python scripts/build-demo.py` で `src/` から作る**。エンジンの代役は `webpage/demo-src/demo-stub.js`)。画面を変えたら再実行してコミット。確認時、ブラウザのキャッシュで古いスタブが残る→`fetch(url,{cache:'reload'})`。
- **トップページの紹介カードは完了(2026-11-07)**: `open-easy-web-app/server/src/main.rs` の `media_banner_html()`(コミット `6b01170`)。VPSでのビルドには、横に姉妹の `vps-tidy`(`/root/repository/vps-tidy`)が要る。手順: `cd /root/repository/open-easy-web-app/server && cargo build --release -j 2` → `systemctl restart open-easy-web.service` → トップに `open-media-intro` が出るか確認。管理者向けOTPは、静的な公開ページには不要(管理ページを足すときは、既存のopen-easy-web OTPに載せる)。
- 未確認: PowerDVDより先にopen-mediaが開くか(CDの入れ直し)、DVD/Blu-ray実ディスク、macOS・Android TV実機。

## 2026-11-17 再開用メッセージ(open-media)

再開するリポジトリ: `F:\open-media`(aon-co-jp/open-media)と`F:\runo`(メタ索引)。VPSは`ssh conoha`の`/root/easy-web.tokyo/open-media`・`/root/repository/open-media`・`/root/repository/open-easy-web-app`。まず `git pull --ff-only` で最新にし、open-mediaの`CLAUDE.md`「公開サイト(easy-web.tokyo)の引き継ぎ」と`PORTING.md`第9章を読む。確認済み(2026-11-07〜17): `/open-media/`と`/open-media/demo/`が200で公開、トップページの紹介カード(`media_banner_html()`、open-easy-web-app `6b01170`)反映済み、docs `1eeec5c`。未了・未確認: (1)CD再挿入でPowerDVDではなくopen-mediaが開くか(実機で本人が確認)、(2)DVD/Blu-rayの実ディスク、(3)macOS・Android TV実機、(4)easy-web.tokyoにまだ載っていない他プロジェクトの紹介ページ(洗い出しから)、(5)管理者ページを足す場合のみ既存open-easy-webのメールOTPに載せる(静的な公開ページには不要)。注意: UI(`src/`)を直したら`python scripts/build-demo.py`でデモを作り直してコミット。シークレット(`F:\open-media-updater.key`等)の値は出さない。Windowsが基本・Ubuntu(WSL)は試験用で同時起動しない。


## HANDOFF 2026-11-18 別アカウントでの再開用 / Resume on another account

**日本語**: AIアップミックス(HT-Demucs)のGPU版(`ort`+DirectML、`src-tauri/src/engine/ai_upmix.rs`)は、DirectML込みでコンパイル成功・単体テスト6件成功(2026-11-18)。**未了**: 実モデルでのGPU推論の通し確認(モデルがこのPCに無い。取得はダウンロードなので許可を得てから。`tools/demucs-onnx-patch/`または新リポジトリ[`tract-onnx-patch`](https://github.com/aon-co-jp/tract-onnx-patch)でtract用にパッチ→`MAKE_DISK_DEMUCS_MODEL_DIR`に置く→GPU/CPUの出力一致と速度を測る)。ビルド用の`CARGO_TARGET_DIR`は`F:\open-media\target-ai`。
**English**: The GPU build of AI upmix (HT-Demucs; `ort` + DirectML, `src-tauri/src/engine/ai_upmix.rs`) compiles with DirectML and its 6 unit tests pass (2026-11-18). **Open**: an end-to-end GPU inference run with the real model (not on this PC; fetching it is a download, so ask first; patch it for tract with `tools/demucs-onnx-patch/` or the new repo [`tract-onnx-patch`](https://github.com/aon-co-jp/tract-onnx-patch), put it in `MAKE_DISK_DEMUCS_MODEL_DIR`, then compare GPU vs CPU output and speed). Build with `CARGO_TARGET_DIR=F:\open-media\target-ai`.

## 2026-11-19 AIアップミックスの実モデル検証 / Real-model check of AI upmix

**日本語**: 実モデル(HT-Demucs、StemSplitio配布、`tract-onnx-patch`でパッチ→.onnx約148MB+外部データ約2GB)で、`cargo test --release --lib gpu_matches_cpu -- --ignored --nocapture`(`MAKE_DISK_DEMUCS_MODEL_DIR`と、DirectML対応`onnxruntime.dll`を指す`ORT_DYLIB_PATH`が必要)を実行した。
- **CPU(tract、最適化ビルド)**: モデル読み込み58.6秒、7.8秒ぶんの1チャンクが15.0秒(実時間の約2倍)。出力は有音。
- **onnxruntime CPU(Python、参考)**: 同じチャンクが約2.9秒(tractの約5倍速い)。
- **GPU(DirectML)**: このPC(GeForce GT 730 2GB)では、元モデル・パッチ済みモデルとも、最適化レベルやデバイス指定を変えても初期化が`80070057`で失敗する(Pythonのonnxruntime-directmlでも同じ)。**GPUでの推論と、GPU/CPUの出力一致は未検証**。原因はVRAM不足と断定できない: 同じGPUで小さなモデル(MatMul・int64のGather)はDirectMLで動くので、このモデルのグラフ固有の問題(onnxruntimeのissue #27118では、Transformer系でint64のGather/ScatterNDがあると同じ`80070057`になり、CPUでは動くと報告)の可能性がある。失敗時にCPU(tract)へ落ちる動作は確認できた。
- **次の判断**: tractは遅い。onnxruntime(CPU)を中間のフォールバックにすれば約5倍速いが、`onnxruntime.dll`(約21MB)を同梱する必要がある(配布サイズと純Rustの方針とのトレードオフ)。
- モデルの置き場は`F:\open-media\_model`(gitの対象外、約5GB)。

**English**: Ran `cargo test --release --lib gpu_matches_cpu -- --ignored --nocapture` on the real HT-Demucs (patched with `tract-onnx-patch`; ~148 MB .onnx + ~2 GB external data), with `MAKE_DISK_DEMUCS_MODEL_DIR` and `ORT_DYLIB_PATH` pointing at a DirectML-enabled `onnxruntime.dll`.
- **CPU (tract, release build)**: model load 58.6 s; one 7.8 s chunk takes 15.0 s (about 2x slower than real time); output is non-silent.
- **onnxruntime CPU (Python, for reference)**: the same chunk takes ~2.9 s (about 5x faster than tract).
- **GPU (DirectML)**: on this PC (GeForce GT 730, 2 GB) initialization fails with `80070057` for both the original and the patched model regardless of optimization level or device id (same with Python onnxruntime-directml). **GPU inference and GPU/CPU output agreement are unverified**; the cause is not necessarily VRAM: on the same GPU small models (MatMul, int64 Gather) run on DirectML, so it may be specific to this model's graph (onnxruntime issue #27118 reports the same `80070057` for Transformer models with int64 Gather/ScatterND, working on CPU) . The fallback to CPU (tract) on failure was confirmed.
- **Decision pending**: tract is slow. Using onnxruntime (CPU) as an intermediate fallback would be ~5x faster but requires shipping `onnxruntime.dll` (~21 MB), a trade-off against download size and the pure-Rust policy.
- The model lives in `F:\open-media\_model` (untracked, ~5 GB).

## 2026-11-19 AIアップミックス: onnxruntime(CPU)を中継ぎに追加 / onnxruntime (CPU) as the middle fallback

**日本語**: `ai_upmix.rs`の読み込み順を **GPU(DirectML) → onnxruntime(CPU) → 純Rust tract** にした(`load_backend`)。実モデルで、onnxruntime(CPU)は読み込み8.8秒・1チャンク2.7秒、tract(読み込み58.5秒・15.2秒)の約5.6倍速く、出力はtractと相対RMS誤差0.19%で一致(手動試験`gpu_matches_cpu_on_real_model`)。`onnxruntime`のライブラリは実行時に探す: 環境変数`ORT_DYLIB_PATH` → 実行ファイルの隣 → `plugins/ai-upmix/onnxruntime/`。**見つからなければ今までどおりtractへ落ちる**(動作は壊れない)。**未了**: インストーラーへの`onnxruntime.dll`(DirectML対応ビルド約21MB+`DirectML.dll`約18MB、MIT)の同梱(CIで取得して`bundle.resources`で実行ファイルの隣へ置く)。同梱するまでは、利用者がdllを置かない限りtractのままで速くならない。macOS/Linuxは`libonnxruntime`を同様に探す(未検証)。
**English**: The load order in `ai_upmix.rs` is now **GPU (DirectML) -> onnxruntime (CPU) -> pure-Rust tract** (`load_backend`). On the real model onnxruntime (CPU) loads in 8.8 s and runs a chunk in 2.7 s, about 5.6x faster than tract (58.5 s / 15.2 s), and its output matches tract with a relative RMS error of 0.19% (manual test `gpu_matches_cpu_on_real_model`). The runtime library is located at run time: env `ORT_DYLIB_PATH` -> next to the executable -> `plugins/ai-upmix/onnxruntime/`. **If it is not found, it falls back to tract as before** (nothing breaks). **Open**: bundling `onnxruntime.dll` (DirectML build, ~21 MB, plus `DirectML.dll` ~18 MB, MIT) in the installer (fetch in CI, place next to the executable via `bundle.resources`). Until it is bundled, tract is used and nothing gets faster unless the user places the DLL. macOS/Linux look for `libonnxruntime` the same way (untested).

## 2026-11-20 低VRAM・VRAM無し端末(VPS・PC・タブレット・スマホ)でのAI/LLMのノウハウ / Low-VRAM AI know-how
日本語: AI・LLMを使う機能(推論・要約・補完・OCR等)は、[aruaru-llm/docs/LOW-VRAM-KNOWHOW.md](https://github.com/aon-co-jp/aruaru-llm/blob/main/docs/LOW-VRAM-KNOWHOW.md) に従う: 短い文脈・上限・タイムアウト、VPSで重い推論を直接回さない、メモリが足りなければ小さいモデルへ自動で下げる。広い桁(FP64以上)は本番で使わず、試験の正解にだけ使う。
English: Features that use AI/LLMs follow the file above: short context, caps and timeouts, no heavy inference directly on the VPS, auto-downgrade to a smaller model when memory is short. Wide floats (FP64 and above) are for test oracles only, not production.

## Versionless API の方針 / Versionless API policy (2026-11-25)
**日本語**: このリポジトリのAPIは **Versionless**(URL・パッケージ名に `v1` 等を付けず、互換性を壊さず足すだけで進化させる)。欄は足すだけ・足す欄は省略可能・知らない欄は無視・名前変更は新名を足して旧を非推奨に(期限は既定で6か月以上、使用0を確認してから削除)・enumは未知の値を許容・安全上の緊急修正は例外。既存の `.v1` は呼び出し側を壊さないよう当面残し、版なしの別名を追加して段階的に畳む。詳細・出典は [`runo/API-POLICY.md`](https://github.com/aon-co-jp/runo/blob/main/API-POLICY.md) 末尾。適用はこれから順に行う。
**English**: This repository's APIs are **Versionless**: no `v1` in URLs or package names; evolve by adding only, without breaking compatibility. Only add fields, new fields are optional, ignore unknown fields, rename by adding the new name and deprecating the old (default deadline 6 months or more, remove only after confirming zero use), tolerate unknown enum values, emergency security fixes are the exception. Existing `.v1` names stay for now so callers do not break; a versionless alias is added and `.v1` is retired in stages. Details and sources: the end of [`runo/API-POLICY.md`](https://github.com/aon-co-jp/runo/blob/main/API-POLICY.md). Rollout is step by step.

## 完成まで作り切る方針 / Finish everything policy (2026-11-27)
**日本語**: 全リポジトリで、**未確認は自動で確認し、未実施は実施し、未了は完成させる**(確認を求めず進める)。使用頻度が低いと判断される機能や、**1から作り直す大規模開発になる内容でも、やめずに最後まで開発・TEST・DEBUGする**(別の方式で済ませない、後回しにしない)。進め方: 調査(英語・日本語の検索とGitHub) → 設計 → 実装 → 実機/実データで確認 → 失敗は原因を直して再試験 → README・CLAUDE・PORTING・POLICY を日英で更新 → push。「できた」と書くのは実測した範囲だけ、確認できなかった所は「未確認」と正直に書く。例外(確認を取る): 元に戻せない削除、秘密の公開、所有者の認証・決済・実機操作が要るもの、利用者のシステム設定の変更。
**English**: In every repository, **verify what is unverified, do what is not yet done, and finish what is unfinished** automatically, without asking. Even features that look rarely used, or work that means **a large rewrite from scratch, are developed, tested and debugged to the end** (no substituting another approach, no postponing). Method: research (English and Japanese search plus GitHub) -> design -> implement -> verify on real devices or data -> fix causes and retest on failure -> update README, CLAUDE, PORTING and POLICY in Japanese and English -> push. Write "done" only for what was measured, and say "unverified" honestly for the rest. Exceptions that still need confirmation: irreversible deletions, publishing secrets, anything needing the owner's authentication, payment or real-device actions, and changes to the user's system settings.
## 2026-12-03 Linux での試験 / Tests on Linux

**日本語**: WSL(Ubuntu-24.04)に ffmpeg 6.1.1 を入れて `src-tauri/binaries` に置くとビルドできます。Windows 形式のパスを Linux で解析する処理を直し、`cargo test` は152件成功。**未了**: 依存の監査で脆弱性2件が残っています。依存を一括更新すると `ort` の部分がビルドできなくなるため、個別の更新が必要です。

**English**: On WSL (Ubuntu-24.04), installing ffmpeg 6.1.1 and placing it in `src-tauri/binaries` lets the app build. Fixed parsing of Windows-style paths on Linux; `cargo test` passes 152 tests. **Open**: the audit still reports 2 vulnerabilities; a blanket dependency update breaks the `ort` code, so targeted updates are needed.

## 2026-12-04 依存の更新(version-control 通知)/ Dependency updates
**日本語**: lopdf 0.47→0.48(`Object::Real` が f64 になったため試験の1か所を修正)。実測(Windows): `cargo test` 159件成功(20件は対象外)。
**English**: lopdf 0.47→0.48 (`Object::Real` is now f64; one test line changed). Verified on Windows: `cargo test` passes 159 tests (20 ignored).

## 2026-12-05 Windows インストーラー / Windows installer

**日本語**: 今後の Windows の配布は `.exe`(NSIS)だけです(`.msi` は作りません)。旧 MSI 版は NSIS インストーラーが検出して置き換える想定ですが、実機の試験は未実施です。次のタグから有効です。

**English**: From the next tag Windows ships `.exe` (NSIS) only, no `.msi`. The NSIS installer is expected to detect and replace an old MSI install; this has not been tested on a machine.

## 2026-12-05 追記: 色の自動補正・AVIの通し再生・各環境の確認
追加の命令: `editor_exact_frame`(停止中の映像を書き出しと同じ処理の短い動画に置き換え)、`editor_proxy`(直接再生できない形式の10秒区間)。再生中の色は、ffmpegの`eq`と同じ計算のSVG行列2段(間に恒等の`feComponentTransfer`を挟む。無いと値の頭打ちが起きない)。書き出しの1コマとの画面上の平均差(0〜255): 720p 弱い補正 4.2→1.3、強い補正 10.6→2.6、SD 弱い 7.7→3.4、SD 強い 21.5→17.7(SDの強い補正は再生中の差が大きく、停止すれば一致)。色の指定が無いHD素材は、静止画と代わりの映像で709を指定。35秒のAVIを区切りをまたいで通し再生し(区切りで約0.5秒の遅れ)、マウス操作(開始・終了・区間・カット・コマ送り・コマ一覧・テロップ・全体再生)を確認。タッチはWindowsアプリへの模擬入力で確認(実機の指ではない)。Android実機(Android 15)はローカルビルドが起動直後に落ちたためスクリプトを修正(`WRY_ANDROID_*`の指定)、起動と案内表示を確認し、試験後にアンインストール。Android版はffmpeg未同梱で編集不可。`build.rs`は`../src`の変更で作り直すようにした。macOSとWindowsインストーラーは`.github/workflows/editor-check.yml`で確認。利用者PCの既存インストールには触っていない。未了: リリース、SDを拡大して書き出すと色の規格の扱いで見え方が変わる可能性(未調査)、`engine/ai_playback.rs`の旧REST。

## 2026-12-05 追記: CIでの確認結果
`editor-check`(実行 47489944589)が3つとも成功。`editor::`・`lossless::`・`smartcut::` を本物のffmpegで Windows・macOS・ubuntu-22.04 実行。Windows ランナーでは NSIS インストーラーを黙ってインストール→起動→AVIを追加して通し再生と書き出し→アンインストールまで成功。未確認: 署名付きの配布版と自動更新、利用者PCでの既存版からの上書き、macOS / Linux の画面操作、実機の指でのタッチ。
