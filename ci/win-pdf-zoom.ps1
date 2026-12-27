# Chỉ ở nhánh thử, không chặn: trình xem PDF của nhân trong tab Deskway (liên kết, file trên máy) và chip mức phóng to.
param([string]$Dir = "dist/Deskway")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class P {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, int d, UIntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte sc, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  public struct RECT { public int L, T, R, B; }
}
"@
[P]::SetProcessDPIAware() | Out-Null
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$out = Join-Path $env:RUNNER_TEMP "pdf-zoom"; New-Item -ItemType Directory -Force $out | Out-Null
$www = Join-Path $out "www"; New-Item -ItemType Directory -Force $www | Out-Null
python ci/make-pdf.py (Join-Path $www "a.pdf") 4
python ci/make-pdf.py (Join-Path $out "tren-may.pdf") 3
"<!doctype html><meta charset=utf-8><title>Trang chu</title><h1>Trang thu phong to</h1><p>Mot doan chu de nhin co chu.</p>" | Set-Content (Join-Path $www "page.html") -Encoding utf8
$server = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList @("-m", "http.server", "8783", "--bind", "127.0.0.1", "--directory", $www)
$fileUrl = "file:///" + ((Join-Path $out "tren-may.pdf") -replace '\\', '/')
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "pdf-profile"
$env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_WAIT = "900"
$env:DESKWAY_SELFTEST_URLS = "http://127.0.0.1:8783/page.html http://127.0.0.1:8783/a.pdf $fileUrl"
Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue
$p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr.txt")
Start-Sleep 20
$p.Refresh(); $h = $p.MainWindowHandle
[P]::ShowWindow($h, 3) | Out-Null; [P]::SetForegroundWindow($h) | Out-Null; Start-Sleep 3
function Cmd($line) { Add-Content -Path (Join-Path $out "cmds.jsonl") -Value $line -Encoding utf8; Start-Sleep -Milliseconds 900 }
function Probe { Remove-Item (Join-Path $out "state.json") -ErrorAction SilentlyContinue; Cmd "probe"; Start-Sleep 1; Get-Content (Join-Path $out "state.json") -Raw -Encoding utf8 | ConvertFrom-Json }
function Shot($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $codec = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
  $ep = New-Object System.Drawing.Imaging.EncoderParameters 1
  $ep.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality), 85L
  $f = Join-Path $out $name; $bmp.Save($f, $codec, $ep); $g.Dispose(); $bmp.Dispose()
  "BEGIN-IMAGE $name"; [Convert]::ToBase64String([IO.File]::ReadAllBytes($f)); "END-IMAGE"
}
function Key($vk, [switch]$ctrl) { if ($ctrl) { [P]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero) }; [P]::keybd_event($vk, 0, 0, [UIntPtr]::Zero); [P]::keybd_event($vk, 0, 2, [UIntPtr]::Zero); if ($ctrl) { [P]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero) }; Start-Sleep -Milliseconds 400 }
$st = Probe
$tabs = @(); foreach ($it in $st.space.items) { if ($it.kind -eq "tab") { $tabs += $it.tab } else { foreach ($t in $it.tabs) { $tabs += $t } } }
foreach ($t in $tabs) { "PDF tab $($t.id): url=$($t.url) | tiêu đề=$($t.title) | đang tải=$($t.loading)" }
"PDF tải xuống: $(@($st.downloads).Count) $(@($st.downloads | ForEach-Object { $_.name }) -join ', ')"
$pdfTab = ($tabs | Where-Object { $_.url -like "*a.pdf" } | Select-Object -First 1).id
$fileTab = ($tabs | Where-Object { $_.url -like "*tren-may.pdf" } | Select-Object -First 1).id
$pageTab = ($tabs | Where-Object { $_.url -like "*page.html" } | Select-Object -First 1).id
if ($pdfTab) { Cmd ('{"cmd":"activate","tab":' + $pdfTab + '}'); Start-Sleep 4; Shot "pdf-1-lien-ket.jpg" }
if ($fileTab) { Cmd ('{"cmd":"activate","tab":' + $fileTab + '}'); Start-Sleep 4; Shot "pdf-2-file-tren-may.jpg" }
Get-CimInstance Win32_Process -Filter "Name='Deskway.exe'" | ForEach-Object { if ($_.CommandLine -match '--type=([a-z\-]+)') { $Matches[1] } else { "browser" } } | Group-Object | ForEach-Object { "PDF tiến trình $($_.Name): $($_.Count)" }
# Phóng to bằng phím trên trang thường, rồi Ctrl+lăn chuột.
if ($pageTab) {
  Cmd ('{"cmd":"activate","tab":' + $pageTab + '}'); Start-Sleep 2
  [P]::SetForegroundWindow($h) | Out-Null
  [P]::SetCursorPos(700, 400); [P]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [P]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 1
  Key 0xBB -ctrl; Key 0xBB -ctrl; Start-Sleep 1
  "ZOOM sau 2 lần Ctrl+=: $((Probe).zoom)"
  Shot "zoom-1-vua-phong-to.jpg"
  Start-Sleep 4; Shot "zoom-2-chip.jpg"
  [P]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero); [P]::mouse_event(0x0800, 0, 0, 120, [UIntPtr]::Zero); Start-Sleep -Milliseconds 300; [P]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero)
  Start-Sleep 2; "ZOOM sau Ctrl+lăn lên: $((Probe).zoom)"
  Shot "zoom-3-ctrl-lan-chuot.jpg"
  Key 0x30 -ctrl; Start-Sleep 2; "ZOOM sau Ctrl+0: $((Probe).zoom)"
}
if ($pdfTab) {
  Cmd ('{"cmd":"activate","tab":' + $pdfTab + '}'); Start-Sleep 2
  "ZOOM ở tab PDF: $((Probe).zoom)"
  [P]::SetCursorPos(700, 400); [P]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [P]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 1
  Key 0xBB -ctrl; Start-Sleep 2; "ZOOM ở tab PDF sau Ctrl+=: $((Probe).zoom)"
  Shot "pdf-3-phong-to.jpg"
}
# Kéo tab từ thanh bên vào trang để chia màn hình (chuột thật).
function SelRect($sel) {
  $js = 'ui:(()=>{const e=document.querySelector(' + (ConvertTo-Json $sel -Compress) + ');const r=e&&e.getClientRects().length?e.getBoundingClientRect():null;send({cmd:"test_note",key:"rect",value:r?JSON.stringify([r.x,r.y,r.width,r.height]):"none"})})()'
  Cmd 'ui:send({cmd:"test_note",key:"rect",value:""})'
  Cmd $js; Start-Sleep 0.4
  $v = (Probe).test_notes.rect
  if (-not $v -or $v -eq "none") { return $null }
  return ($v | ConvertFrom-Json)
}
function DragTo($sel, $tx, $ty, [switch]$esc, $shot = "keo-tab-xem-truoc.jpg") {
  $a = SelRect $sel; if (-not $a) { "  (không thấy $sel)"; return }
  $r = New-Object P+RECT; [P]::GetWindowRect($h, [ref]$r) | Out-Null
  $sx = [int]($r.L + $a[0] + $a[2] / 2); $sy = [int]($r.T + $a[1] + $a[3] / 2)
  [P]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.3
  [P]::SetCursorPos($sx, $sy); Start-Sleep -Milliseconds 200
  [P]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 150
  for ($i = 1; $i -le 30; $i++) { [P]::SetCursorPos([int]($sx + ($tx - $sx) * $i / 30), [int]($sy + ($ty - $sy) * $i / 30)); Start-Sleep -Milliseconds 40 }
  Start-Sleep -Milliseconds 500
  if ($esc) { Shot $shot; Key 0x1B; Start-Sleep -Milliseconds 300 } else { Shot $shot }
  [P]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 2
}
$r = New-Object P+RECT; [P]::GetWindowRect($h, [ref]$r) | Out-Null
if ($pageTab -and $pdfTab) {
  Cmd ('{"cmd":"activate","tab":' + $pageTab + '}'); Start-Sleep 2
  DragTo ('[data-tab="' + $pdfTab + '"]') ($r.R - 80) ([int](($r.T + $r.B) / 2))
  $st = Probe; "KÉO-CHIA thả vào cạnh phải: chia = $($st.split -join ',') kiểu $($st.splitMode); mong đợi $pageTab,$pdfTab cột"
  Shot "keo-tab-chia-doi.jpg"
  if ($fileTab) {
    DragTo ('[data-tab="' + $fileTab + '"]') ($r.R - 300) ($r.B - 40) -esc -shot "keo-tab-xem-truoc-hang-duoi.jpg"
    $st = Probe; "KÉO-CHIA bấm Esc giữa chừng: chia = $($st.split -join ',') (không đổi là đúng)"
  }
  DragTo ('[data-tab="' + $pdfTab + '"]') 120 ($r.B - 120) -shot "keo-tab-ve-danh-sach.jpg"
  $st = Probe; "KÉO-CHIA kéo trang chia về danh sách tab: chia = $($st.split -join ',') (rỗng là đúng)"
  $u = Probe; "KÉO-CHIA trang thường còn mở đúng địa chỉ: $(($u.space.items | ForEach-Object { if ($_.kind -eq 'tab') { $_.tab.url } }) -join ' ; ')"
}
"PDF Deskway còn chạy: $(-not $p.HasExited)"
Get-Content (Join-Path $out "stderr.txt") -ErrorAction SilentlyContinue | Select-String -Pattern "pdf|PDF|plugin" | Select-Object -First 8 | ForEach-Object { "PDF log: $($_.Line)" }
Stop-Process -Id $p.Id -ErrorAction SilentlyContinue; Start-Sleep 2
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force
Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
exit 0
