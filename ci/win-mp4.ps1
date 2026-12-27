# Thử phát MP4 (H.264/AAC) và so nhân đang dùng với CEF chính thức. Chạy ở mọi bản để so: nhân chính thức
# phải báo không hỗ trợ, nhân có MP4 phải phát được (máy GitHub không có card đồ hoạ: H.264 có thể không chạy).
param([string]$Dir, [string]$OfficialCef = "")
. (Join-Path $PSScriptRoot "win-dumps.ps1")
Enable-DwDumps
$ErrorActionPreference = "Continue"
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$out = Join-Path $env:RUNNER_TEMP "win-mp4"; New-Item -ItemType Directory -Force $out | Out-Null
function Cmd($line) { Add-Content -Path (Join-Path $out "cmds.jsonl") -Value $line -Encoding utf8; Start-Sleep -Milliseconds 900 }
function Probe { Remove-Item (Join-Path $out "state.json") -ErrorAction SilentlyContinue; Cmd "probe"; Start-Sleep 1; Get-Content (Join-Path $out "state.json") -Raw -Encoding utf8 | ConvertFrom-Json }
function ActiveTitle { $st = Probe; $id = $st.active; foreach ($t in $st.space.pinned) { if ($t.id -eq $id) { return $t.title } }; foreach ($it in $st.space.items) { if ($it.kind -eq "tab") { if ($it.tab.id -eq $id) { return $it.tab.title } } else { foreach ($t in $it.tabs) { if ($t.id -eq $id) { return $t.title } } } }; "" }
function WaitTitle($prefix, $sec) { for ($i = 0; $i -lt $sec; $i++) { $t = ActiveTitle; if ($t -like "$prefix*") { return $t }; Start-Sleep 1 }; "(hết giờ) " + (ActiveTitle) }
"Nhân: $env:DESKWAY_ENGINE"

# 1. So file và hàm xuất của libcef.dll với CEF chính thức (chỉ khi có bản chính thức để so).
if ($OfficialCef -and (Test-Path $OfficialCef)) {
  $mine = Get-ChildItem (Resolve-Path $Dir).Path -File | Where-Object { $_.Extension -in ".dll",".pak",".dat",".bin",".json" } | Sort-Object Name
  $off = Get-ChildItem $OfficialCef -File | Where-Object { $_.Extension -in ".dll",".pak",".dat",".bin",".json" } | Sort-Object Name
  $a = $mine.Name; $b = $off.Name
  "MP4-FILE chỉ ở nhân này: $((Compare-Object $a $b | Where-Object SideIndicator -eq '<=').InputObject -join ', ')"
  "MP4-FILE chỉ ở bản chính thức: $((Compare-Object $a $b | Where-Object SideIndicator -eq '=>').InputObject -join ', ')"
  foreach ($f in $mine) { $o = $off | Where-Object Name -eq $f.Name; if ($o) { "MP4-CỠ $($f.Name): $([math]::Round($f.Length/1MB,1)) MB (chính thức $([math]::Round($o.Length/1MB,1)) MB)" } }
  $vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -property installationPath
  $db = Get-ChildItem -Recurse -Filter dumpbin.exe (Join-Path $vs "VC\Tools\MSVC") | Where-Object FullName -like "*Hostx64\x64*" | Select-Object -First 1
  if ($db) {
    $e1 = & $db.FullName /exports (Join-Path (Resolve-Path $Dir).Path "libcef.dll") | Select-String '^\s+\d+\s+[0-9A-F]+\s+[0-9A-F]+\s+(\S+)' | ForEach-Object { $_.Matches[0].Groups[1].Value } | Sort-Object
    $e2 = & $db.FullName /exports (Join-Path $OfficialCef "libcef.dll") | Select-String '^\s+\d+\s+[0-9A-F]+\s+[0-9A-F]+\s+(\S+)' | ForEach-Object { $_.Matches[0].Groups[1].Value } | Sort-Object
    $d = Compare-Object $e1 $e2
    "MP4-XUẤT libcef.dll: $($e1.Count) hàm, chính thức $($e2.Count); khác nhau: $(if ($d) { ($d | ForEach-Object { $_.SideIndicator + $_.InputObject }) -join ', ' } else { 'không' })"
    foreach ($n in "libEGL.dll","libGLESv2.dll","chrome_elf.dll","d3dcompiler_47.dll","vk_swiftshader.dll","vulkan-1.dll") {
      if ((Test-Path (Join-Path (Resolve-Path $Dir).Path $n)) -and (Test-Path (Join-Path $OfficialCef $n))) {
        $x1 = (& $db.FullName /exports (Join-Path (Resolve-Path $Dir).Path $n) | Select-String '^\s+\d+\s+[0-9A-F]+').Count
        $x2 = (& $db.FullName /exports (Join-Path $OfficialCef $n) | Select-String '^\s+\d+\s+[0-9A-F]+').Count
        "MP4-XUẤT ${n}: $x1 (chính thức $x2)"
      }
    }
  } else { "Không thấy dumpbin để so hàm xuất" }
}

# 2. Mở Deskway trống, đếm kết nối mạng trong 25 giây đầu (không mở trang nào).
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "mp4-profile"
$env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_WAIT = "5400"
$env:DESKWAY_SELFTEST_URLS = "about:blank"
Remove-Item Env:DESKWAY_SELFTEST_QUICK, Env:DESKWAY_SELFTEST_MODE, Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue
$p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr.txt")
$seen = @{}
for ($i = 0; $i -lt 25; $i++) {
  $ids = @(Get-Process -Name Deskway -ErrorAction SilentlyContinue | ForEach-Object Id)
  Get-NetTCPConnection -ErrorAction SilentlyContinue | Where-Object { $ids -contains $_.OwningProcess -and $_.RemoteAddress -notin "127.0.0.1","::1","0.0.0.0","::" } | ForEach-Object { $seen["$($_.RemoteAddress):$($_.RemotePort)"] = 1 }
  Get-NetUDPEndpoint -ErrorAction SilentlyContinue | Where-Object { $ids -contains $_.OwningProcess -and $_.LocalPort -eq 5353 } | ForEach-Object { $seen["udp:5353 (mDNS)"] = 1 }
  Start-Sleep 1
}
$names = foreach ($k in $seen.Keys) { $ip = ($k -split ':')[0]; $n = try { [System.Net.Dns]::GetHostEntry($ip).HostName } catch { "?" }; "$k ($n)" }
"MP4-MẠNG lúc mở (25 s, trang trống): $(if ($names) { $names -join '; ' } else { 'không có kết nối ra ngoài' })"

# 3. Trang thử cục bộ: canPlayType, MP4 thường, AAC riêng, WebM để so.
$web = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList @("-m", "http.server", "8771", "--bind", "127.0.0.1", "--directory", (Resolve-Path ci).Path)
Start-Sleep 2
Cmd '{"cmd":"go","text":"http://127.0.0.1:8771/test-pages/mp4.html"}'
"MP4-TRANG-THỬ: $(WaitTitle 'MP4:' 30)"
$p.Refresh(); "Còn sống sau trang thử: $(-not $p.HasExited)"

# 4. Trang thật: đọc khả năng phát và video đầu tiên trên trang sau khi tải.
$probe = 'setTimeout(()=>{const v=[...document.querySelectorAll("video")];const f=v.find(x=>!x.paused)||v[0];const c=document.createElement("video").canPlayType("video/mp4; codecs=\"avc1.42E01E, mp4a.40.2\"");document.title="VID:"+JSON.stringify({n:v.length,canPlay:c,src:f?(f.currentSrc||"").slice(0,40):null,t:f?+f.currentTime.toFixed(1):null,w:f?f.videoWidth:null,err:f&&f.error?f.error.code:null,paused:f?f.paused:null})},1500)'
foreach ($u in "https://www.youtube.com/watch?v=aqz-KE-bpKQ", "https://www.tiktok.com/explore", "https://www.facebook.com/watch/") {
  Cmd ('{"cmd":"go","text":"' + $u + '"}'); Start-Sleep 25
  Cmd "page:$probe"
  "MP4-WEB $u -> $(WaitTitle 'VID:' 12)"
  $p.Refresh(); if ($p.HasExited) { "Deskway đã tắt ở $u"; Show-DwCrash; break }
}
# 5. Âm thanh đang phát + đổi tab qua lại liên tục 30 giây (bắt lỗi giải mã AAC ở tiến trình GPU).
Cmd '{"cmd":"go","text":"http://127.0.0.1:8771/test-pages/mp4.html"}'; Start-Sleep 3
$tA = (Probe).active
Cmd '{"cmd":"new","url":"about:blank"}'; Start-Sleep 2
$tB = (Probe).active
for ($i = 0; $i -lt 15; $i++) { Cmd ('{"cmd":"activate","tab":' + $tA + '}'); Start-Sleep 1; Cmd ('{"cmd":"activate","tab":' + $tB + '}'); Start-Sleep 1 }
$p.Refresh(); "MP4-SỐNG sau 30 s đổi tab khi đang phát: $(-not $p.HasExited)"
$gpuDead = Select-String -Path (Join-Path $out "stderr.txt") -Pattern "GPU process exited|gpu_process_host|Media Foundation|MFT" -SimpleMatch -ErrorAction SilentlyContinue | Select-Object -First 8
if ($gpuDead) { "Dòng đáng chú ý trong nhật ký:"; $gpuDead | ForEach-Object { "  " + $_.Line.Substring(0, [Math]::Min(200, $_.Line.Length)) } }
if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
Stop-Process -Id $web.Id -Force -ErrorAction SilentlyContinue

# 6. Đổi nhân qua lại với cùng một hồ sơ: dữ liệu (tab, cookie, đăng nhập, cài đặt) phải còn nguyên.
if ($OfficialCef -and (Test-Path $OfficialCef)) {
  $offDir = Join-Path $env:RUNNER_TEMP "deskway-official"
  Remove-Item -Recurse -Force $offDir -ErrorAction SilentlyContinue
  Copy-Item -Recurse (Resolve-Path $Dir).Path $offDir
  Get-ChildItem $OfficialCef -File | Where-Object { $_.Extension -in ".dll",".pak",".dat",".bin",".json" } | Copy-Item -Destination $offDir -Force
  Copy-Item -Recurse -Force (Join-Path $OfficialCef "locales") $offDir
  $web = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList @("-m", "http.server", "8771", "--bind", "127.0.0.1", "--directory", (Resolve-Path ci).Path)
  Start-Sleep 2
  $env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "swap-profile"
  Remove-Item -Recurse -Force $env:DESKWAY_PROFILE -ErrorAction SilentlyContinue
  function RunOnce($exePath, $label, $actions) {
    Remove-Item (Join-Path $out "cmds.jsonl"), (Join-Path $out "state.json") -ErrorAction SilentlyContinue
    $env:DESKWAY_SELFTEST_URLS = ""
    $q = Start-Process -PassThru -FilePath $exePath -RedirectStandardError (Join-Path $out "stderr-$label.txt")
    Start-Sleep 12
    & $actions
    $st = Probe
    $titles = @(); foreach ($t in $st.space.pinned) { $titles += $t.title }; foreach ($it in $st.space.items) { if ($it.kind -eq "tab") { $titles += $it.tab.title } else { foreach ($t in $it.tabs) { $titles += $t.title } } }
    "MP4-ĐỔI-NHÂN [$label] tab: $($titles -join ' | '); sống: $(-not $q.HasExited)"
    # Đóng như người dùng (đóng cửa sổ cuối) để Chromium kịp ghi cookie và hồ sơ xuống đĩa.
    Cmd '{"cmd":"close_window"}'
    Get-Process -Name Deskway -ErrorAction SilentlyContinue | Wait-Process -Timeout 25 -ErrorAction SilentlyContinue
    "  [$label] tự đóng: $($q.HasExited)"
    Get-Process -Name Deskway -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep 2
  }
  RunOnce $exe "1-nhân này, đặt cookie" { Cmd '{"cmd":"go","text":"http://127.0.0.1:8771/test-pages/cookie.html?set"}'; Start-Sleep 3; Cmd '{"cmd":"new","url":"http://127.0.0.1:8771/test-pages/article.html?k=nhan-moi"}'; Start-Sleep 3 }
  RunOnce (Join-Path $offDir "Deskway.exe") "2-chính thức, đọc lại" { Cmd '{"cmd":"new","url":"http://127.0.0.1:8771/test-pages/cookie.html"}'; Start-Sleep 4 }
  RunOnce $exe "3-quay lại nhân này" { Cmd '{"cmd":"new","url":"http://127.0.0.1:8771/test-pages/cookie.html"}'; Start-Sleep 4 }
  "MP4-ĐỔI-NHÂN hồ sơ còn: $(Test-Path (Join-Path $env:DESKWAY_PROFILE 'User Data'))"
  Stop-Process -Id $web.Id -Force -ErrorAction SilentlyContinue
}
