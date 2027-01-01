# Hàm dùng chung của các bài thử theme (win-theme.ps1, win-glass.ps1): mở máy chủ trang thử, điều khiển chuột, chụp ảnh, hỏi trạng thái.
# Chạy bằng dấu chấm (. win-theme-lib.ps1); cần $Dir.
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Q {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, int d, UIntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte sc, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool r);
  public struct RECT { public int L, T, R, B; }
}
"@
[Q]::SetProcessDPIAware() | Out-Null
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { "Không đổi được độ phân giải: $_" }
Start-Sleep 2
"Màn hình: $([System.Windows.Forms.Screen]::PrimaryScreen.Bounds)"
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$www = (Resolve-Path ci/test-pages).Path
. (Join-Path $PSScriptRoot "win-dumps.ps1"); Enable-DwDumps
$server = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList @("-m", "http.server", "8791", "--bind", "127.0.0.1", "--directory", $www)
$base = "http://127.0.0.1:8791"
$script:ok = 0; $script:bad = 0
function Check($name, $cond, $info) { if ($cond) { $script:ok++; "THEME OK   $name $info" } else { $script:bad++; "THEME SAI  $name $info" } }
function Cmd($line) { Add-Content -Path (Join-Path $out "cmds.jsonl") -Value $line -Encoding utf8; Start-Sleep -Milliseconds 550 }
function Probe { Remove-Item (Join-Path $out "state.json") -ErrorAction SilentlyContinue; Cmd "probe"; Start-Sleep 1; Get-Content (Join-Path $out "state.json") -Raw -Encoding utf8 | ConvertFrom-Json }
function Shot($name) {
  $r = New-Object Q+RECT; [Q]::GetWindowRect($h, [ref]$r) | Out-Null
  $w = $r.R - $r.L; $hh = $r.B - $r.T
  $bmp = New-Object System.Drawing.Bitmap $w, $hh
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($r.L, $r.T, 0, 0, $bmp.Size)
  $codec = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
  $ep = New-Object System.Drawing.Imaging.EncoderParameters 1
  $ep.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality), 88L
  $f = Join-Path $out $name; $bmp.Save($f, $codec, $ep); $g.Dispose(); $bmp.Dispose()
  "BEGIN-IMAGE $tag-$name"; [Convert]::ToBase64String([IO.File]::ReadAllBytes($f)); "END-IMAGE"
}
# Màu thật trên ảnh vừa chụp: mỗi mảnh viền đọc điểm giữa của nó, phải ngả xanh (xanh lam hơn đỏ rõ).
function RingPainted($name) {
  $b = New-Object System.Drawing.Bitmap (Join-Path $out $name); $no = @()
  foreach ($x in Ring) { if ($x -match "([4-7]):(-?\d+),(-?\d+) (\d+)x(\d+)") {
    $m = $Matches; $px = [int][math]::Floor(([int]$m[2] + [int]$m[4] / 2) * $scale); $py = [int][math]::Floor(([int]$m[3] + [int]$m[5] / 2) * $scale)
    $best = 0; foreach ($d in -1..1) { $xx = [math]::Min($b.Width - 1, [math]::Max(0, $px + $(if ([int]$m[4] -eq 1) { $d } else { 0 }))); $yy = [math]::Min($b.Height - 1, [math]::Max(0, $py + $(if ([int]$m[5] -eq 1) { $d } else { 0 }))); $c = $b.GetPixel($xx, $yy); $best = [math]::Max($best, $c.B - $c.R) }
    if ($best -lt 40) { $no += "$($m[1])=$best" } } }
  $b.Dispose(); $no -join " "
}
function Down { [Q]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero) }
function Up { [Q]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
# Toạ độ DIP trong cửa sổ Deskway sang điểm ảnh màn hình.
function Pt($x, $y) { $r = New-Object Q+RECT; [Q]::GetWindowRect($h, [ref]$r) | Out-Null; , @([int]($r.L + $x * $scale), [int]($r.T + $y * $scale)) }
function MoveTo($x, $y) { $p2 = Pt $x $y; [Q]::SetCursorPos($p2[0] - 6, $p2[1]) | Out-Null; Start-Sleep -Milliseconds 60; [Q]::SetCursorPos($p2[0], $p2[1]) | Out-Null; Start-Sleep -Milliseconds 220 }
function ClickAt($x, $y) { MoveTo $x $y; Down; Start-Sleep -Milliseconds 60; Up; Start-Sleep -Milliseconds 500 }
# Vị trí (DIP, trong cửa sổ) giữa một phần tử của thanh bên hay cửa sổ con của nó.
function Center($sel) {
  Cmd 'ui:send({cmd:"test_note",key:"rect",value:""})'
  $q = ConvertTo-Json $sel -Compress
  Cmd ('ui:(()=>{const e=$(' + $q + ');const r=e&&e.getClientRects().length?e.getBoundingClientRect():null;const n=e?(Object.keys(POPS).find(k=>POPS[k].doc===e.ownerDocument)||""):"";send({cmd:"test_note",key:"rect",value:r?JSON.stringify([r.x+r.width/2,r.y+r.height/2,n]):"none"})})()')
  $st = Probe; $v = $st.test_notes.rect
  if (-not $v -or $v -eq "none") { return $null }
  $a = $v | ConvertFrom-Json; $ox = 0; $oy = 0
  if ($a[2]) { $pp = $st.pops | Where-Object { $_.name -eq $a[2] }; if (-not $pp.visible) { return $null }; $ox = $pp.rect[0]; $oy = $pp.rect[1] }
  , @(($a[0] + $ox), ($a[1] + $oy))
}
function ClickSel($sel) { $c = Center $sel; if (-not $c) { "  (không thấy $sel)"; return }; ClickAt $c[0] $c[1] }
function Key($vk, [switch]$ctrl, [switch]$shift) {
  if ($ctrl) { [Q]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero) }; if ($shift) { [Q]::keybd_event(0x10, 0, 0, [UIntPtr]::Zero) }
  [Q]::keybd_event($vk, 0, 0, [UIntPtr]::Zero); [Q]::keybd_event($vk, 0, 2, [UIntPtr]::Zero)
  if ($shift) { [Q]::keybd_event(0x10, 0, 2, [UIntPtr]::Zero) }; if ($ctrl) { [Q]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero) }; Start-Sleep -Milliseconds 900
}
function Tabs($st) { $l = @(); foreach ($it in $st.space.items) { if ($it.kind -eq "tab") { $l += $it.tab } else { foreach ($t in $it.tabs) { $l += $t } } }; $l }
function IdOf($st, $like) { (Tabs $st | Where-Object { $_.url -like $like } | Select-Object -First 1).id }
function Shape($st) { ($st.space.items | ForEach-Object { if ($_.kind -eq "tab") { "$($_.tab.id)" } else { "[" + (($_.tabs | ForEach-Object { $_.id }) -join " ") + "]" } }) -join " " }
function TitleOf($st, $like) { (Tabs $st | Where-Object { $_.url -like $like } | Select-Object -First 1).title }
function Card { (@((Probe).pops | Where-Object { $_.name -eq "dw-perm" -and $_.visible }).Count -gt 0) }
function PageClick { $st = Probe; $a = $st.active_view; $r = New-Object Q+RECT; [Q]::GetWindowRect($h, [ref]$r) | Out-Null
  [Q]::SetForegroundWindow($h) | Out-Null
  $x = [int](($a[0] + $a[2] * 0.5) * $scale); $y = [int](($a[1] + $a[3] * 0.8) * $scale)
  [Q]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 200; Down; Start-Sleep -Milliseconds 60; Up; Start-Sleep 2 }
function Launch($urls) {
  $env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_WAIT = "1800"; $env:DESKWAY_SELFTEST_URLS = $urls
  Remove-Item (Join-Path $out "cmds.jsonl") -ErrorAction SilentlyContinue
  $script:p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr-$(Get-Random).txt")
  Start-Sleep 18; $script:p.Refresh(); $script:h = $script:p.MainWindowHandle
  [Q]::ShowWindow($script:h, 1) | Out-Null
  [Q]::MoveWindow($script:h, 20, 20, [int](1400 * $scale), [int](770 * $scale), $true) | Out-Null
  [Q]::SetForegroundWindow($script:h) | Out-Null; Start-Sleep 2
}
function Kill-Dw { Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 3 }
function Corners { (Get-Content (Join-Path $out "corners.txt") -Raw -Encoding utf8 -ErrorAction SilentlyContinue) }
function Ring { @((Corners) -split " ; " | Where-Object { $_ -match "hien=1 vien" }) }
# Mảnh viền nào nằm dưới một thẻ, menu đang hiện (phải không có).
function RingHit {
  $n = 0
  foreach ($x in Ring) { if ($x -match "(\d):(-?\d+),(-?\d+) (\d+)x(\d+)") { $a = 2..5 | ForEach-Object { [int]$Matches[$_] }
    foreach ($q in @((Probe).pops | Where-Object { $_.visible -and $_.name -notin @("dw-top", "dw-div") })) { $b = $q.rect
      if ($a[0] -lt $b[0] + $b[2] -and $b[0] -lt $a[0] + $a[2] -and $a[1] -lt $b[1] + $b[3] -and $b[1] -lt $a[1] + $a[3]) { $n++ } } } }
  $n
}
function Alive($label) { $script:p.Refresh(); if ($script:p.HasExited) { Show-DwCrash $label | Out-Host; return $false }; return $true }
function Ui($js) { Cmd "ui:$js" }
# Lệnh ui: chạy cả ở trang Cài đặt đang mở; chỉ thanh bên được trả lời, không thì hai bên ghi đè nhau.
function Note($key, $js) { Ui "if(document.getElementById(""app""))send({cmd:""test_note"",key:""$key"",value:String($js)})"; (Probe).test_notes.$key }
# Bấm chuột thật vào một phần tử của trang Cài đặt đang mở.
function ClickPage($sel) {
  Cmd ('page:(()=>{const e=document.querySelector(' + (ConvertTo-Json $sel -Compress) + ');e.scrollIntoView({block:"center",behavior:"instant"});const r=e.getBoundingClientRect();deskway.send(JSON.stringify({cmd:"test_note",key:"prect",value:JSON.stringify([r.x+r.width/2,r.y+r.height/2])}))})()')
  Start-Sleep 1; $st = Probe; $a = $st.test_notes.prect | ConvertFrom-Json; $v = $st.active_view
  [Q]::SetCursorPos([int](($v[0] + $a[0]) * $scale), [int](($v[1] + $a[1]) * $scale)) | Out-Null; Start-Sleep -Milliseconds 250; Down; Start-Sleep -Milliseconds 60; Up; Start-Sleep 2
}
function DragToPage($sel, $shot) {
  $a = Center $sel; $v = (Probe).active_view; if (-not $a) { "  (không thấy $sel)"; return }
  $s = Pt $a[0] $a[1]; $tx = [int](($v[0] + $v[2] - 90) * $scale); $ty = [int](($v[1] + $v[3] / 2) * $scale)
  [Q]::SetForegroundWindow($h) | Out-Null; [Q]::SetCursorPos($s[0], $s[1]) | Out-Null; Start-Sleep -Milliseconds 200; Down; Start-Sleep -Milliseconds 150
  for ($i = 1; $i -le 30; $i++) { [Q]::SetCursorPos([int]($s[0] + ($tx - $s[0]) * $i / 30), [int]($s[1] + ($ty - $s[1]) * $i / 30)) | Out-Null; Start-Sleep -Milliseconds 40 }
  Start-Sleep -Milliseconds 500; Shot $shot; Up; Start-Sleep 2
}
