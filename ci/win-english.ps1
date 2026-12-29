# Giao diện tiếng Anh trên Windows: hồ sơ đã chọn English, đổi ngôn ngữ trong Cài đặt rồi mở lại, và RAM hai tiếng.
# Mỗi dòng "TIẾNG-ANH ... đạt/SAI" là một phép thử. Chỉ dùng trang thử trên chính máy này.
param([string]$Dir = "dist/Deskway")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class S {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
"@
[S]::SetProcessDPIAware() | Out-Null
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$tmp = Join-Path $env:RUNNER_TEMP "en-test"; New-Item -ItemType Directory -Force $tmp | Out-Null
$port = 8794; $log = Join-Path $tmp "requests.txt"; "" | Set-Content $log
$server = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList @("ci/safety-server.py", $port, $log)
$ok = "http://trang.localhost:$port"
Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue
$script:sai = 0
. (Join-Path $PSScriptRoot "win-dumps.ps1"); Enable-DwDumps

function Start-Dw($name, $prof, $url) {
  Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
  $script:out = Join-Path $tmp $name; New-Item -ItemType Directory -Force $script:out | Out-Null
  Remove-Item (Join-Path $script:out "cmds.jsonl") -ErrorAction SilentlyContinue
  $env:DESKWAY_PROFILE = $prof
  $env:DESKWAY_SELFTEST = $script:out; $env:DESKWAY_SELFTEST_WAIT = "2000"; $env:DESKWAY_SELFTEST_URLS = $url
  $script:p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $script:out "stderr.txt")
  Start-Sleep 9; Front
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
function Until([scriptblock]$c, $n = 10) { for ($i = 0; $i -lt $n; $i++) { $st = Probe; if (& $c $st) { return $st } }; return $st }
function Check($name, $good, $more = "") { if (-not $good) { $script:sai++ }; Write-Host "TIẾNG-ANH $name : $(if ($good) { 'đạt' } else { 'SAI' }) $more" }
function Front { $script:p.Refresh(); $h = $script:p.MainWindowHandle; [S]::ShowWindowAsync($h, 3) | Out-Null; [S]::SetForegroundWindow($h) | Out-Null; Start-Sleep -Milliseconds 300 }
function Alive($label) { $script:p.Refresh(); if ($script:p.HasExited) { Show-DwCrash $label | Out-Host; return $false }; return $true }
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
function Settings-Title { Cmd '{"cmd":"go","text":"deskway://settings"}'; $st = Until { param($x) (Act $x).title -in @("Settings", "Cài đặt") }; return (Act $st).title }
function Ram { $m = 0; Get-Process Deskway -ErrorAction SilentlyContinue | ForEach-Object { $m += $_.PrivateMemorySize64 }; [math]::Round($m / 1MB) }

# ---------- 1. Hồ sơ đã chọn English từ trước ----------
try {
  $prof = Join-Path $tmp "profile-en"; New-Item -ItemType Directory -Force $prof | Out-Null
  Set-Content (Join-Path $prof "settings.json") '{"language":"en"}' -Encoding utf8
  Start-Dw "en" $prof "$ok/"
  $t = Settings-Title
  Check "hồ sơ English: trang Cài đặt tiếng Anh" ($t -eq "Settings") "(tiêu đề: $t)"
  Shot "en-1-cai-dat.jpg"
  Cmd ('{"cmd":"settings","patch":{"look":"calm"}}'); Start-Sleep 2; Shot "en-2-cai-dat-calm.jpg"
  Cmd ('{"cmd":"settings","patch":{"look":"frost"}}'); Start-Sleep 1
  Cmd ('{"cmd":"new","url":"' + $ok + '/b"}'); Start-Sleep 3; Shot "en-3-thanh-ben.jpg"
  Check "hồ sơ English: Deskway còn chạy" (Alive "hồ sơ English")
  $script:ramEn = Ram; Write-Host "TIẾNG-ANH-ĐO RAM 2 tab, tiếng Anh: $($script:ramEn) MB"
} catch { Write-Host "TIẾNG-ANH dừng phần 1: $_"; $script:sai++ }

# ---------- 2. Hồ sơ tiếng Việt, đổi sang English trong Cài đặt rồi mở lại ----------
try {
  $prof = Join-Path $tmp "profile-vi"; New-Item -ItemType Directory -Force $prof | Out-Null
  Start-Dw "vi" $prof "$ok/"
  $t = Settings-Title
  Check "hồ sơ mới: vẫn tiếng Việt" ($t -eq "Cài đặt") "(tiêu đề: $t)"
  Cmd ('{"cmd":"new","url":"' + $ok + '/b"}'); Start-Sleep 3
  $script:ramVi = Ram; Write-Host "TIẾNG-ANH-ĐO RAM 2 tab, tiếng Việt: $($script:ramVi) MB"
  Cmd ('{"cmd":"go","text":"deskway://settings"}'); Start-Sleep 2
  Cmd '{"cmd":"settings","patch":{"language":"en"}}'; Start-Sleep 2; Shot "en-4-doi-ngon-ngu.jpg"
  $t = (Act (Probe)).title
  Check "đổi ngôn ngữ: chưa đổi giữa phiên" ($t -eq "Cài đặt") "(tiêu đề: $t)"
  $script:p.CloseMainWindow() | Out-Null; $script:p.WaitForExit(20000) | Out-Null; Start-Sleep 2
  $saved = Get-Content (Join-Path $prof "settings.json") -Raw -ErrorAction SilentlyContinue
  Check "đổi ngôn ngữ: đã lưu English" ($saved -match '"language"\s*:\s*"en"')
  Start-Dw "vi-2" $prof ""
  $t = Settings-Title
  Check "đổi ngôn ngữ: mở lại là tiếng Anh" ($t -eq "Settings") "(tiêu đề: $t)"
  Shot "en-5-sau-khi-mo-lai.jpg"
  Check "đổi ngôn ngữ: Deskway còn chạy" (Alive "đổi ngôn ngữ")
} catch { Write-Host "TIẾNG-ANH dừng phần 2: $_"; $script:sai++ }

# ---------- 3. Hồ sơ mới trên Windows tiếng Anh: tự chọn English, cả thanh bên ----------
try {
  $env:DESKWAY_TEST_WINDOWS_LANG = "0x0409"
  $prof = Join-Path $tmp "profile-win-en"; New-Item -ItemType Directory -Force $prof | Out-Null
  Start-Dw "win-en" $prof "$ok/"
  $t = Settings-Title
  Check "hồ sơ mới, Windows tiếng Anh: Cài đặt tiếng Anh" ($t -eq "Settings") "(tiêu đề: $t)"
  Cmd 'ui:send({cmd:"test_note",key:"nt",value:document.querySelector(".new-tab span").textContent})'; Start-Sleep 0.5
  $nt = (Probe).test_notes.nt
  Check "hồ sơ mới, Windows tiếng Anh: thanh bên tiếng Anh" ($nt -eq "New tab") "(nút tab mới: $nt)"
  Shot "en-6-ho-so-moi-windows-tieng-anh.jpg"
  Check "hồ sơ mới, Windows tiếng Anh: Deskway còn chạy" (Alive "hồ sơ mới Windows tiếng Anh")
} catch { Write-Host "TIẾNG-ANH dừng phần 3: $_"; $script:sai++ }
$env:DESKWAY_TEST_WINDOWS_LANG = "0x042a"

# ---------- 4. Hồ sơ cũ có hai phím tắt tự đặt trùng nhau: chỉ một lệnh giữ phím, người dùng thấy ở Cài đặt ----------
try {
  $prof = Join-Path $tmp "profile-trung-phim"; New-Item -ItemType Directory -Force $prof | Out-Null
  Set-Content (Join-Path $prof "settings.json") '{"language":"vi","keys":{"new_tab":"Ctrl+Shift+Y","reload":"control + shift + y"}}' -Encoding utf8
  Start-Dw "trung-phim" $prof "$ok/"
  $k = (Probe).settings.keys
  Write-Host "TIẾNG-ANH-ĐO phím tắt trùng sau khi nạp: Tab mới '$($k.new_tab)', Tải lại trang '$($k.reload)'"
  $held = @(@($k.new_tab, $k.reload) | Where-Object { $_ -eq "Ctrl+Shift+Y" }).Count
  Check "phím tắt trùng: chỉ một lệnh giữ Ctrl+Shift+Y" ($held -eq 1) "(Tab mới '$($k.new_tab)', Tải lại '$($k.reload)')"
  Cmd '{"cmd":"go","text":"deskway://settings"}'; Start-Sleep 3
  Cmd 'page:send({cmd:"test_note",key:"rk",value:[...document.querySelectorAll(".row-k")].slice(0,40).map(r=>r.innerText.replace(/\s+/g," ").trim()).filter(t=>/Tab mới|Tải lại/.test(t)).join(" | ")})'; Start-Sleep 0.6
  Write-Host "TIẾNG-ANH-ĐO phím tắt trùng, trang Cài đặt hiện: $((Probe).test_notes.rk)"
  Shot "en-7-phim-tat-trung.jpg"
  Check "phím tắt trùng: Deskway còn chạy" (Alive "phím tắt trùng")
} catch { Write-Host "TIẾNG-ANH dừng phần 4: $_"; $script:sai++ }

Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force
Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
Write-Host "TIẾNG-ANH tổng: $($script:sai) phép thử SAI"
if ($script:sai -gt 0) { exit 1 }
exit 0
