# open-media: 引っ越しガイドとOS別の状況

<!-- status-2026-11-19 -->
## いまの状態(2026-11-19、やさしく)

- **v0.1.11 を公開しました。** Windows・Mac・Linux 用のインストーラーが入っています。
- **AI サラウンドが速くなりました。** 動く順番は「GPU → onnxruntime(CPU)→ tract」です。onnxruntime は、つまずいたときの中継ぎで、tract より約5.6倍速く、答えもほぼ同じです。Windows のインストーラーには onnxruntime を入れてあり、中身を開いて確かめました。
- **まだ直っていないこと**: ① Windows ARM64 版(ffmpeg を取ってくる手順が足りない)、② Android の APK(原因を調べ中)、③ GPU でこのモデルが動かない理由(わからないまま)。

<!-- plain-language-2026-11-19 -->
## やさしい説明(引っ越し・再開のしかた)

**別のパソコンやアカウントで続きをするときの、いちばん短い手順です。**

1. リポジトリを取ってくる(`git clone https://github.com/aon-co-jp/open-media`)。
2. Rust(`cargo`)と Node.js を入れる。Windows ではさらに WebView2 が必要です(たいてい最初から入っています)。
3. AI サラウンドを試すなら、モデルを自分で用意します(大きいので、勝手にはダウンロードしません)。`tract-onnx-patch` で整えて `MAKE_DISK_DEMUCS_MODEL_DIR` に置きます。
4. 続きの作業は、このファイルの下の「再開用メッセージ」から読みます。

**いまの未了(やさしく)**: ① GPU(DirectML)でモデルが動かない原因の調べ直し、② インストーラーに onnxruntime が入ったかの確認(v0.1.11 のリリース後)、③ DVD/Blu-ray の実ディスク確認、④ macOS・Android TV の実機確認。

**言語 / Languages**: 日本語(このページ・正本) | [English](PORTING.en.md)
関連: [`CLAUDE.md`](CLAUDE.md)(開発ルール) / [`README.md`](README.md)

別のPC(新しい開発機)へ、開発環境ごと「お引越し」するための手順と、OSごとの対応状況をまとめる。
**リポジトリ(コード・文書・スクリプト)は GitHub と VPS にある。リポジトリに入らないもの(鍵・認証・実行ファイルの部品)だけを、別に運ぶ。**

## 1. 引っ越しの全体像(チェックリスト)

- [ ] ① 新しいPCに道具を入れる(第2章)。`powershell -File scripts\doctor.ps1` で不足を確かめる
- [ ] ② リポジトリを取得する(第3章)
- [ ] ③ **鍵・認証を安全な方法で運ぶ**(第4章。リポジトリ・チャット・メールに貼らない)
- [ ] ④ 動作確認(第5章)
- [ ] ⑤ 旧PCで、必要なら後片付け(第6章)

## 2. 新しいPCに入れる道具(Windows)

| 道具 | 用途 | 入れ方の例 |
|---|---|---|
| Git / GitHub CLI(`gh`) | 取得・push・リリース確認 | `winget install Git.Git GitHub.cli`、`gh auth login`(組織 `aon-co-jp`) |
| Rust(stable、MSVC) | ビルド | `rustup`(Visual Studio Build Tools の「C++によるデスクトップ開発」が必要) |
| Node.js 20 以上 | Tauri CLI・画面のビルド | `winget install OpenJS.NodeJS.LTS` |
| WebView2 | 実行(Windows 11 は標準) | 通常は不要 |
| ffmpeg / ffprobe / poppler / rs-FFmpeg / rs-xorriso | 同梱の部品(CIが用意) | **ローカルで実行ファイルを作るときだけ必要**。`scripts/fetch-ffmpeg-sidecars.sh` / `fetch-poppler-sidecars.sh` / `build-rs-tribute-sidecars.sh`(隣のフォルダに `rs-FFmpeg`・`rs-xorriso` をcloneしておく)。または旧PCの `src-tauri/binaries/` を丸ごとコピー |
| Android(任意) | APKのローカルビルド・実機試験 | Android SDK + **NDK 27.1.12297006** + Java 17 + `rustup target add aarch64-linux-android` + `adb` |
| WSL の Ubuntu(任意、**テスト用**) | Linux版の確認 | `wsl --install -d Ubuntu`、`sudo apt install libwebkit2gtk-4.1-dev libasound2-dev libappindicator3-dev librsvg2-dev patchelf` ほか、`.deb` を入れて試す |
| 音楽CDが読める光学ドライブ・USB DAC(任意) | 実機の再生試験 | CDの試験は `D:` を想定(`OPEN_MEDIA_CD` 環境変数で変更) |

Mac・Linuxの開発機へ移す場合: Rust・Node・Tauriの前提(Linuxは `libwebkit2gtk-4.1-dev` など、macOSは Xcode Command Line Tools)を入れれば、同じコードベースでビルドできる(**macOSは未確認**)。排他モード・システム音声の橋渡し・自動再生・関連付け・音楽CDの取り込みは Windows 専用。

## 3. リポジトリの取得

```
git clone https://github.com/aon-co-jp/open-media.git
cd open-media
npm install
cd src-tauri && cargo check
```

- **open-bar など依存は、Cargoが GitHub から自動で取得する**(`Cargo.toml` に版を固定してある)。別途cloneは不要。
- メタ索引リポジトリ `RUNO`(`F:\runo`)は、全プロジェクトの入口と引き継ぎ(`CLAUDE.md` の HANDOFF)を持つ。必要なら一緒にcloneする。
- **VPS(conoha)にも同じリポジトリがある**: `/root/repository/open-media`。新PCから `ssh conoha` でき、`git pull` で追従する。VPSを経由した引っ越しも可能: 旧PCで push 済みなら、新PCは GitHub から clone するだけでよい。

## 4. 運ぶもの(リポジトリに無い。**安全な方法で**)

| もの | 旧PCでの場所(例) | 新PCでの扱い |
|---|---|---|
| **更新の署名鍵**(秘密鍵) | `F:\open-media-updater.key`(`.pub`は公開鍵で、`tauri.conf.json` にも入っている) | 旧PCから**暗号化したUSB等**で運ぶ。**無くすと、既存の利用者へ自動更新を配れなくなる**(鍵を作り直すと、旧版は手動の入れ替えが必要)。GitHubのシークレット `TAURI_SIGNING_PRIVATE_KEY` には登録済みなので、CIのリリース自体は新PCに鍵が無くても動く |
| GitHub の認証 | `gh auth` | 新PCで `gh auth login`(トークンは運ばず、ログインし直す) |
| VPS への SSH 鍵 | `~/.ssh/`、`~/.ssh/config`(`Host conoha`) | 鍵と設定を安全に運ぶ。VPSの `authorized_keys` に新PCの公開鍵を足してもよい |
| Claude Code の記憶 | `%USERPROFILE%\.claude\projects\F--runo\memory\` | 新PCの同じ場所へコピー(プロジェクトのパス名が違うときは、フォルダ名を新しいパスに合わせる) |
| テスト用の素材 | `F:\open-media-test\`(ビルドのログ・撮った画面・インストーラー・試験の動画) | **不要**。必要なら作り直せる |
| 同梱の部品の実行ファイル | `src-tauri/binaries/` | 第2章のとおり。リポジトリには入れない(大きいため) |

**運んではいけないもの**: 鍵や認証の値を、リポジトリ・チャット・メールの本文・ログに貼ること。

## 5. 新PCでの動作確認

```
powershell -File scripts\doctor.ps1                  # 道具の確認
cd src-tauri; cargo check                            # ビルドが通るか(約2〜4分)
cargo test --lib assoc                               # 単体テスト
cargo test --lib real_cd -- --ignored --nocapture    # 実機: 音楽CDをD:に入れて(排他モードのDACが要る)
npm run tauri build -- --bundles nsis                # インストーラーを作る(約20分。署名の所は「秘密鍵が無い」と出てよい)
```

- インストーラーを入れて、起動・再生・アンインストールまで確かめる。
- 自動再生・関連付けのボタンは、押すと**そのPCの設定が変わる**。試したあと「解除」で元に戻す。
- リリースを出す試験は、`CLAUDE.md` の「リリース手順」のとおり。

## 6. 旧PCの後片付け(任意)

- このPCで自動再生の既定を open-media にしてあれば、アプリの「解除」を押す(以前の値に戻る)。
- 更新の署名鍵のコピーを、安全に消すか保管する。
- `F:\open-media-test\` と `%TEMP%\make-disk-player\`(再生用の一時ファイル)は削除してよい。

## 7. OS別の対応状況(2026-10-14)

| OS | 提供 | 確認したこと | 未確認・制限 |
|---|---|---|---|
| Windows | `.exe`(NSIS) / `.msi` | 実機: インストール・起動・アンインストール・自動更新・CD再生(352.8kHz/32bit)・橋渡し(384kHz/32bit)・1つだけ起動 | DVD/Blu-rayの実ディスク、自動再生の実際の動作(CDの入れ直し) |
| macOS | `.dmg`(Apple Silicon / Intel) | CIのビルドのみ | **実機は未確認**。排他モード・DoP・CD取り込みは非対応 |
| Linux(Ubuntu) | `.deb` / `.rpm` / `.AppImage` | WSLでインストール・起動・日本語の表示 | 音声デバイスでの再生は未確認。PipeWire設定は未検証。排他モード等は非対応 |
| Android(スマホ・タブレット) | APK(未署名、サイドロード) | 実機(Android 14): MP4・FLACの再生、画面の整理、十字キーの操作 | open-barのエンジンは無し(WebViewで再生)。映像の変換は無し |
| Android TV | 同じAPK | 起動口(leanback)と十字キーの見やすさを設定 | **TV実機は未確認** |
| iPhone / iOS | なし | — | 未対応(試験機が無い) |

## 8. つまずいたとき

- ビルドが `resource path ... binaries/... doesn't exist` で止まる → 同梱の部品が無い。第2章の部品を `src-tauri/binaries/` に置く(中身が空のファイルでも `cargo check` は通る)。
- `tauri android build` が「シンボリックリンクを作れない」で失敗する(Windowsの開発者モードが無効) → `scripts/android-local-build.ps1`。
- 更新が動かない → `CLAUDE.md` の「見つけた落とし穴」(権限・`--no-bundle` は `.msi` を選ぶ)。
- 排他モードで音が出ない・`0x8889000A` → 別のアプリがDACを使用中(open-media自身を含む)。止める。
- Ubuntuで日本語が四角 → 同梱フォントで解消済み(`v0.1.9` 以降)。
- CIの結果の見方 → `gh run view <id> -R aon-co-jp/open-media --json status,conclusion,jobs`(bashから)。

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

## 9. 公開サイト(easy-web.tokyo)の引っ越し

- **紹介・ダウンロード** `https://easy-web.tokyo/open-media/` = リポジトリの `webpage/index.html`(最新リリースをGitHub APIから自動表示)。**デモ** `/open-media/demo/` = `webpage/demo/`(`python scripts/build-demo.py` で `src/` から作る)。
- **VPSの置き場所**: `/root/easy-web.tokyo/open-media`(リポジトリのclone)。更新は `git pull --ff-only` だけ(再起動不要)。
- **配信**: `/etc/systemd/system/open-media-web.service`(`WorkingDirectory=/root/easy-web.tokyo/open-media/webpage`、`ExecStart=/usr/bin/python3 -m http.server 8117 --bind 127.0.0.1`、`Restart=always`)+ `open-web-server` の `domains.toml` に `host="easy-web.tokyo"`、`backend="open_runo"`、`backend_addr="127.0.0.1:8117"`、`path_prefix="/open-media"`、`strip_prefix=true`。前面は nginx ではなく `open-web-server`。
- **トップページの紹介カード**: `open-easy-web-app/server/src/main.rs` の `media_banner_html()`。ビルドには `vps-tidy`・`RS-JSON`・`RPoem`・`open-raid-z` が横に必要(`/root/repository/` 以下)。
- 新しいVPSへ移すときは、上の4点(clone・unit・domains.toml・トップのカード)を作り直し、`curl -I https://easy-web.tokyo/open-media/` と `/open-media/demo/` が200か確かめる。

## 10. 2026-11-17 再開用メッセージ(open-media)

別のアカウントで再開するときは、次をそのまま貼り付ける。

> 再開するリポジトリ: `F:\open-media`(aon-co-jp/open-media)と`F:\runo`(メタ索引)。VPSは`ssh conoha`の`/root/easy-web.tokyo/open-media`・`/root/repository/open-media`・`/root/repository/open-easy-web-app`。まず `git pull --ff-only` で最新にし、open-mediaの`CLAUDE.md`「公開サイト(easy-web.tokyo)の引き継ぎ」と`PORTING.md`第9章を読む。確認済み(2026-11-07〜17): `/open-media/`と`/open-media/demo/`が200で公開、トップページの紹介カード(`media_banner_html()`、open-easy-web-app `6b01170`)反映済み、docs `1eeec5c`。未了・未確認: (1)CD再挿入でPowerDVDではなくopen-mediaが開くか(実機で本人が確認)、(2)DVD/Blu-rayの実ディスク、(3)macOS・Android TV実機、(4)easy-web.tokyoにまだ載っていない他プロジェクトの紹介ページ(洗い出しから)、(5)管理者ページを足す場合のみ既存open-easy-webのメールOTPに載せる(静的な公開ページには不要)。注意: UI(`src/`)を直したら`python scripts/build-demo.py`でデモを作り直してコミット。シークレット(`F:\open-media-updater.key`等)の値は出さない。Windowsが基本・Ubuntu(WSL)は試験用で同時起動しない。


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

## Versionless API の方針 / Versionless API policy (2026-11-25)
**日本語**: このリポジトリのAPIは **Versionless**(URL・パッケージ名に `v1` 等を付けず、互換性を壊さず足すだけで進化させる)。欄は足すだけ・足す欄は省略可能・知らない欄は無視・名前変更は新名を足して旧を非推奨に(期限は既定で6か月以上、使用0を確認してから削除)・enumは未知の値を許容・安全上の緊急修正は例外。既存の `.v1` は呼び出し側を壊さないよう当面残し、版なしの別名を追加して段階的に畳む。詳細・出典は [`runo/API-POLICY.md`](https://github.com/aon-co-jp/runo/blob/main/API-POLICY.md) 末尾。適用はこれから順に行う。
**English**: This repository's APIs are **Versionless**: no `v1` in URLs or package names; evolve by adding only, without breaking compatibility. Only add fields, new fields are optional, ignore unknown fields, rename by adding the new name and deprecating the old (default deadline 6 months or more, remove only after confirming zero use), tolerate unknown enum values, emergency security fixes are the exception. Existing `.v1` names stay for now so callers do not break; a versionless alias is added and `.v1` is retired in stages. Details and sources: the end of [`runo/API-POLICY.md`](https://github.com/aon-co-jp/runo/blob/main/API-POLICY.md). Rollout is step by step.

## 完成まで作り切る方針 / Finish everything policy (2026-11-27)
**日本語**: 全リポジトリで、**未確認は自動で確認し、未実施は実施し、未了は完成させる**(確認を求めず進める)。使用頻度が低いと判断される機能や、**1から作り直す大規模開発になる内容でも、やめずに最後まで開発・TEST・DEBUGする**(別の方式で済ませない、後回しにしない)。進め方: 調査(英語・日本語の検索とGitHub) → 設計 → 実装 → 実機/実データで確認 → 失敗は原因を直して再試験 → README・CLAUDE・PORTING・POLICY を日英で更新 → push。「できた」と書くのは実測した範囲だけ、確認できなかった所は「未確認」と正直に書く。例外(確認を取る): 元に戻せない削除、秘密の公開、所有者の認証・決済・実機操作が要るもの、利用者のシステム設定の変更。
**English**: In every repository, **verify what is unverified, do what is not yet done, and finish what is unfinished** automatically, without asking. Even features that look rarely used, or work that means **a large rewrite from scratch, are developed, tested and debugged to the end** (no substituting another approach, no postponing). Method: research (English and Japanese search plus GitHub) -> design -> implement -> verify on real devices or data -> fix causes and retest on failure -> update README, CLAUDE, PORTING and POLICY in Japanese and English -> push. Write "done" only for what was measured, and say "unverified" honestly for the rest. Exceptions that still need confirmation: irreversible deletions, publishing secrets, anything needing the owner's authentication, payment or real-device actions, and changes to the user's system settings.
## 2026-12-03 Linux での試験 / Tests on Linux

**日本語**: WSL(Ubuntu-24.04)に ffmpeg 6.1.1 を入れて `src-tauri/binaries` に置くとビルドできます。Windows 形式のパスを Linux で解析する処理を直し、`cargo test` は152件成功。**未了**: 依存の監査で脆弱性2件が残っています。依存を一括更新すると `ort` の部分がビルドできなくなるため、個別の更新が必要です。

**English**: On WSL (Ubuntu-24.04), installing ffmpeg 6.1.1 and placing it in `src-tauri/binaries` lets the app build. Fixed parsing of Windows-style paths on Linux; `cargo test` passes 152 tests. **Open**: the audit still reports 2 vulnerabilities; a blanket dependency update breaks the `ort` code, so targeted updates are needed.

## 2026-12-04 動画編集タブの追加(再開メモ)
追加: `src-tauri/src/engine/editor.rs`・`src/editor.js`・「編集」タブ。確認: `editor::` の試験4件(本物の ffmpeg を含む)成功、Windows のデバッグ版アプリで追加・分割・切り出し・速度・回転・テロップ・BGM・書き出し・中止を確認。全試験は162件中161件成功で、`probe_actually_executes_a_real_sidecar_binary_when_one_is_bundled` が1回失敗し、単独の再実行では成功。未了: リリース、Linux / macOS / Android の確認、インストーラー版での確認、紹介ページのデモへの反映確認。`scripts/sync-doc-versions.sh --check` は今回の変更前の README でも不一致になります(タグを打つ前に要確認)。

## 2026-12-04 追記: 再生せずに編集・音声の抜き出し
追加の命令: `editor_export_audio`・`editor_frames`・`editor_waveform`・`editor_preview`。確認: 全試験163件成功(実機用22件は対象外)、`editor::` は実機用を含め6件成功(全音声形式を ffprobe で確認)。Windows のデバッグ版で、10分の動画のカット・つなぎ目の確認・AVIの静止画表示・FLAC 192kHz/24bit、WAV 32bit、MP3 の抜き出しを確認。音は聞いていません。未了: リリース、Linux / macOS / Android、インストーラー版。

## 2026-12-04 追記: 再圧縮なしのカット
追加: `src-tauri/src/engine/lossless.rs`(命令 `editor_export_lossless`・`editor_keyframes`)。見つけて直した点: MKVで1つ前のキーフレームから切り出される、終了直後に余分なコマと欠けが出る、TSの先頭読み取り。確認: `lossless::` 3件(本物のffmpegを含む)成功、Windows デバッグ版アプリで MP4・MKV を確認。未了: カメラや配信の実素材(可変フレームレート、オープンGOP、HEVC)、AVI / WebM、Linux / macOS / Android、インストーラー版、リリース。

## 2026-12-05 追記: コマ単位のカットと予測
追加: `src-tauri/src/engine/smartcut.rs`(命令 `editor_export_smart`・`editor_predict`)。確認: 合成素材(MP4 / MKV、Bフレームあり・なし)6通りで287コマが指定どおり(全コマを画素で照合)。Windows デバッグ版アプリで予測と書き出し(1209コマ、復号エラーなし、WebViewで再生)。aruaru-llm は起動していない状態で、規則による提案だけを確認(LLM経路は未確認)。未了: 実際のカメラ素材、HEVC・可変フレームレート(対象外)、他OS、インストーラー版、リリース。気づき: `engine/ai_playback.rs` は旧REST `/v1/generate-qwen` を呼んだままです(未修正)。

## 2026-12-05 追記: マウスと数字で見ながら編集
追加: `src/editor-visual.js`、命令 `editor_save_still`。Windows デバッグ版で実際のマウス入力により確認: 開始・終了のドラッグ、区間の指定とカット、再生位置のドラッグ、ホイール・矢印キー、コマ一覧のクリック、テロップのドラッグ(書き出した動画でも同じ位置)、静止画保存、カット後の通し再生。未了: タッチ操作の実機、AVIなど静止画表示の形式でのマウス試験、通し再生は直接再生できる形式のみ、他OS、インストーラー版、リリース。

## 2026-12-05 追記: 色の自動補正・AVIの通し再生・各環境の確認
追加の命令: `editor_exact_frame`(停止中の映像を書き出しと同じ処理の短い動画に置き換え)、`editor_proxy`(直接再生できない形式の10秒区間)。再生中の色は、ffmpegの`eq`と同じ計算のSVG行列2段(間に恒等の`feComponentTransfer`を挟む。無いと値の頭打ちが起きない)。書き出しの1コマとの画面上の平均差(0〜255): 720p 弱い補正 4.2→1.3、強い補正 10.6→2.6、SD 弱い 7.7→3.4、SD 強い 21.5→17.7(SDの強い補正は再生中の差が大きく、停止すれば一致)。色の指定が無いHD素材は、静止画と代わりの映像で709を指定。35秒のAVIを区切りをまたいで通し再生し(区切りで約0.5秒の遅れ)、マウス操作(開始・終了・区間・カット・コマ送り・コマ一覧・テロップ・全体再生)を確認。タッチはWindowsアプリへの模擬入力で確認(実機の指ではない)。Android実機(Android 15)はローカルビルドが起動直後に落ちたためスクリプトを修正(`WRY_ANDROID_*`の指定)、起動と案内表示を確認し、試験後にアンインストール。Android版はffmpeg未同梱で編集不可。`build.rs`は`../src`の変更で作り直すようにした。macOSとWindowsインストーラーは`.github/workflows/editor-check.yml`で確認。利用者PCの既存インストールには触っていない。Linux(WSL Ubuntu-24.04、ffmpeg 6.1.1)では最初に3件失敗した。BGMを混ぜた音声の抜き出しが途中で終わる不具合(`amix=duration=first`)を直し、MKVをつなぐ一覧に部品の長さを書き、残りはMKVの開始が約0.02秒ずれることを踏まえて試験の指定時刻を直した。修正後は `editor::`・`lossless::`・`smartcut::` の12件が Windows と Linux の両方で成功。未了: リリース、SDを拡大して書き出すと色の規格の扱いで見え方が変わる可能性(未調査)、`engine/ai_playback.rs`の旧REST。

## 2026-12-04 依存の更新(version-control 通知)/ Dependency updates
**日本語**: lopdf 0.47→0.48(`Object::Real` が f64 になったため試験の1か所を修正)。実測(Windows): `cargo test` 159件成功(20件は対象外)。
**English**: lopdf 0.47→0.48 (`Object::Real` is now f64; one test line changed). Verified on Windows: `cargo test` passes 159 tests (20 ignored).

## 2026-12-05 Windows インストーラー / Windows installer

**日本語**: 今後の Windows の配布は `.exe`(NSIS)だけです(`.msi` は作りません)。旧 MSI 版は NSIS インストーラーが検出して置き換える想定ですが、実機の試験は未実施です。次のタグから有効です。

**English**: From the next tag Windows ships `.exe` (NSIS) only, no `.msi`. The NSIS installer is expected to detect and replace an old MSI install; this has not been tested on a machine.

## 2026-12-05 追記: CIでの確認結果
`editor-check`(実行 47489944589)が3つとも成功。`editor::`・`lossless::`・`smartcut::` を本物のffmpegで Windows・macOS・ubuntu-22.04 実行。Windows ランナーでは NSIS インストーラーを黙ってインストール→起動→AVIを追加して通し再生と書き出し→アンインストールまで成功。未確認: 署名付きの配布版と自動更新、利用者PCでの既存版からの上書き、macOS / Linux の画面操作、実機の指でのタッチ。
