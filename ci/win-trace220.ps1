# Bản 0.2.220 đã đăng: làm đúng các bước gửi cho người dùng (đặt DESKWAY_TRACE_INPUT=1 trong PowerShell rồi mở
# Deskway từ chính cửa sổ đó) và xem tệp trace-input có ra trong %LOCALAPPDATA%\Deskway không, với bản cài và bản zip.
# Cũng thử cái bẫy: Deskway đang chạy sẵn thì lần mở có biến không bật ghi.
param([string]$Dir = "dist/Deskway")
$ErrorActionPreference = "Continue"
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class T {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, int d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
}
"@
$tag = "v0.2.220"
$prof = Join-Path $env:LOCALAPPDATA "Deskway"
$work = Join-Path $env:RUNNER_TEMP "trace220"; New-Item -ItemType Directory -Force $work | Out-Null
Remove-Item Env:DESKWAY_PROFILE, Env:DESKWAY_SELFTEST, Env:DESKWAY_CHROMIUM_FLAGS, Env:DESKWAY_TRACE_INPUT -ErrorAction SilentlyContinue
$script:bad = 0
function Check($name, $cond, $info) { if ($cond) { "TRACE OK   $name $info" } else { $script:bad++; "TRACE SAI  $name $info" } }
function Traces { @(Get-ChildItem $prof -Filter "trace-input-*.txt" -ErrorAction SilentlyContinue) }
function Stop-Dw { Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 3 }
function Wheel($p) {
  $p.Refresh(); [T]::SetForegroundWindow($p.MainWindowHandle) | Out-Null; [T]::SetCursorPos(900, 500) | Out-Null
  for ($i = 0; $i -lt 10; $i++) { [T]::mouse_event(0x0800, 0, 0, -120, [UIntPtr]::Zero); Start-Sleep -Milliseconds 150 }
}
function Try-One($label, $exe) {
  Stop-Dw; $n0 = (Traces).Count
  $env:DESKWAY_TRACE_INPUT = "1"; $p = Start-Process -PassThru $exe; Start-Sleep 15
  $new = @(Traces | Sort-Object LastWriteTime | Select-Object -Last 1)
  Check "$label`: có tệp ngay khi mở (chưa cuộn)" ((Traces).Count -gt $n0) "$(if ($new) { $new[0].Name })"
  Wheel $p; Start-Sleep 3
  Stop-Dw
  if ((Traces).Count -gt $n0) {
    $f = (Traces | Sort-Object LastWriteTime | Select-Object -Last 1).FullName
    $head = Get-Content $f -TotalCount 3; "  " + ($head -join " | ")
    $wheel = @(Select-String -Path $f -Pattern "WHEEL" -SimpleMatch).Count
    "  (0.2.220 ghi số bản sai ở dòng đầu, đã sửa ở bản mới)"
    Check "$label`: có ghi bước cuộn chuột" ($wheel -gt 0) "$wheel dòng"
    "  cỡ tệp: $([math]::Round((Get-Item $f).Length / 1KB)) KB"
  }
  Remove-Item Env:DESKWAY_TRACE_INPUT
}

# 1. Bản cài
$setup = Join-Path $work "setup.exe"
Invoke-WebRequest "https://github.com/khanhbtq99/deskway-releases/releases/download/$tag/Deskway-Setup.exe" -OutFile $setup
Start-Process -Wait -FilePath $setup -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"
Stop-Dw
$inst = Join-Path $env:LOCALAPPDATA "Programs\Deskway\Deskway.exe"
Check "bản cài nằm ở %LOCALAPPDATA%\Programs\Deskway" (Test-Path $inst) ""
if (Test-Path $inst) { Try-One "bản cài" $inst }

# 2. Bản zip, giải nén chỗ khác
$zip = Join-Path $work "dw.zip"
Invoke-WebRequest "https://github.com/khanhbtq99/deskway-releases/releases/download/$tag/Deskway-windows-x64.zip" -OutFile $zip
$zdir = Join-Path $work "Tải về\Deskway zip"; Expand-Archive $zip -DestinationPath $zdir -Force
$zexe = Get-ChildItem $zdir -Recurse -Filter Deskway.exe | Select-Object -First 1
if ($zexe) { Try-One "bản zip" $zexe.FullName } else { Check "zip có Deskway.exe" $false "" }

# 3. Bẫy: Deskway đang chạy sẵn (mở không có biến), rồi mở lần nữa có biến.
if (Test-Path $inst) {
  Stop-Dw; $n0 = (Traces).Count
  $p = Start-Process -PassThru $inst; Start-Sleep 12
  $env:DESKWAY_TRACE_INPUT = "1"; Start-Process $inst; Start-Sleep 8; Remove-Item Env:DESKWAY_TRACE_INPUT
  Check "đang chạy sẵn thì lần mở có biến không tạo tệp (đúng như dự đoán)" ((Traces).Count -eq $n0) "$((Traces).Count - $n0) tệp mới"
  Stop-Dw
}
# 4. Bản mới: công tắc trong Cài đặt, không cần biến, không cần mở lại. Bấm nút trên trang Cài đặt.
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$out = Join-Path $work "moi"; New-Item -ItemType Directory -Force $out | Out-Null
$env:DESKWAY_PROFILE = Join-Path $work "moi-profile"; $prof = $env:DESKWAY_PROFILE
$env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_WAIT = "1500"; $env:DESKWAY_SELFTEST_URLS = "deskway://settings"
function Cmd($line) { Add-Content -Path (Join-Path $out "cmds.jsonl") -Value $line -Encoding utf8; Start-Sleep -Milliseconds 500 }
Stop-Dw; $n0 = (Traces).Count
$p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr.txt"); Start-Sleep 18
Check "bản mới: chưa bấm thì không ghi" ((Traces).Count -eq $n0) ""
Cmd 'page:document.querySelector("[data-open=\"trace_input_start\"]").click()'; Start-Sleep 3
Check "bản mới: bấm Ghi 3 phút trong Cài đặt thì có tệp ngay" ((Traces).Count -gt $n0) "$((Traces | Select-Object -Last 1).Name)"
Cmd 'page:document.title="nut:"+[...document.querySelectorAll("[data-open^=\"trace_input\"]")].map(b=>b.dataset.open).join(",")'; Start-Sleep 2
Cmd "probe"; Start-Sleep 2
$st = Get-Content (Join-Path $out "state.json") -Raw -Encoding utf8 -ErrorAction SilentlyContinue | ConvertFrom-Json
$title = ($st.space.items | Where-Object { $_.kind -eq "tab" } | ForEach-Object { $_.tab.title } | Where-Object { $_ -like "nut:*" } | Select-Object -First 1)
"  nút trên trang Cài đặt lúc đang ghi: $title"
Wheel $p; Start-Sleep 2
# Để yên 10 giây, chuột trên trang, rồi một lượt bánh xe nữa.
Start-Sleep 10; Wheel $p; Start-Sleep 2
Cmd 'page:document.querySelector("[data-open=\"trace_input_stop\"]").click()'; Start-Sleep 2
$f = (Traces | Sort-Object LastWriteTime | Select-Object -Last 1)
if ($f) {
  $txt = Get-Content $f.FullName -Raw
  Check "bản mới: dòng đầu ghi đúng số bản và nguồn bật" ($txt -match "# Deskway 0\.2\.\d+ trace input; bat tu: cai dat") (($txt -split "`n")[0])
  Check "bản mới: có ghi bước cuộn" ($txt -match "WM_MOUSEWHEEL") "$(([regex]::Matches($txt, 'WM_MOUSEWHEEL')).Count) dòng"
  Check "bản mới: bấm Dừng thì ghi dòng dừng" ($txt -match "# dung:") ""
  # Cho việc tìm lỗi cuộn: lớp cửa sổ nhận bánh xe, và lúc để yên có gì đổi chỗ hay đổi cỡ trang không
  # (đổi cỡ cửa sổ trang làm Windows dừng cử chỉ trackpad đang chạy).
  $lines = $txt -split "`n"
  "  bánh xe theo lớp cửa sổ: " + (($lines | Where-Object { $_ -match "WM_MOUSEWHEEL" } | ForEach-Object { ($_ -split "`t")[4] } | Group-Object | ForEach-Object { "$($_.Name)=$($_.Count)" }) -join ", ")
  "  đổi cỡ/chỗ theo lớp: " + (($lines | Where-Object { $_ -match "WM_SIZE|WM_WINDOWPOSCHANGED" } | ForEach-Object { ($_ -split "`t")[4] } | Group-Object | ForEach-Object { "$($_.Name)=$($_.Count)" }) -join ", ")
  "  dòng của Deskway: " + (($lines | Where-Object { $_ -match "`tapp`t" } | ForEach-Object { ($_ -split "`t")[2] } | Group-Object | ForEach-Object { "$($_.Name)=$($_.Count)" }) -join ", ")
  $lines | Where-Object { $_ -match "^#|tree" } | Select-Object -First 30 | ForEach-Object { "  | $_" }
  $n1 = $txt.Length; Wheel $p; Start-Sleep 2
  Check "bản mới: sau khi dừng không ghi thêm" ((Get-Content $f.FullName -Raw).Length -eq $n1) ""
}
# 5. Thanh địa chỉ trên trang: CEF phải giữ cùng khung khi xếp lại và khi cuộn.
# Trace thực của người dùng từng ghi hàng nghìn WM_SIZE vì CEF và Deskway đặt hai lề khác nhau.
# Dùng chuột thật + xếp lại CEF ở cùng cỡ cửa sổ; không cần trackpad vật lý trên máy CI.
$scrollPage = Join-Path $work "scroll-layout.html"
'<!doctype html><title>trace-layout-ready</title><style>body{margin:0;min-height:6000px}</style><h1>Cuộn thử</h1>' | Set-Content -Encoding utf8 $scrollPage
function FreshProbe {
  $state = Join-Path $out "state.json"
  Remove-Item $state -ErrorAction SilentlyContinue
  Cmd "probe"
  $deadline = [DateTime]::UtcNow.AddSeconds(5)
  do {
    if (Test-Path $state) {
      try { return (Get-Content $state -Raw -Encoding utf8 -ErrorAction Stop | ConvertFrom-Json -ErrorAction Stop) } catch {}
    }
    Start-Sleep -Milliseconds 100
  } while ([DateTime]::UtcNow -lt $deadline)
  return $null
}
function ActiveTitle($state) {
  $tabs = @($state.space.pinned)
  foreach ($it in $state.space.items) { if ($it.kind -eq "tab") { $tabs += $it.tab } else { $tabs += $it.tabs } }
  return ($tabs | Where-Object { $_.id -eq $state.active } | Select-Object -First 1).title
}
function LayoutReady($state, $right) {
  if ($null -eq $state -or $state.top_inset -ne 44 -or -not $state.active_view_local -or -not $state.content_size) { return $false }
  $top = $state.pops | Where-Object { $_.name -eq "dw-top" -and $_.shown -and $_.visible } | Select-Object -First 1
  $x = if ($right) { 8 } else { 0 }
  $want = @($x,44,([int]$state.content_size[0]-8),([int]$state.content_size[1]-52))
  return ($null -ne $top -and ($state.active_view_local -join ',') -eq ($want -join ','))
}
function WheelOnPage($state) {
  $r = $state.active_view
  $p.Refresh(); [T]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
  [T]::SetCursorPos(([int]($r[0]+$r[2]/2)),([int]($r[1]+$r[3]/2))) | Out-Null
  for ($i = 0; $i -lt 10; $i++) {
    [T]::mouse_event(0x0800,0,0,-120,[UIntPtr]::Zero)
    Start-Sleep -Milliseconds 150
  }
}
Cmd '{"cmd":"settings","patch":{"bar_top":true,"compact":false,"sidebar_icons":false,"sidebar_right":false}}'
Cmd (@{cmd='new';url=([Uri]::new($scrollPage)).AbsoluteUri} | ConvertTo-Json -Compress)
$deadline = [DateTime]::UtcNow.AddSeconds(25)
do {
  $st = FreshProbe
  if ((ActiveTitle $st) -eq 'trace-layout-ready' -and (LayoutReady $st $false)) { break }
} while ([DateTime]::UtcNow -lt $deadline)
$ready = ((ActiveTitle $st) -eq 'trace-layout-ready' -and (LayoutReady $st $false))
Check "thanh địa chỉ trên trang: đúng lề 44 và trang đã sẵn sàng" $ready "khung=$($st.active_view_local -join ',')"
if ($ready) {
  $known = @(Traces | ForEach-Object { $_.Name })
  Cmd '{"cmd":"trace_input_start"}'
  $deadline = [DateTime]::UtcNow.AddSeconds(10)
  do {
    $fixture = Traces | Where-Object { $_.Name -notin $known } | Sort-Object LastWriteTime | Select-Object -Last 1
    if ($fixture) { break }
    Start-Sleep -Milliseconds 100
  } while ([DateTime]::UtcNow -lt $deadline)
  Check "thanh địa chỉ trên trang: có trace mới" ($null -ne $fixture) ""
  if ($fixture) {
    $stable = $true; $before = $st.active_view_local -join ','
    WheelOnPage $st
    foreach ($i in 1..6) {
      Cmd "relayout"
      $st = FreshProbe
      if (-not (LayoutReady $st $false) -or ($st.active_view_local -join ',') -ne $before) { $stable = $false }
    }
    Check "xếp lại CEF sáu lần vẫn giữ nguyên khung" $stable "$before -> $($st.active_view_local -join ',')"
    if ($st -and $st.active_view) { WheelOnPage $st }
    Cmd 'page:document.title="trace-scroll:"+Math.round(scrollY)'
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    do { $st = FreshProbe; $title = ActiveTitle $st } while ($title -notmatch '^trace-scroll:\d+$' -and [DateTime]::UtcNow -lt $deadline)
    Check "bánh xe thật cuộn được trang" ($title -match '^trace-scroll:[1-9]\d*$') "$title"
    Cmd '{"cmd":"trace_input_stop"}'
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    do { $traceTxt = Get-Content $fixture.FullName -Raw -ErrorAction SilentlyContinue; if ($traceTxt -match '# dung:') { break }; Start-Sleep -Milliseconds 100 } while ([DateTime]::UtcNow -lt $deadline)
    Check "trace bố cục đã dừng" ($traceTxt -match '# dung:') ""
    $windows = [regex]::Matches($traceTxt, '(?m)^\d+(?:\.\d+)?\ttree\t(0x[0-9a-f]+)\tChrome_RenderWidgetHostHWND\tparent=[^\t]+\tvisible=true\t-?\d+,-?\d+ (\d+)x(\d+)')
    $page = $windows | Sort-Object { [int64]$_.Groups[2].Value * [int64]$_.Groups[3].Value } -Descending | Select-Object -First 1
    Check "trace nhận ra HWND của trang" ($null -ne $page) ""
    if ($page) {
      $hwnd = [regex]::Escape($page.Groups[1].Value)
      $wheels = [regex]::Matches($traceTxt, "\t(?:post|send)\tWM_MOUSEWHEEL\t$hwnd\t").Count
      $sizes = [regex]::Matches($traceTxt, "\t(?:post|send)\tWM_SIZE\t$hwnd\t").Count
      Check "trace HWND trang có bánh xe thật" ($wheels -gt 0) "$wheels dòng"
      Check "trace HWND trang không đổi kích thước khi cuộn và xếp lại" ($sizes -eq 0) "$sizes WM_SIZE"
    }
    $manual = [regex]::Matches($traceTxt, '\tapp\tdat cho trang').Count
    Check "không còn ép khung trang bằng tay khi chỉ mở một trang" ($manual -eq 0) "$manual lần"
  }
}
# Đổi phía thanh bên phải cập nhật đúng lề, không làm mất thanh địa chỉ.
Cmd '{"cmd":"settings","patch":{"sidebar_right":true}}'
$deadline = [DateTime]::UtcNow.AddSeconds(20)
do { $st = FreshProbe; if (LayoutReady $st $true) { break } } while ([DateTime]::UtcNow -lt $deadline)
Check "thanh địa chỉ trên trang: thanh bên phải đúng lề" (LayoutReady $st $true) "khung=$($st.active_view_local -join ',')"

Check "bản mới: Deskway còn chạy" (@(Get-Process Deskway -ErrorAction SilentlyContinue).Count -gt 0) ""
Stop-Dw
"TRACE tổng: $script:bad sai"
if ($script:bad -gt 0) { exit 1 }
exit 0
