> Latest translations / 翻訳の最新版: [0-LATEST-TRANSLATIONS.md](0-LATEST-TRANSLATIONS.md)

# open-media

<!-- status-2026-11-19 -->
## いまの状態(2026-11-19、やさしく)

- **v0.1.11 を公開しました。** Windows・Mac・Linux 用のインストーラーが入っています。
- **AI サラウンドが速くなりました。** 動く順番は「GPU → onnxruntime(CPU)→ tract」です。onnxruntime は、つまずいたときの中継ぎで、tract より約5.6倍速く、答えもほぼ同じです。Windows のインストーラーには onnxruntime を入れてあり、中身を開いて確かめました。
- **まだ直っていないこと**: ① Windows ARM64 版(ffmpeg を取ってくる手順が足りない)、② Android の APK(原因を調べ中)、③ GPU でこのモデルが動かない理由(わからないまま)。

**日本語** | [English](README.en.md)

<!-- plain-language-2026-11-19 -->
## やさしい説明(子どもにも)

**open-media は「音楽や映画を、きれいな音と絵で楽しむための道具箱」です。**

- **ディスクを作る・変える**: CD や DVD、Blu-ray(光る円盤)にデータを書いたり、音楽や動画を別の形式(たとえば MP3 や MP4)に変えたりできます。
- **プレーヤー**: 音楽 CD や動画ファイルを、できるだけ元の音のまま再生します。音の「ものさし」を細かくそろえる「排他モード」や、音をもっと細かくする「アップサンプル」も使えます。
- **AI で 5.1ch サラウンド**: ふつうのステレオ(左右2つ)の曲を、AI が「ドラム・ベース・声・そのほか」に分けて、まわりを囲む 5.1ch の音に組み直します。
- **インストールするだけ**: ダウンロードして入れれば使えます。パソコンの外にデータは送りません(この機能は自分のパソコンの中だけで動きます)。

**正直なお知らせ**: AI サラウンドは、まだ「実験中」の機能です。いまは CPU(パソコンの頭脳)で計算するので、1曲に時間がかかります。GPU(絵を描く専用の頭脳)を使う方法は、動かない場合があり、確認中です。

### 専門家向けの要点
- AI アップミックスは HT-Demucs(ONNX)。読み込み順は **GPU(DirectML)→ onnxruntime(CPU)→ 純 Rust の tract**。onnxruntime(CPU)は tract の約 5.6 倍速く、出力は相対 RMS 誤差 0.19% で一致(2026-11-19、実モデルで測定)。
- onnxruntime は実行時に探します(`ORT_DYLIB_PATH` → exe の隣の `onnxruntime/` → exe の隣 → プラグインフォルダ)。見つからなければ tract で動きます。Windows x64 のインストーラーには同梱します。

**open-media = [make-disk](https://github.com/aon-co-jp/make-disk) + [open-bar](https://github.com/aon-co-jp/open-bar)**

CD / DVD / Blu-ray の書き込み・音声/動画の変換・ISO作成(make-disk)と、高音質・高画質プレーヤー(open-bar)を **1つのアプリ** にまとめたものです。Windows / macOS / Linux / Android(スマホ・タブレット)向けに、同じコードベースから作ります(Rust + Tauri)。

> make-disk は最終版のまま残し、以降の開発はこのリポジトリ(open-media)で続けます。

## ダウンロード

最新版: <https://github.com/aon-co-jp/open-media/releases/latest>

- 紹介・ダウンロード(常に最新を表示): <https://easy-web.tokyo/open-media/>
- **Webデモ**(ブラウザで画面を触れる。疑似動作で、音は出ず、ファイルにも触れません): <https://easy-web.tokyo/open-media/demo/>

| 環境 | ファイル |
|---|---|
| Windows | `open-media_0.1.11_x64-setup.exe` / `.msi` |
| macOS (Apple Silicon / Intel) | `open-media_0.1.11_aarch64.dmg` / `open-media_0.1.11_x64.dmg` |
| Linux | `.deb` / `.rpm` / `.AppImage` |
| Android(スマホ・タブレット共通) | `open-media_0.1.11_android-universal.apk`(未署名、サイドロード) |

## できること

### make-disk 由来(変換・書き込み)
- CD / DVD / Blu-ray への書き込み、ISO出力、音楽CDの取り込み
- 音声・動画のフォーマット変換、ビットレート自動調整、区間カット
- AIノイズ除去・AI高域生成・AI超解像・フレーム補間・サラウンド変換、PDF見開き変換

### open-bar 由来(再生)— 「0. ディスクプレーヤー」
- **ハイブリッド再生**: 音声(CD・音声ファイル・DSD)は open-bar エンジン、映像(DVD / Blu-ray / 動画)はこの画面の映像プレーヤーで再生します。
- **再生モード**: E 排他モード・高品質アップサンプル(既定。CDは352.8kHz、192kHzは384kHzまで。非対応機器は自動で共有モードへ)/ B 共有モード・高品質アップサンプル / A 排他モード・ビットパーフェクト / D DoP(DSDのままDACへ。対応DACのみ)。
- **出力は32bit(既定)**。受け付けない機器は24bitへ自動で落とします(内部はf32のため実分解能は24bitまで)。
- **映像のアップコンバート**: DVD / MP4 / MKV などを再生しながらFull HD / 4Kへ引き上げ(lanczos補間。AI超解像ではありません)。音声は別に取り出してアップサンプリング再生。
- **高音補正**(MP3向け)、一時停止・シーク・音量、モードの切り替え。
- **ディスクの選択はラジオボタン**。複数の曲やタイトルを同時に再生することはできません。
- **映像+別音声の組み合わせ**(例: MP4動画 + DSD音声)。音声を時間の基準に映像を追従させ、`.obar.json` で保存できます。
- **MQA**: 判別のみ。復号は行いません(MQA対応DACへはモードAで素通し)。

### 動画編集 — 「編集 / Edit」タブ(未リリース、次の版から)
- 動画を並べて、切り出し・分割・並べ替え・複製、速度(0.25〜4倍)、音量、回転・左右反転、明るさ・コントラスト・彩度を調整し、1本の MP4 / MKV / MOV(H.264 / AAC)に書き出します。
- クロスフェード、フェードイン/アウト、日本語テロップ、BGM。進捗表示と中止ができます。元のファイルは変更しません。
- **全部を再生せずに編集**: サムネイルの帯・音の波形・位置のつまみ・コマ送り・時刻の入力で切る位置を決め、区間のカットと「元に戻す」ができます。確認は開始の3秒・終了前の3秒・次とのつなぎ目だけを再生できます。AVIなど画面で直接再生できない形式は、停止中は静止画で表示し、再生するときは10秒ずつの軽い代わりの映像を作って通して流します(全体は変換しません。区切りで一瞬止まることがあります)。
- **映像や静止画を見ながら、マウスと数字で編集**: タイムラインの青いつまみで開始・終了、横に引いてカット区間、ホイールや矢印キーでコマ送り。再生位置の前後のコマを静止画で並べ、保存もできます。回転・反転・色はその場で映像に表示し、停止すると約1秒で書き出しと同じ処理の1コマに自動で置き換えます(再生中の色は計算による近似)、テロップは映像の上でドラッグ、位置・大きさ・時刻は数字でも指定できます。「編集結果を通して見る」でカット後を続けて再生します。
- **コマ単位でぴったり合わせるカット**(既定): 指定どおりの最初と最後のコマで切ります。キーフレームに合わない端だけを H.264 で作り直し(その部分は完全な無劣化ではありません)、残りは無変換コピー。音声はコピーで精度は約0.02秒。H.264・一定フレームレートが対象。書き出し前に、切る位置・作り直すコマ数・予想時間(open-cpuでCPUを確認し、試しに作って計測)・方式の提案(aruaru-llm、無ければ規則)を表示できます。位置は計算で決め、LLMの答えでは変わりません。
- **再圧縮なしのカット**(LosslessCut と同じ考え方、コードは独自): 画質・音質を変えずに高速で切り出し、分けて保存するか1本につなげます。開始は直前のキーフレームになり、終了は指定より数コマ手前になることがあります(実際の位置を表示)。MP4 / MOV / MKV / TS で、取り出した映像・音声のパケットが元と一致することを合成素材で確認しました。TS・MPEG はつなげません。速度などの効果は併用できません。
- **音声だけの抜き出し**: MP3 / WAV / FLAC / ALAC / AAC / Opus。ハイレゾは WAV(384kHz・32bitまで)、FLAC(384kHz・24bitまで)、ALAC(192kHz・24bitまで)。MP3は48kHzまで。ステレオで出力します。元より高いレートにしても情報は増えません。
- 制限: 映像の重ね合わせ(ピクチャーインピクチャー)や静止画の追加はありません。上のプレビューは元の映像です。クリップは60本、テロップは30件まで。
- 確認した範囲(2026-12-05): Windows のデバッグ版アプリで、実際のマウス入力とタッチの模擬入力を含めて確認。Linux(WSL)は本物の ffmpeg を使う試験が成功(画面の操作は未確認)。Android 実機は起動と「使えません」の案内だけを確認(Android版は ffmpeg を同梱していないため、編集は使えません)。タッチの実機での編集、インストーラー版の利用者PCでの確認は未実施です。

## 現状と既知の制限(正直な開示)

- **音楽CDの再生は実機で確認済み**(Windows。トラックの読み取り→排他モード+アップサンプル 44.1→352.8 kHz+32bit、音切れ0)。**DVD / Blu-rayの実ディスクでの再生は未確認**です(変換処理は合成データで確認)。
- コピーガード付きの市販ディスクは読めません(保護の回避は行いません)。
- DVD / Blu-ray の映像はブラウザで直接再生できないため、MP4へ変換してから再生します。長い本編は待ち時間があります。
- 排他モード・DoP は Windows のみです。macOS / Linux / Android では共有モードまたは映像プレーヤー経由の再生になります。音楽CDの取り込み・再生も Windows のみです。
- 検証状況: Windows は実機でインストール・起動・アンインストール、CD再生、システム音声の橋渡し(DAC: Loxjie D40 Pro 相当で384 kHz/32bit)を確認。Linux(Ubuntu、WSL)はインストールと起動まで。Android は実機(Android 14)でMP4/FLACの再生まで。macOS は未確認(GitHub Actions でビルドされますが、実機では動かしていません)。
- 自動アップデート: アプリ起動時に更新を確認し、確認のうえで更新します(デスクトップ版。署名つき)。この仕組みを入れた版より前の版は署名鍵が違うため、手動で入れ替えてください。更新の実機での通し確認: インストーラー版から公開済みの次の版への更新を実機で確認しました。ただし、この機能を入れる前に公開した旧版は、更新の権限が無いため手動で入れ替えてください。
- ライセンス: MIT(各依存クレートのライセンスは個別に従います)。

## ビルド

```
npm install
npm run tauri dev      # 開発起動
npm run tauri build    # インストーラー作成
```

ffmpeg / ffprobe / xorriso は同梱(CI)またはPATH上のものを使います。詳細は [CLAUDE.md](CLAUDE.md) / [PORTING.md](PORTING.md)(make-disk 時代の開発記録を含みます)。

## 文書と引っ越し

- [`CLAUDE.md`](CLAUDE.md) … 開発ルール・構成・試験の作法・見つけた落とし穴(英語: [`CLAUDE.en.md`](CLAUDE.en.md))
- [`PORTING.md`](PORTING.md) … **別のPCへの引っ越し手順**(道具・鍵の運び方・確認)と、OS別の対応状況(英語: [`PORTING.en.md`](PORTING.en.md))
- `scripts/doctor.ps1` … 新しいPCで、必要な道具がそろっているかの診断
- make-disk 時代の詳しい開発記録: [`docs/make-disk-legacy/`](docs/make-disk-legacy/)

---

作者 / Author: 石 塚 正 浩（MASAHIRO ISHIZUKA） (https://github.com/aon-co-jp)

## API 方針: REST 全廃・gRPC / Connect へ (2026-11-04)

### 日本語
- **REST は全廃する。新しい API は REST で作らない。** ブラウザや `curl` から呼ぶ API は **Connect の単純呼び出し**(`POST /<パッケージ>.<Service>/<Method>`、`content-type: application/json`、本文は JSON)、サービス間は **gRPC / gRPC-web**(RPoem の管理API `open_runo.admin.v1.Admin` と同じ流儀)。ストリーミングは、必要になってから。
- **既存の REST は、触るときに順に移す。** 移したら旧 REST の経路は消す。移行が終わるまで残るが、**新規には追加しない**。
- **JSON は RJSON に統一**する(読み込みは `from_str_secure` / `parse_secure` でサイズ・深さ・重複キーの上限つき、書き出しは `rjson::fast`)。ブラウザの WASM に `prost` は入れない(サイズが増えるため)。
- **例外(自分たちの API ではなく、相手の規格が決めているもの)**: ACME、OAuth/OIDC のコールバック、第三者(GitHub など)からの Webhook、ヘルスチェック、静的ファイル配信、OTLP など。これらは規格どおりの HTTP を受ける。
- 参考実装: `RPoem`(`open_runo.admin.v1.Admin`)、`open-easy-web`(`server/src/connect.rs`、`proto/open_easy_web/admin/v1/admin.proto`)。
- ※ このリポジトリのコードが既に方針どおりかどうかは、各リポジトリの現状による。この節は方針の記録であり、コードの変更を意味しない。

### English
- **REST is being abolished. New APIs are not built as REST.** APIs called from browsers or `curl` use **Connect unary calls** (`POST /<package>.<Service>/<Method>`, `content-type: application/json`, JSON body); service-to-service calls use **gRPC / gRPC-web** (the same style as RPoem's admin API `open_runo.admin.v1.Admin`). Streaming only when it is actually needed.
- **Existing REST endpoints are migrated one by one, when they are touched.** The old REST route is removed once migrated. Until migration is finished they remain, but **no new ones are added**.
- **JSON is unified on RJSON**: reading with `from_str_secure` / `parse_secure` (size, depth and duplicate-key limits), writing with `rjson::fast`. `prost` is not put into browser WASM (it would grow the binary).
- **Exceptions (shapes dictated by someone else's standard, not our own API)**: ACME, OAuth/OIDC callbacks, webhooks from third parties (e.g. GitHub), health checks, static file serving, OTLP, and so on. These accept plain HTTP as the standard requires.
- Reference implementations: `RPoem` (`open_runo.admin.v1.Admin`) and `open-easy-web` (`server/src/connect.rs`, `proto/open_easy_web/admin/v1/admin.proto`).
- Note: whether the code in a given repository already follows this policy depends on that repository. This section records the policy; it does not mean the code has been changed.

### Deutsch (KI-Übersetzung, redaktionell überarbeitet; noch nicht von Muttersprachlern geprüft)
- **REST wird vollständig abgeschafft; neue APIs entstehen nicht mehr als REST.** APIs, die aus dem Browser oder per `curl` aufgerufen werden, verwenden **unäre Connect-Aufrufe** (`POST /<Paket>.<Service>/<Methode>`, `content-type: application/json`, JSON-Body). Zwischen Diensten kommen **gRPC bzw. gRPC-web** zum Einsatz, im selben Stil wie die Admin-API von RPoem (`open_runo.admin.v1.Admin`). Streaming wird erst ergänzt, wenn es tatsächlich gebraucht wird.
- **Bestehende REST-Endpunkte werden schrittweise umgestellt, und zwar immer dann, wenn man ohnehin an ihnen arbeitet.** Sobald ein Endpunkt umgestellt ist, wird die alte REST-Route entfernt. Bis zum Abschluss der Migration bleiben die übrigen bestehen, es werden aber **keine neuen mehr hinzugefügt**.
- **JSON wird einheitlich über RJSON verarbeitet**: Gelesen wird mit `from_str_secure` bzw. `parse_secure` (mit Obergrenzen für Größe, Verschachtelungstiefe und doppelte Schlüssel), geschrieben mit `rjson::fast`. `prost` wird nicht in das Browser-WASM aufgenommen, da es die Datei vergrößern würde.
- **Ausnahmen (Schnittstellen, deren Form ein fremder Standard vorgibt und die nicht zu unserer eigenen API gehören)**: ACME, OAuth/OIDC-Callbacks, Webhooks von Drittanbietern (z. B. GitHub), Health-Checks, die Auslieferung statischer Dateien, OTLP und Ähnliches. Diese nehmen, wie vom jeweiligen Standard verlangt, gewöhnliches HTTP entgegen.
- Referenzimplementierungen: `RPoem` (`open_runo.admin.v1.Admin`) und `open-easy-web` (`server/src/connect.rs`, `proto/open_easy_web/admin/v1/admin.proto`).
- Hinweis: Ob der Code eines einzelnen Repositorys diese Richtlinie bereits erfüllt, hängt vom jeweiligen Repository ab. Dieser Abschnitt dokumentiert lediglich die Richtlinie; er besagt nicht, dass der Code schon angepasst wurde.

### Русский (перевод выполнен с помощью ИИ и отредактирован; носителями языка пока не проверен)
- **От REST мы полностью отказываемся; новые API больше не создаются в стиле REST.** API, к которым обращаются из браузера или через `curl`, используют **унарные вызовы Connect** (`POST /<пакет>.<Service>/<Method>`, `content-type: application/json`, тело запроса — JSON). Для взаимодействия между сервисами применяются **gRPC и gRPC-web** — в том же стиле, что и административный API RPoem (`open_runo.admin.v1.Admin`). Потоковая передача данных добавляется лишь тогда, когда в ней действительно возникает необходимость.
- **Существующие REST-эндпоинты переводятся поэтапно — по мере того, как с ними приходится работать.** После перевода старый REST-маршрут удаляется. Пока миграция не завершена, оставшиеся эндпоинты сохраняются, но **новые не добавляются**.
- **Работа с JSON унифицирована на основе RJSON**: чтение — через `from_str_secure` или `parse_secure` (с ограничениями на размер, глубину вложенности и повторяющиеся ключи), запись — через `rjson::fast`. `prost` в браузерный WASM не включается, поскольку это увеличило бы размер файла.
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

- **ブラウザの画面や `curl` から呼ぶ API は Connect**(POST、JSON を RJSON で読み書き)。ブラウザの WASM は素の gRPC を話せず、Connect なら `fetch` のままで、`prost` を足さずに済む(画面のサイズも増えない)。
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

- **APIs called from browser screens or `curl` use Connect** (POST, JSON read and written with RJSON). Browser WASM cannot speak plain gRPC; with Connect it stays a `fetch`, and `prost` is not needed (the binary does not grow).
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

- **APIs, die von Browseroberflächen oder per `curl` aufgerufen werden, verwenden Connect** (POST; JSON wird mit RJSON gelesen und geschrieben). WASM im Browser kann kein reines gRPC sprechen. Mit Connect bleibt es bei einem gewöhnlichen `fetch`, und `prost` ist nicht nötig – die WASM-Datei wird dadurch nicht größer.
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

- **API, которые вызываются из браузерных интерфейсов или через `curl`, строятся на Connect** (POST; JSON читается и записывается через RJSON). Браузерный WASM не умеет работать с «чистым» gRPC. С Connect достаточно обычного `fetch`, а `prost` не требуется — размер WASM-файла не увеличивается.
- **Для обмена между сервисами (сервер — сервер, ресурсоёмкие задачи, потоковая передача) применяется gRPC.** В большинстве случаев достаточно Connect; на gRPC переходят только там, где потоковая передача действительно необходима.
- **GraphQL используется только для чтения**, когда нужно получить сразу несколько связанных данных. Для записи (операций) он не применяется.
- **WASM по-прежнему остаётся технологией для интерфейса.** Изменилось лишь то, что вызываемый им API теперь построен на Connect.
- Интерфейсы, форма которых задана внешним стандартом (ACME, обратные вызовы OAuth, вебхуки сторонних сервисов, проверки работоспособности, статические файлы, OTLP), остаются обычным HTTP.
- **Если есть сомнения — выбирайте Connect.**

再開(別アカウント等)する人へ: [`PORTING.md`](PORTING.md)末尾「再開用メッセージ」と[`CLAUDE.md`](CLAUDE.md)末尾を参照。

## Versionless API の方針 / Versionless API policy (2026-11-25)
**日本語**: このリポジトリのAPIは **Versionless**(URL・パッケージ名に `v1` 等を付けず、互換性を壊さず足すだけで進化させる)。欄は足すだけ・足す欄は省略可能・知らない欄は無視・名前変更は新名を足して旧を非推奨に(期限は既定で6か月以上、使用0を確認してから削除)・enumは未知の値を許容・安全上の緊急修正は例外。既存の `.v1` は呼び出し側を壊さないよう当面残し、版なしの別名を追加して段階的に畳む。詳細・出典は [`runo/API-POLICY.md`](https://github.com/aon-co-jp/runo/blob/main/API-POLICY.md) 末尾。適用はこれから順に行う。
**English**: This repository's APIs are **Versionless**: no `v1` in URLs or package names; evolve by adding only, without breaking compatibility. Only add fields, new fields are optional, ignore unknown fields, rename by adding the new name and deprecating the old (default deadline 6 months or more, remove only after confirming zero use), tolerate unknown enum values, emergency security fixes are the exception. Existing `.v1` names stay for now so callers do not break; a versionless alias is added and `.v1` is retired in stages. Details and sources: the end of [`runo/API-POLICY.md`](https://github.com/aon-co-jp/runo/blob/main/API-POLICY.md). Rollout is step by step.

## 完成まで作り切る方針 / Finish everything policy (2026-11-27)
**日本語**: 全リポジトリで、**未確認は自動で確認し、未実施は実施し、未了は完成させる**(確認を求めず進める)。使用頻度が低いと判断される機能や、**1から作り直す大規模開発になる内容でも、やめずに最後まで開発・TEST・DEBUGする**(別の方式で済ませない、後回しにしない)。進め方: 調査(英語・日本語の検索とGitHub) → 設計 → 実装 → 実機/実データで確認 → 失敗は原因を直して再試験 → README・CLAUDE・PORTING・POLICY を日英で更新 → push。「できた」と書くのは実測した範囲だけ、確認できなかった所は「未確認」と正直に書く。例外(確認を取る): 元に戻せない削除、秘密の公開、所有者の認証・決済・実機操作が要るもの、利用者のシステム設定の変更。
**English**: In every repository, **verify what is unverified, do what is not yet done, and finish what is unfinished** automatically, without asking. Even features that look rarely used, or work that means **a large rewrite from scratch, are developed, tested and debugged to the end** (no substituting another approach, no postponing). Method: research (English and Japanese search plus GitHub) -> design -> implement -> verify on real devices or data -> fix causes and retest on failure -> update README, CLAUDE, PORTING and POLICY in Japanese and English -> push. Write "done" only for what was measured, and say "unverified" honestly for the rest. Exceptions that still need confirmation: irreversible deletions, publishing secrets, anything needing the owner's authentication, payment or real-device actions, and changes to the user's system settings.
## 2026-12-03 Linux での試験 / Tests on Linux

**日本語**: WSL(Ubuntu-24.04)に ffmpeg 6.1 系を入れて `src-tauri/binaries` に置くとビルドできます。Windows 形式のパスを Linux で解析する処理を直し、`cargo test` は152件成功。**未了**: 依存の監査で脆弱性2件が残っています。依存を一括更新すると `ort` の部分がビルドできなくなるため、個別の更新が必要です。

**English**: On WSL (Ubuntu-24.04), installing ffmpeg 6.1 and placing it in `src-tauri/binaries` lets the app build. Fixed parsing of Windows-style paths on Linux; `cargo test` passes 152 tests. **Open**: the audit still reports 2 vulnerabilities; a blanket dependency update breaks the `ort` code, so targeted updates are needed.

## 2026-12-04 依存の更新(version-control 通知)/ Dependency updates
**日本語**: lopdf 0.47→0.48(`Object::Real` が f64 になったため試験の1か所を修正)。実測(Windows): `cargo test` 159件成功(20件は対象外)。
**English**: lopdf 0.47→0.48 (`Object::Real` is now f64; one test line changed). Verified on Windows: `cargo test` passes 159 tests (20 ignored).

## 2026-12-05 Windows インストーラー / Windows installer

**日本語**: 今後の Windows の配布は `.exe`(NSIS)だけです(`.msi` は作りません)。旧 MSI 版は NSIS インストーラーが検出して置き換える想定ですが、実機の試験は未実施です。次のタグから有効です。

**English**: From the next tag Windows ships `.exe` (NSIS) only, no `.msi`. The NSIS installer is expected to detect and replace an old MSI install; this has not been tested on a machine.

## 2026-12-09 依存更新 / Dependency update
**日本語**: url 2.5.9・serde_json 1.0.157・cookie 0.18.3(該当するもの)へ lock を更新(RUSTSEC-2026-0592/0649/0650/0659/0594)。cargo check 成功。本番の入れ替えは未実施。
**English**: Updated lockfiles to url 2.5.9, serde_json 1.0.157 and cookie 0.18.3 where present. cargo check passes. No production swap yet.
