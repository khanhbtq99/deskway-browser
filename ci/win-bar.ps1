# Thanh lệnh nổi (khung bo tròn có đúng chỗ dưới thanh lệnh không) và đổi nền sáng tối từ trang Cài đặt. Mỗi dòng "THANH ... đạt/SAI" là một phép thử.
# Mỗi dòng "GHÉP ... đạt/SAI" là một phép thử. Chỉ dùng trang thử trên chính máy này.
param([string]$Dir = "dist/Deskway")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class S {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, int d, UIntPtr e);
}
"@
[S]::SetProcessDPIAware() | Out-Null
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$tmp = Join-Path $env:RUNNER_TEMP "bar-test"; New-Item -ItemType Directory -Force $tmp | Out-Null
$port = 8793; $log = Join-Path $tmp "requests.txt"; "" | Set-Content $log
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
function Check($name, $good, $more = "") { if (-not $good) { $script:sai++ }; Write-Host "THANH $name : $(if ($good) { 'đạt' } else { 'SAI' }) $more" }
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
  Write-Host "BEGIN-IMAGE $name"; Write-Host ([Convert]::ToBase64String([IO.File]::ReadAllBytes($f))); Write-Host "END-IMAGE"
}
$warned = { param($s) (Act $s).title -like "Trang này*" }
function Alive($label) { $script:p.Refresh(); if ($script:p.HasExited) { Show-DwCrash $label | Out-Host; return $false }; return $true }
# ShowWindowAsync, không ShowWindow: ShowWindow chờ cửa sổ Deskway trả lời, nên Deskway treo thì bài thử treo theo.
function Front { $script:p.Refresh(); $h = $script:p.MainWindowHandle; [S]::ShowWindowAsync($h, 3) | Out-Null; [S]::SetForegroundWindow($h) | Out-Null; Start-Sleep -Milliseconds 300 }
# Deskway treo: in ngăn xếp mọi luồng của tiến trình chính (cdb gắn vào mà không dừng hẳn tiến trình).
function HangStacks($label) {
  $cdb = "C:\Program Files (x86)\Windows Kits\10\Debuggers\x64\cdb.exe"
  if (-not (Test-Path $cdb)) { Write-Host "  ($label) không có cdb"; return }
  $rel = (Resolve-Path "target/release" -ErrorAction SilentlyContinue).Path; if (-not $rel) { $rel = (Resolve-Path "dist/pdb" -ErrorAction SilentlyContinue).Path }
  $cefsym = @(Get-DwCefSymbols) | Where-Object { $_ -and (Test-Path (Join-Path $_ "libcef.dll.pdb")) } | Select-Object -First 1
  $sym = "srv*$env:RUNNER_TEMP\sym*https://msdl.microsoft.com/download/symbols;$rel"; if ($cefsym) { $sym = "$sym;$cefsym" }
  Write-Host "  --- ($label) Ngăn xếp các luồng khi treo:"
  & $cdb -pv -p $script:p.Id -y $sym -c ".symopt+0x40; .reload /f; ~0 kn 50; ~* kn 12; q" 2>&1 | ForEach-Object { "$_" } |
    Where-Object { $_ -match '^\s*[0-9a-f]{2}\s' -or $_ -match '^\s*[#.]?\s*\d+\s+Id:' } | Select-Object -First 160 | ForEach-Object { Write-Host "  $_" }
}
function Hung { $script:p.Refresh(); if ($script:p.HasExited) { return $false }; for ($i = 0; $i -lt 10; $i++) { $script:p.Refresh(); if ($script:p.Responding) { return $false }; Start-Sleep -Milliseconds 500 }; return $true }
function Key($k) { Front; if (Hung) { $script:sai++; Write-Host "THANH SAI: Deskway treo (cửa sổ không trả lời) trước phím $k"; Shot "treo-$($script:sai).jpg"; HangStacks "treo"; throw "treo" }; SendKey $k; Start-Sleep -Milliseconds 200 }
# Gửi phím ở một luồng riêng: SendWait chờ cửa sổ nhận phím, nên nếu Deskway treo thì bài thử không treo theo mà báo lại.
function SendKey($k) {
  $ps = [powershell]::Create().AddScript({ param($x) Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.SendKeys]::SendWait($x) }).AddArgument($k)
  $h = $ps.BeginInvoke()
  if (-not $h.AsyncWaitHandle.WaitOne(10000)) {
    $script:sai++; Write-Host "THANH SAI: Deskway không nhận phím $k sau 10 giây (treo)"
    $script:p.Refresh(); Write-Host "THANH-ĐO còn chạy=$(-not $script:p.HasExited) trả lời=$($script:p.Responding)"
    Shot "treo-$($script:sai).jpg"; HangStacks "treo"
    throw "treo"
  }
  $ps.EndInvoke($h) | Out-Null; $ps.Dispose()
}
function Step($t) { Write-Host "BƯỚC $t" }
$script:shots = 0
# Mở thanh lệnh nổi bằng Ctrl+L, chờ, đọc chỗ thanh lệnh và khung dưới nó, rồi đóng bằng Esc.
function OpenBar($label, $waitMs = 900, [switch]$Keep) {
  Key "^l"; Start-Sleep -Milliseconds $waitMs
  $st = Probe
  $stale = @($st.test.halo_stale)
  $open = [bool]$st.test.bar_open
  $info = if ($stale.Count) { ($stale | ForEach-Object { "tab $($_.tab) vẽ $($_.drawn -join ',') đúng ra $($_.want -join ',')" }) -join ' ; ' } else { "" }
  if ($null -eq $st.test.halo_stale) { $info = "(bản này không báo khung)" }
  Write-Host "THANH-ĐO $label : mở=$open thanh=$($st.test.bar_rect -join ',') lệch=$($stale.Count) $info"
  if ($stale.Count -and $script:shots -lt 6) { $script:shots++; Shot "thanh-lech-$script:shots.jpg" }
  if (-not $Keep) { Key "{ESC}"; Start-Sleep -Milliseconds 400 }
  return @{ open = $open; stale = $stale.Count }
}

try {
# ---------- 2. Đổi giao diện sáng tối ngay trong trang Cài đặt (như người dùng bấm) ----------
function ThemeClicks($label) {
  $okT = $true
  foreach ($v in @("light", "dark", "auto", "dark", "light", "auto")) {
    Cmd ("page:document.querySelector('[data-seg=theme][data-v=$v]').click()"); Start-Sleep -Milliseconds 600
    if (-not (Alive "đổi nền ($label) sang $v")) { $okT = $false; break }
  }
  Check "đổi nền trong Cài đặt: $label" $okT
  return $okT
}
Step "đổi nền trong Cài đặt"; Start-Dw "nen-caidat" "$ok/" $null; Start-Sleep 9; Front
Open "$ok/b"; Open "$ok/c"; Start-Sleep 2
$st = Probe; $tabs = @($st.space.items | Where-Object { $_.kind -eq "tab" } | ForEach-Object { $_.tab.id })
if ($tabs.Count -ge 2) { Cmd ('{"cmd":"sleep","tab":' + $tabs[0] + '}'); Start-Sleep 1 }
Cmd '{"cmd":"open_settings"}'; Start-Sleep 3
$go = ThemeClicks "trang thường, có tab ngủ"
if ($go) { Shot "nen-1-cai-dat.jpg" }
if ($go -and $tabs.Count -ge 2) {
  Cmd ('{"cmd":"activate","tab":' + $tabs[-1] + '}'); Start-Sleep 1; Cmd ('{"cmd":"split","tab":' + $tabs[1] + '}'); Start-Sleep 2
  Cmd '{"cmd":"open_settings"}'; Start-Sleep 3; $go = ThemeClicks "đang chia màn hình"
}
if ($go) { Cmd '{"cmd":"new_window"}'; Start-Sleep 4; Cmd '{"cmd":"open_settings"}'; Start-Sleep 3; $go = ThemeClicks "hai cửa sổ" }
if ($go) { Cmd '{"cmd":"space_private"}'; Start-Sleep 3; Cmd '{"cmd":"open_settings"}'; Start-Sleep 3; $go = ThemeClicks "không gian riêng tư" }
if ($go) { Cmd '{"cmd":"settings","patch":{"bar_top":true}}'; Start-Sleep 2; Key "^l"; Start-Sleep -Milliseconds 900; Cmd '{"cmd":"settings","patch":{"theme":"light"}}'; Start-Sleep 1; Cmd '{"cmd":"settings","patch":{"theme":"dark"}}'; Start-Sleep 1; Check "đổi nền khi thanh lệnh đang mở" (Alive "đổi nền khi thanh lệnh mở"); Key "{ESC}" }

} catch { Write-Host "THANH dừng phần đổi nền: $_" }
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
try {
# ---------- 1. Thanh địa chỉ trên trang: mở thanh lệnh nhiều lần trong nhiều tình huống ----------
Step "mở thanh lệnh"; Start-Dw "thanh" "$ok/" $null; Start-Sleep 9; Front
Cmd '{"cmd":"settings","patch":{"bar_top":true,"compact":false,"theme":"light"}}'; Start-Sleep 2
$all = @()
foreach ($i in 1..4) { $all += OpenBar "trên trang lượt $i" (300 + 150 * $i) }
$r = OpenBar "ảnh thanh lệnh (sáng)" 1200 -Keep; Shot "thanh-1-sang.jpg"; Key "{ESC}"; $all += $r
Open "$ok/b"; Start-Sleep -Milliseconds 200; $all += OpenBar "ngay khi trang đang tải" 400
Open "http://127.0.0.1:65530/"; Start-Sleep 2; $r = OpenBar "trang vừa lỗi" 900 -Keep; Shot "thanh-2-trang-loi.jpg"; Key "{ESC}"; $all += $r
$script:p.Refresh(); [S]::ShowWindowAsync($script:p.MainWindowHandle, 9) | Out-Null; Start-Sleep 1; $all += OpenBar "sau khi thu nhỏ cửa sổ" 600
Front; Start-Sleep 1; $all += OpenBar "sau khi phóng to lại cửa sổ" 600
Key "^{TAB}"; Start-Sleep 1; $all += OpenBar "sau khi đổi tab" 600
Cmd '{"cmd":"settings","patch":{"theme":"dark"}}'; Start-Sleep 2; $r = OpenBar "nền tối" 900 -Keep; Shot "thanh-3-toi.jpg"; Key "{ESC}"; $all += $r
Step "phóng to trang 125%"; Cmd '{"cmd":"settings","patch":{"theme":"light"}}'; Start-Sleep 1; Key "^{+}"; Start-Sleep -Milliseconds 400; $r = OpenBar "trang phóng to" 900 -Keep; Shot "thanh-5-phong-to.jpg"; Key "{ESC}"; $all += $r; Key "^0"; Start-Sleep -Milliseconds 500
Step "gõ chữ"
# Gõ cho danh sách gợi ý dài ra rồi ngắn lại: khung phải co giãn theo.
Key "^l"; Start-Sleep -Milliseconds 800; Key "d"; Start-Sleep -Milliseconds 900; $st = Probe; Write-Host "THANH-ĐO gõ 1 chữ: thanh=$($st.test.bar_rect -join ',') lệch=$(@($st.test.halo_stale).Count)"
Key "{BACKSPACE}"; Start-Sleep -Milliseconds 900; $st = Probe; Write-Host "THANH-ĐO xoá chữ: thanh=$($st.test.bar_rect -join ',') lệch=$(@($st.test.halo_stale).Count)"; Shot "thanh-4-sau-khi-xoa.jpg"
$all += @{ open = $true; stale = @($st.test.halo_stale).Count }
Key "{ESC}"
# Thu gọn thanh bên (cũng dùng thanh lệnh nổi).
Cmd '{"cmd":"settings","patch":{"bar_top":false,"compact":true,"theme":"light"}}'; Start-Sleep 2
foreach ($i in 1..2) { $all += OpenBar "thanh bên thu gọn lượt $i" 700 }
$bad = @($all | Where-Object { $_.stale -gt 0 }).Count; $opened = @($all | Where-Object { $_.open }).Count
Check "khung bo tròn luôn đúng chỗ dưới thanh lệnh" ($bad -eq 0) "($bad/$($all.Count) lần lệch, $opened lần mở được)"
Check "Deskway còn chạy sau khi mở thanh lệnh" (Alive "thanh lệnh")

} catch { Write-Host "THANH dừng phần thanh lệnh: $_" }

# ---------- 3. Trang lỗi tiếng Việt ----------
try {
Step "trang lỗi"; Start-Dw "trang-loi" "$ok/" $null; Start-Sleep 9; Front
Cmd '{"cmd":"settings","patch":{"bar_top":false,"compact":false,"theme":"light"}}'; Start-Sleep 1
function ErrCase($label, $url, $want, $shot) {
  Cmd ('{"cmd":"go","text":"' + $url + '"}')
  $st = Until { param($x) (Act $x).title -eq $want } 25
  $t = (Act $st).title
  Check "trang lỗi: $label" ($t -eq $want) "(tiêu đề: $t)"
  if ($shot) { Shot $shot }
}
ErrCase "không kết nối được" "http://127.0.0.1:65530/" "Không kết nối được tới trang này" "loi-1-ket-noi.jpg"
ErrCase "tên miền sai" "http://khong-co-trang-nay.invalid/" "Không tìm thấy tên miền" "loi-2-ten-mien.jpg"
# Trang cảnh báo chứng chỉ là của Chromium (chữ tiếng Việt của Chromium), chỉ đổi màu.
# Dùng chứng chỉ thử đã hết hạn trên loopback, không phụ thuộc DNS/mạng hay proxy bên ngoài.
$tlsDir = Join-Path $tmp ("tls-" + [guid]::NewGuid().ToString("N"))
$tlsServer = $null
try {
  New-Item -ItemType Directory -Path $tlsDir -ErrorAction Stop | Out-Null
  $tlsServer = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList @("ci/tls-error-server.py", ('"' + $tlsDir + '"')) -RedirectStandardOutput (Join-Path $tlsDir "stdout.txt") -RedirectStandardError (Join-Path $tlsDir "stderr.txt") -ErrorAction Stop
  $ready = Join-Path $tlsDir "ready.txt"
  $deadline = [DateTime]::UtcNow.AddSeconds(15)
  while (-not (Test-Path $ready) -and -not $tlsServer.HasExited -and [DateTime]::UtcNow -lt $deadline) { Start-Sleep -Milliseconds 100; $tlsServer.Refresh() }
  if ($tlsServer.HasExited -or -not (Test-Path $ready)) { throw "Máy chủ TLS thử không sẵn sàng" }
  [int]$tlsPort = Get-Content $ready -Raw -ErrorAction Stop
  if ($tlsPort -lt 1 -or $tlsPort -gt 65535) { throw "Cổng TLS thử không hợp lệ: $tlsPort" }
  Write-Host "THANH-ĐO TLS thử: $(Get-Content (Join-Path $tlsDir 'stdout.txt') -Raw)"
  ErrCase "chứng chỉ hết hạn" "https://127.0.0.1:$tlsPort/" "Lỗi bảo mật" "loi-3-chung-chi.jpg"
  $st = Probe; $hasBypass = $false
  Cmd "page:document.title=document.querySelectorAll('a,button').length+'|'+[...document.querySelectorAll('a,button')].map(e=>e.textContent.trim()).join(',')"; Start-Sleep 1
  $st = Probe; $t = (Act $st).title; Write-Host "THANH-ĐO nút trên trang chứng chỉ: $t"
  Cmd "page:document.title='dw='+(document.documentElement.dataset.deskway||'')+'|bg='+getComputedStyle(document.body).backgroundColor"; Start-Sleep 1
  $st = Probe; $t2 = (Act $st).title; Write-Host "THANH-ĐO màu trang chứng chỉ: $t2"
  Check "trang chứng chỉ mang màu Deskway" ($t2 -like "dw=cert|*") "($t2)"
  Shot "loi-3b-chung-chi-mau.jpg"
} catch {
  Check "dựng và thử chứng chỉ hết hạn trên máy này" $false "$_"
  if (Test-Path (Join-Path $tlsDir "stderr.txt")) { Get-Content (Join-Path $tlsDir "stderr.txt") | Write-Host }
} finally {
  if ($tlsServer -and -not $tlsServer.HasExited) {
    Stop-Process -Id $tlsServer.Id -Force -ErrorAction SilentlyContinue
    $tlsServer.WaitForExit(5000) | Out-Null
  }
  Remove-Item $tlsDir -Recurse -Force -ErrorAction SilentlyContinue
}
# Thử lại nhiều lần, đổi nền, chia màn hình, quay lại trang trước.
ErrCase "trang lỗi lần nữa" "http://127.0.0.1:65530/" "Không kết nối được tới trang này" $null
foreach ($i in 1..5) { Cmd "page:document.querySelector('button').click()"; Start-Sleep -Milliseconds 700 }
$st = Until { param($x) (Act $x).title -eq "Không kết nối được tới trang này" } 10
Check "bấm Thử lại 5 lần" ((Alive "thử lại") -and (Act $st).title -eq "Không kết nối được tới trang này")
Cmd '{"cmd":"settings","patch":{"theme":"dark"}}'; Start-Sleep 2; Shot "loi-4-nen-toi.jpg"
Cmd '{"cmd":"settings","patch":{"theme":"light"}}'; Start-Sleep 1
Check "đổi nền khi đang ở trang lỗi" (Alive "đổi nền ở trang lỗi")
Cmd ('{"cmd":"go","text":"' + "$ok/b" + '"}'); Start-Sleep 2
ErrCase "trang lỗi sau một trang thường" "http://127.0.0.1:65530/" "Không kết nối được tới trang này" $null
Key "%{LEFT}"; $st = Until { param($x) (Act $x).url -like "$ok/b*" } 10
Check "Quay lại từ trang lỗi về trang trước" ((Act $st).url -like "$ok/b*") "(địa chỉ: $((Act $st).url))"
Open "http://127.0.0.1:65530/"; Start-Sleep 3; $st = Probe; $tabs = @($st.space.items | Where-Object { $_.kind -eq "tab" } | ForEach-Object { $_.tab.id })
Cmd ('{"cmd":"split","tab":' + $tabs[0] + '}'); Start-Sleep 2; Shot "loi-5-chia-man-hinh.jpg"
Check "chia màn hình với trang lỗi" (Alive "chia màn hình trang lỗi")
Cmd '{"cmd":"space_private"}'; Start-Sleep 3; Cmd ('{"cmd":"go","text":"http://127.0.0.1:65530/"}'); Start-Sleep 3
Check "trang lỗi trong không gian riêng tư" (Alive "trang lỗi riêng tư")
} catch { Write-Host "THANH dừng phần trang lỗi: $_" }
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1

# ---------- 4. Không gian riêng tư không để lại gì trên đĩa ----------
try {
Step "riêng tư"
$mark = "dauvet-rieng-tu-7731"
function Leftovers($prof) {
  $hits = @()
  foreach ($f in Get-ChildItem $prof -Recurse -File -ErrorAction SilentlyContinue) {
    if ($f.Length -gt 50MB) { continue }
    $b = [IO.File]::ReadAllBytes($f.FullName)
    $a = [Text.Encoding]::UTF8.GetString($b); $u = [Text.Encoding]::Unicode.GetString($b)
    if ($a.Contains($mark) -or $u.Contains($mark)) { $hits += $f.FullName.Substring($prof.Length) }
  }
  $hits
}
Start-Dw "rieng-tu" "$ok/" $null; Start-Sleep 9; Front
$prof = $env:DESKWAY_PROFILE
Cmd '{"cmd":"space_private"}'; Start-Sleep 3
Open "$ok/?$mark-a"; Open "$ok/b?$mark-b"; Start-Sleep 4
$st = Probe; $priv = @($st.space.items | Where-Object { $_.kind -eq "tab" } | ForEach-Object { $_.tab.id })
Write-Host "THANH-ĐO tab riêng tư: $($priv -join ',')"
Start-Sleep 65  # chờ một lượt chụp ảnh tab và một lượt dọn
$st = Probe; Write-Host "THANH-ĐO ảnh tab trên đĩa: $($st.test.thumb_files)"
$thumbs = @(Get-ChildItem (Join-Path $prof "thumbs") -ErrorAction SilentlyContinue | ForEach-Object { $_.BaseName })
$bad = @($priv | Where-Object { $thumbs -contains "$_" })
Check "không ghi ảnh tab riêng tư xuống đĩa khi đang dùng" ($bad.Count -eq 0) "(ảnh của tab: $($bad -join ','))"
if ($priv.Count) { Cmd ('{"cmd":"close","tab":' + $priv[0] + '}'); Start-Sleep 1 }
$script:p.CloseMainWindow() | Out-Null; $script:p.WaitForExit(20000) | Out-Null
Check "Deskway tắt hẳn khi đóng cửa sổ" ($script:p.HasExited)
$h = @(Leftovers $prof)
Check "đóng Deskway xong không còn dấu vết trang riêng tư trên đĩa" ($h.Count -eq 0) "($($h -join ' ; '))"
# Tắt ngang (như sập) rồi mở lại: lần mở sau phải dọn.
$script:out = Join-Path $tmp "rieng-tu-3"; New-Item -ItemType Directory -Force $script:out | Out-Null
$env:DESKWAY_SELFTEST = $script:out; $env:DESKWAY_PROFILE = $prof
$script:p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $script:out "stderr.txt"); Start-Sleep 9; Front
Cmd '{"cmd":"space_private"}'; Start-Sleep 3; Open "$ok/c?$mark-c"; Start-Sleep 65
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
$h1 = @(Leftovers $prof); Write-Host "THANH-ĐO sau khi tắt ngang: $($h1 -join ' ; ')"
$script:p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $script:out "stderr2.txt"); Start-Sleep 9
$script:p.CloseMainWindow() | Out-Null; $script:p.WaitForExit(20000) | Out-Null
$h2 = @(Leftovers $prof)
Check "tắt ngang rồi mở lại: không còn dấu vết trang riêng tư" ($h2.Count -eq 0) "($($h2 -join ' ; '))"
} catch { Write-Host "THANH dừng phần riêng tư: $_" }
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1

# ---------- 5. Liên kết bấm từ ứng dụng khác khi Deskway đang tắt ----------
try {
Step "liên kết khi Deskway đang tắt"
Start-Dw "lien-ket" "$ok/" $null; Start-Sleep 9; Open "$ok/b"; Start-Sleep 3
$script:p.CloseMainWindow() | Out-Null; $script:p.WaitForExit(20000) | Out-Null; Start-Sleep 2
$env:DESKWAY_SELFTEST_URLS = ""  # chỉ liên kết, không mở thêm trang thử
Remove-Item (Join-Path $script:out "cmds.jsonl") -ErrorAction SilentlyContinue  # lệnh của lần chạy trước (mở /b) không được chạy lại
$script:p = Start-Process -PassThru -FilePath $exe -ArgumentList "$ok/c?dw-lien-ket-1" -RedirectStandardError (Join-Path $script:out "stderr2.txt"); Start-Sleep 10
$st = Until { param($x) (Act $x).url -like "*dw-lien-ket-1*" } 10
Check "mở liên kết khi Deskway chưa chạy (phiên cũ có tab)" ((Act $st).url -like "*dw-lien-ket-1*") "(tab đang mở: $((Act $st).url))"
$all = @($st.space.items | Where-Object { $_.kind -eq "tab" } | ForEach-Object { $_.tab.url })
Check "vẫn giữ các tab của phiên cũ" (@($all | Where-Object { $_ -like "$ok/b*" }).Count -ge 1) "($($all -join ' , '))"
} catch { Write-Host "THANH dừng phần liên kết: $_" }
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1

# ---------- 6. Săn lỗi khi chia màn hình với Calm Workspace ----------
try {
Step "săn lỗi chia màn hình (Calm)"
Start-Dw "san-chia" "$ok/" $null; Start-Sleep 9; Front
Cmd '{"cmd":"settings","patch":{"look":"calm","theme":"light","bar_top":false}}'; Start-Sleep 2
Open "$ok/b"; Open "$ok/c"; Open "$ok/?d"; Start-Sleep 3
$st = Probe; $tabs = @($st.space.items | Where-Object { $_.kind -eq "tab" } | ForEach-Object { $_.tab.id })
$okH = $true; $steps = 0
foreach ($round in 1..3) {
  foreach ($t in $tabs[1..($tabs.Count - 1)]) { Cmd ('{"cmd":"split","tab":' + $t + '}'); Start-Sleep -Milliseconds 400; $steps++ }
  Cmd '{"cmd":"split_mode","mode":2}'; Start-Sleep -Milliseconds 500
  foreach ($v in @(@("calm","dark"),@("frost","light"),@("calm","light"),@("frost","dark"))) {
    Cmd ('{"cmd":"settings","patch":{"look":"' + $v[0] + '","theme":"' + $v[1] + '"}}'); Start-Sleep -Milliseconds 350; $steps++
    if (-not (Alive "chia màn hình, đổi sang $($v -join ' ')")) { $okH = $false; break }
  }
  if (-not $okH) { break }
  $script:p.Refresh(); [S]::ShowWindowAsync($script:p.MainWindowHandle, 9) | Out-Null; Start-Sleep -Milliseconds 600; Front
  foreach ($t in $tabs) { Cmd ('{"cmd":"activate","tab":' + $t + '}'); Start-Sleep -Milliseconds 250; $steps++ }
  foreach ($t in $tabs[1..($tabs.Count - 1)]) { Cmd ('{"cmd":"split_remove","tab":' + $t + '}'); Start-Sleep -Milliseconds 300; $steps++ }
  if (-not (Alive "chia màn hình lượt $round")) { $okH = $false; break }
}
Check "chia màn hình với Calm: chia, đổi theme, đổi cỡ cửa sổ, gỡ chia, 3 lượt ($steps bước)" $okH
if ($okH) { Cmd '{"cmd":"settings","patch":{"look":"calm","theme":"light"}}'; foreach ($t in $tabs[1..2]) { Cmd ('{"cmd":"split","tab":' + $t + '}') }; Start-Sleep 2; Shot "calm-chia-sau-san-loi.jpg" }
} catch { Write-Host "THANH dừng phần săn lỗi chia màn hình: $_" }
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
"THANH tổng: $script:sai phép thử SAI"
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force
Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
exit $script:sai
