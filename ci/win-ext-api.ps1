# Chỉ đo, không chặn: tiện ích Chrome (kiểu tiện ích AI điều khiển trình duyệt) thấy và điều khiển tab Deskway tới đâu.
param([string]$Dir = "dist/Deskway")
$ErrorActionPreference = "Continue"
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$out = Join-Path $env:RUNNER_TEMP "ext-api"; New-Item -ItemType Directory -Force $out | Out-Null
$srv = Join-Path $out "srv.py"
@'
import http.server, sys
out = sys.argv[1]
class H(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        n = int(self.headers.get("content-length", 0)); b = self.rfile.read(n)
        open(out, "wb").write(b); self.send_response(200); self.end_headers()
    def do_GET(self):
        self.send_response(200); self.send_header("content-type", "text/html; charset=utf-8"); self.end_headers()
        self.wfile.write(b"<title>trang thu " + self.path.encode() + b"</title><p>ok</p>")
    def log_message(self, *a): pass
http.server.HTTPServer(("127.0.0.1", 8781), H).serve_forever()
'@ | Set-Content $srv -Encoding utf8
$report = Join-Path $out "report.json"
$server = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList @($srv, $report)
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "ext-api-profile"
$env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_WAIT = "300"
$env:DESKWAY_SELFTEST_URLS = "http://127.0.0.1:8781/page.html?mo-san"
$ext = (Resolve-Path ci/api-probe-extension).Path
$env:DESKWAY_CHROMIUM_FLAGS = "--load-extension=$ext --disable-features=DisableLoadExtensionCommandLineSwitch"
$p = Start-Process -PassThru -FilePath $exe
for ($i = 0; $i -lt 70 -and -not (Test-Path $report); $i++) { Start-Sleep 1 }
Start-Sleep 2
if (Test-Path $report) { "EXT-API kết quả:"; (Get-Content $report -Raw | ConvertFrom-Json).PSObject.Properties | ForEach-Object { "EXT-API $($_.Name): $($_.Value | ConvertTo-Json -Compress -Depth 4)" } } else { "EXT-API không có kết quả (tiện ích không chạy hay không gửi được)" }
"EXT-API Deskway còn chạy: $(-not $p.HasExited)"
Stop-Process -Id $p.Id -ErrorAction SilentlyContinue; Start-Sleep 2
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force
Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
$env:DESKWAY_CHROMIUM_FLAGS = ""
exit 0
