# Bản ghép đợt 2: không gian riêng tư, hai cửa sổ, thẻ hỏi file khi thanh bên thu lại và khi thanh địa chỉ ở trên trang.
# Mỗi dòng "GHÉP ... đạt/SAI" là một phép thử. Chỉ dùng trang thử trên chính máy này.
param([string]$Dir = "dist/Deskway")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class S {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, int d, UIntPtr e);
}
"@
[S]::SetProcessDPIAware() | Out-Null
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$tmp = Join-Path $env:RUNNER_TEMP "r2-merge"; New-Item -ItemType Directory -Force $tmp | Out-Null
$port = 8792; $log = Join-Path $tmp "requests.txt"; "" | Set-Content $log
$server = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList @("ci/safety-server.py", $port, $log)
$ok = "http://trang.localhost:$port"; $bad = "http://xau.localhost:$port"
$dl = Join-Path $env:USERPROFILE "Downloads"
Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue
$script:sai = 0
. (Join-Path $PSScriptRoot "win-dumps.ps1"); Enable-DwDumps

function Start-Dw($name, $url, $listUrl) {
  Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
  $script:out = Join-Path $tmp $name; New-Item -ItemType Directory -Force $script:out | Out-Null
  $env:DESKWAY_PROFILE = Join-Path $tmp "profile-$name"
  $env:DESKWAY_SELFTEST = $script:out; $env:DESKWAY_SELFTEST_WAIT = "2000"; $env:DESKWAY_SELFTEST_URLS = $url
  if ($listUrl) { $env:DESKWAY_SAFETY_URL = $listUrl } else { Remove-Item Env:DESKWAY_SAFETY_URL -ErrorAction SilentlyContinue }
  $script:p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $script:out "stderr.txt")
}
function Cmd($line) { Add-Content -Path (Join-Path $script:out "cmds.jsonl") -Value $line -Encoding utf8; Start-Sleep -Milliseconds 700 }
function Probe {
  $f = Join-Path $script:out "state.json"; Remove-Item $f -ErrorAction SilentlyContinue; Cmd "probe"
  for ($i = 0; $i -lt 30 -and -not (Test-Path $f); $i++) { Start-Sleep -Milliseconds 200 }
  Start-Sleep -Milliseconds 150; Get-Content $f -Raw -Encoding utf8 -ErrorAction SilentlyContinue | ConvertFrom-Json
}
function Act($st) {
  $all = @($st.space.pinned); foreach ($it in $st.space.items) { if ($it.kind -eq "tab") { $all += $it.tab } else { $all += $it.tabs } }
  $all | Where-Object { $_.id -eq $st.active } | Select-Object -First 1
}
# Chờ tới khi điều kiện đúng (tối đa vài giây) rồi trả về trạng thái cuối.
function Until([scriptblock]$c, $n = 8) { for ($i = 0; $i -lt $n; $i++) { $st = Probe; if (& $c $st) { return $st } }; return $st }
function Check($name, $good, $more = "") { if (-not $good) { $script:sai++ }; "GHÉP $name : $(if ($good) { 'đạt' } else { 'SAI' }) $more" }
function Sent($h) { @(Get-Content $log | Where-Object { $_ -like "$h *" }) }
function Open($u) { Cmd ('{"cmd":"new","url":"' + $u + '"}') }
function Shot($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $codec = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
  $ep = New-Object System.Drawing.Imaging.EncoderParameters 1
  $ep.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality), 85L
  $f = Join-Path $tmp $name; $bmp.Save($f, $codec, $ep); $g.Dispose(); $bmp.Dispose()
  "BEGIN-IMAGE $name"; [Convert]::ToBase64String([IO.File]::ReadAllBytes($f)); "END-IMAGE"
}
$warned = { param($s) (Act $s).title -like "Trang này*" }
function Alive($label) { $script:p.Refresh(); if ($script:p.HasExited) { Show-DwCrash $label | Out-Host; return $false }; return $true }

# ---------- 1. Không gian riêng tư thật: mở, mở trang, về không gian thường, 4 lượt ----------
Start-Dw "rieng" "$ok/" $null; Start-Sleep 9
$script:p.Refresh(); $h = $script:p.MainWindowHandle; [S]::ShowWindow($h, 3) | Out-Null; [S]::SetForegroundWindow($h) | Out-Null
$st = Probe; $home0 = $st.space.id; $okAll = $true
foreach ($i in 1..4) {
  Cmd '{"cmd":"space_private"}'; Start-Sleep 3
  $st = Until { param($s) $s.space.profile -eq "private" }
  $inPriv = $st -and $st.space.profile -eq "private"
  Open "$ok/rieng-$i"; Start-Sleep 3
  if ($i -eq 1) { Shot "ghep-1-khong-gian-rieng.jpg" }
  $alive = Alive "không gian riêng tư lượt $i"
  if ($alive) { Cmd ('{"cmd":"space_switch","space":' + $home0 + '}'); Start-Sleep 2; $alive = Alive "về không gian thường lượt $i" }
  Check "không gian riêng tư lượt $i" ($inPriv -and $alive) "(không gian: $($st.space.name) $($st.space.profile))"
  if (-not $alive) { $okAll = $false; break }
}
if ($okAll) { $st = Probe; Check "về không gian thường, Deskway còn chạy" ($st -and $st.space.id -eq $home0) }

# ---------- 2. Hai cửa sổ cùng lúc ----------
if (-not $script:p.HasExited) {
  Cmd '{"cmd":"new_window"}'; Start-Sleep 5
  $st = Until { param($s) $s.test.windows -ge 2 }
  Check "mở cửa sổ thứ hai" ($st.test.windows -ge 2) "(windows=$($st.test.windows))"
  Open "$ok/cua-so-2"; Start-Sleep 3; Shot "ghep-2-hai-cua-so.jpg"
  Check "hai cửa sổ: Deskway còn chạy" (Alive "hai cửa sổ")
}

# ---------- 3. Thẻ hỏi file khi thanh bên thu lại, rồi khi thanh địa chỉ ở trên trang ----------
function Get-File($n) { Open "$ok/tai/$n"; Start-Sleep 2 }
$n = 0
foreach ($lay in @(@{ name = "thanh bên thu lại"; patch = '{"compact":true,"bar_top":false}'; shot = "ghep-3-the-file-thanh-ben-thu.jpg" }, @{ name = "thanh địa chỉ trên trang"; patch = '{"compact":false,"bar_top":true}'; shot = "ghep-4-the-file-thanh-tren.jpg" })) {
  $n++
  Start-Dw "file-$n" "$ok/" "http://127.0.0.1:$port/list.txt"; Start-Sleep 9
  $script:p.Refresh(); $h = $script:p.MainWindowHandle; [S]::ShowWindow($h, 3) | Out-Null; [S]::SetForegroundWindow($h) | Out-Null
  Cmd ('{"cmd":"settings","patch":' + $lay.patch + '}'); Start-Sleep 2
  Get-File "hoa-don.pdf.exe"; $st = Until { param($s) @($s.file_cards).Count -gt 0 }; $c = @($st.file_cards)[0]
  Start-Sleep 1; Shot $lay.shot
  Check "thẻ hỏi file ($($lay.name))" ($c -and $c.name -eq "hoa-don.pdf.exe" -and -not (Test-Path "$dl/hoa-don.pdf.exe"))
  if ($c) { Cmd ('{"cmd":"download_discard","id":' + $c.id + '}'); Start-Sleep 2; $st = Probe; Check "bỏ file ($($lay.name))" (@($st.file_cards).Count -eq 0 -and -not (Test-Path "$dl/hoa-don.pdf.exe")) }
  Check "Deskway còn chạy ($($lay.name))" (Alive "thẻ file $($lay.name)")
}

# ---------- 4. Đổi nền sáng tối nhiều lần (góc bo được vẽ lại), cả khi đang chia màn hình và trong không gian riêng tư ----------
Start-Dw "nen" "$ok/" $null; Start-Sleep 9
$script:p.Refresh(); $h = $script:p.MainWindowHandle; [S]::ShowWindow($h, 3) | Out-Null; [S]::SetForegroundWindow($h) | Out-Null
$ok4 = $true
foreach ($i in 1..3) { Cmd '{"cmd":"settings","patch":{"theme":"light"}}'; Start-Sleep 1; Cmd '{"cmd":"settings","patch":{"theme":"dark"}}'; Start-Sleep 1; if (-not (Alive "đổi nền lượt $i")) { $ok4 = $false; break } }
Check "đổi nền sáng tối 3 lần" $ok4
if ($ok4) {
  $st = Probe; $a = (Act $st).id; Open "$ok/chia"; Start-Sleep 2; Cmd ('{"cmd":"split","tab":' + $a + '}'); Start-Sleep 2
  Cmd '{"cmd":"settings","patch":{"theme":"light"}}'; Start-Sleep 2; Shot "ghep-5-nen-sang-chia.jpg"; Cmd '{"cmd":"settings","patch":{"theme":"dark"}}'; Start-Sleep 2
  Check "đổi nền khi đang chia màn hình" (Alive "đổi nền khi chia")
}
if (-not $script:p.HasExited) {
  Cmd '{"cmd":"space_private"}'; Start-Sleep 3; Cmd '{"cmd":"settings","patch":{"theme":"light"}}'; Start-Sleep 2; Cmd '{"cmd":"settings","patch":{"theme":"dark"}}'; Start-Sleep 2
  Check "đổi nền trong không gian riêng tư" (Alive "đổi nền trong không gian riêng tư")
}

"GHÉP tổng: $script:sai phép thử SAI"
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force
Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
exit $script:sai
