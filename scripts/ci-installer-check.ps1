# CI専用: 作ったNSISインストーラーを黙ってインストールし、起動して編集タブを確かめ、アンインストールする。
# 利用者のPCでは実行しないこと(既存のインストールを上書き・削除する)。
$ErrorActionPreference = "Stop"
if (-not $env:CI) { throw "CI only: this installs and uninstalls open-media" }
$setup = Get-ChildItem "src-tauri\target\release\bundle\nsis\*-setup.exe" | Select-Object -First 1
if (-not $setup) { throw "setup.exe not found" }
Start-Process $setup.FullName -ArgumentList "/S" -Wait
$dir = Join-Path $env:LOCALAPPDATA "open-easy-web\open-media"
foreach ($f in "open-media.exe", "ffmpeg.exe", "ffprobe.exe", "uninstall.exe") {
    if (-not (Test-Path (Join-Path $dir $f))) { throw "missing after install: $f" }
}
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=9333"
$app = Start-Process (Join-Path $dir "open-media.exe") -PassThru
try {
    node scripts/ci-editor-smoke.mjs (Join-Path $dir "ffmpeg.exe")
    if ($LASTEXITCODE -ne 0) { throw "editor smoke test failed" }
} finally {
    Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 2
}
Start-Process (Join-Path $dir "uninstall.exe") -ArgumentList "/S" -Wait
for ($i = 0; $i -lt 60 -and (Test-Path (Join-Path $dir "open-media.exe")); $i++) { Start-Sleep -Seconds 1 }
if (Test-Path (Join-Path $dir "open-media.exe")) { throw "open-media.exe still present after uninstall" }
Write-Host "installer check: install, editor export, uninstall OK"
