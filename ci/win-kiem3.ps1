# Ba điều muse thấy trên Linux, kiểm lại trên Windows (chỉ để xem): chụp màn hình khi bảng web đang mở,
# bảng Zalo trắng, và số RAM Deskway hiện so với số Windows đo. Không in ảnh bảng Zalo (có mã QR đăng nhập).
param([string]$Dir = "dist/Deskway")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
}
"@
[W]::SetProcessDPIAware() | Out-Null
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$out = Join-Path $env:RUNNER_TEMP "kiem3"; New-Item -ItemType Directory -Force $out | Out-Null
Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "kiem3-profile"
$env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_WAIT = "2000"
$env:DESKWAY_SELFTEST_URLS = "https://vi.wikipedia.org/wiki/Vi%E1%BB%87t_Nam https://dantri.com.vn/"
$p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr.txt")
function Cmd($line) { Add-Content -Path (Join-Path $out "cmds.jsonl") -Value $line -Encoding utf8; Start-Sleep -Milliseconds 300 }
function Probe {
  $f = Join-Path $out "state.json"; Remove-Item $f -ErrorAction SilentlyContinue; Cmd "probe"
  for ($i = 0; $i -lt 40 -and -not (Test-Path $f); $i++) { Start-Sleep -Milliseconds 100 }
  Start-Sleep -Milliseconds 100; Get-Content $f -Raw -Encoding utf8 -ErrorAction SilentlyContinue | ConvertFrom-Json
}
function ShotLines { @(Get-Content (Join-Path $out "stderr.txt") -ErrorAction SilentlyContinue | Select-String "deskway-shot") }
function WhiteShare($x, $y, $w, $h) {
  $bmp = New-Object System.Drawing.Bitmap $w, $h
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($x, $y, 0, 0, $bmp.Size)
  $white = 0; $n = 0
  for ($yy = 0; $yy -lt $h; $yy += 8) { for ($xx = 0; $xx -lt $w; $xx += 8) { $c = $bmp.GetPixel($xx, $yy); $n++; if ($c.R -gt 245 -and $c.G -gt 245 -and $c.B -gt 245) { $white++ } } }
  $g.Dispose(); $bmp.Dispose(); [math]::Round($white / [math]::Max(1, $n), 2)
}
Start-Sleep 30; $p.Refresh(); [W]::SetForegroundWindow($p.MainWindowHandle) | Out-Null; Start-Sleep 1

# 1. RAM: số Deskway cộng từ các trang (thanh RAM) so với Windows đo cả tiến trình.
Start-Sleep 10
$st = Probe
$procs = Get-Process Deskway -ErrorAction SilentlyContinue
$priv = [math]::Round(($procs | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB)
$ws = [math]::Round(($procs | Measure-Object WorkingSet64 -Sum).Sum / 1MB)
Write-Host "KIỂM3 RAM: Deskway hiện $($st.mem_total) MB (cộng các trang); Windows: bộ nhớ riêng $priv MB, đang dùng (working set) $ws MB, $($procs.Count) tiến trình"

# 2. Chụp màn hình khi không có bảng.
$n0 = (ShotLines).Count
Cmd '{"cmd":"screenshot"}'; Start-Sleep 4
$l = ShotLines; Write-Host "KIỂM3 chụp màn hình, không bảng: $(if ($l.Count -gt $n0) { $l[-1].Line } else { 'không có dòng kết quả' })"

# 3. Mở bảng Zalo, đợi 20 giây, đo phần trắng của vùng bảng; rồi chụp màn hình khi bảng đang mở.
Cmd '{"cmd":"panel","index":0}'; Start-Sleep 20
$st = Probe
$r = New-Object System.Drawing.Rectangle 0, 0, 0, 0
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
foreach ($look in "frost") {
  # Bảng nằm sát mép phải vùng trang (thanh bên trái): đo dải 380 px bên phải cửa sổ.
  $share = WhiteShare ($b.Width - 400) 80 380 ($b.Height - 160)
  Write-Host "KIỂM3 bảng Zalo sau 20 giây: tỉ lệ điểm trắng ở vùng bảng $share (1 là trắng trơn); bảng đang mở: $($st.panel)"
}
$n0 = (ShotLines).Count
Cmd '{"cmd":"screenshot"}'; Start-Sleep 4
$l = ShotLines; Write-Host "KIỂM3 chụp màn hình, bảng đang mở: $(if ($l.Count -gt $n0) { $l[-1].Line } else { 'không có dòng kết quả' })"
Get-ChildItem ([Environment]::GetFolderPath("UserProfile") + "\Downloads") -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 3 | ForEach-Object { Write-Host "KIỂM3 tệp trong Tải xuống: $($_.Name) $([math]::Round($_.Length / 1KB)) KB" }
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force
exit 0
