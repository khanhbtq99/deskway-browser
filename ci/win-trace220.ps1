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
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
}
"@
[T]::SetProcessDPIAware() | Out-Null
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

# 6. Chia màn hình: không chỉ kiểm tra trang đang chọn. Tạo 4 tài liệu HTML độc lập,
# mỗi trang tự báo số cuộn bằng tiêu đề sau sự kiện scroll; không gọi scrollTo trong bài thử.
# Bắt HWND thật theo hình học của từng ô, kích chuột/bánh xe vào giữa ô và kiểm tra đúng tab cuộn.
# Bài thử xếp lại cửa sổ ở nguyên kích thước để phát hiện giành bounds giữa BoxLayout và place_panes.
function SplitTabs($state) {
  $tabs = @($state.space.pinned)
  foreach ($it in $state.space.items) { if ($it.kind -eq "tab") { $tabs += $it.tab } else { $tabs += $it.tabs } }
  return $tabs
}
function SplitScrollY($state, $id) {
  $tab = SplitTabs $state | Where-Object { $_.id -eq $id } | Select-Object -First 1
  if ($tab.title -match '^trace-split-\d+:(\d+)$') { return [int]$Matches[1] }
  return -1
}
function SplitLocalRects($state, $mode, $n) {
  $w = [int]$state.content_size[0] - 8
  $top = [int]$state.top_inset
  $h = [int]$state.content_size[1] - $top - 8
  if ($w -le 0 -or $h -le 0) { return }
  if ($mode -eq 2 -and $n -ge 3) {
    $cw = [int][math]::Floor(($w - 8) / 2)
    $rh = [int][math]::Floor(($h - 8) / 2)
    if ($n -eq 3) {
      [pscustomobject]@{ x=0; y=$top; w=$cw; h=$h }
      [pscustomobject]@{ x=$cw+8; y=$top; w=$w-$cw-8; h=$rh }
      [pscustomobject]@{ x=$cw+8; y=$top+$rh+8; w=$w-$cw-8; h=$h-$rh-8 }
    } else {
      foreach ($i in 0..3) {
        $col = $i % 2; $row = [int][math]::Floor($i/2)
        [pscustomobject]@{ x=$col*($cw+8); y=$top+$row*($rh+8); w=$(if ($col -eq 0) {$cw} else {$w-$cw-8}); h=$(if ($row -eq 0) {$rh} else {$h-$rh-8}) }
      }
    }
    return
  }
  $len = if ($mode -eq 1) { $h } else { $w }
  $free = $len - 8*($n-1)
  $each = if ($n -eq 2) { [int][math]::Round($free/2, [MidpointRounding]::AwayFromZero) } else { [int][math]::Floor($free/$n) }
  foreach ($i in 0..($n-1)) {
    $at = $i*($each+8)
    $sz = if ($i -eq $n-1) { $len-$at } else { $each }
    if ($mode -eq 1) { [pscustomobject]@{ x=0; y=$top+$at; w=$w; h=$sz } }
    else { [pscustomobject]@{ x=$at; y=$top; w=$sz; h=$h } }
  }
}
function SplitPhysicalRects($state, $mode, $n, $single) {
  # CEF trả theo DIP, trace HWND theo pixel vật lý; máy CI dùng màn hình chính.
  $p.Refresh()
  $dpi = [T]::GetDpiForWindow($p.MainWindowHandle)
  $scale = if ($dpi) { $dpi / 96.0 } else { 1.0 }
  # Khung nội dung không đổi khi tắt tự thu thanh bên. Lấy gốc từ trang đơn trước khi
  # chia, không phụ thuộc BrowserView được lồng sâu bao nhiêu Panel trong bố cục chia.
  $ox = [int]$single.active_view[0]
  $oy = [int]$single.active_view[1] - [int]$single.top_inset
  foreach ($r in (SplitLocalRects $state $mode $n)) {
    [pscustomobject]@{ x=[int][math]::Round(($ox+$r.x)*$scale); y=[int][math]::Round(($oy+$r.y)*$scale); w=[int][math]::Round($r.w*$scale); h=[int][math]::Round($r.h*$scale) }
  }
}
function SplitHWNDs($traceText, $expected, $ids) {
  $rows = [regex]::Matches($traceText, '(?m)^\d+(?:\.\d+)?\ttree\t(0x[0-9a-f]+)\tChrome_RenderWidgetHostHWND\tparent=[^\t]+\tvisible=true\t(-?\d+),(-?\d+) (\d+)x(\d+)') |
    ForEach-Object { [pscustomobject]@{ hwnd=$_.Groups[1].Value; x=[int]$_.Groups[2].Value; y=[int]$_.Groups[3].Value; w=[int]$_.Groups[4].Value; h=[int]$_.Groups[5].Value } }
  # Khớp theo cả vị trí và kích thước (không chọn HWND lớn nhất: có nhiều trang và thanh bên).
  $result = @()
  for ($i=0; $i -lt $expected.Count; $i++) {
    $want = $expected[$i]
    $found = @($rows | Where-Object {
      [math]::Abs($_.x-$want.x) -le 3 -and [math]::Abs($_.y-$want.y) -le 3 -and
      [math]::Abs($_.w-$want.w) -le 3 -and [math]::Abs($_.h-$want.h) -le 3
    } | Sort-Object hwnd -Unique)
    if ($found.Count -ne 1) { return }
    $r = $found[0]
    $result += [pscustomobject]@{ id=$ids[$i]; hwnd=$r.hwnd; x=$r.x; y=$r.y; w=$r.w; h=$r.h }
  }
  if (@($result.hwnd | Select-Object -Unique).Count -eq $expected.Count) { return $result }
}
function SplitRectsStable($panes) {
  foreach ($r in $panes) {
    $handle = [IntPtr]([Convert]::ToInt64($r.hwnd.Substring(2),16))
    $actual = New-Object T+RECT
    if (-not [T]::IsWindowVisible($handle) -or -not [T]::GetWindowRect($handle,[ref]$actual)) { return $false }
    if ($actual.L -ne $r.x -or $actual.T -ne $r.y -or ($actual.R-$actual.L) -ne $r.w -or ($actual.B-$actual.T) -ne $r.h) { return $false }
  }
  return $true
}
function SplitWheel($r) {
  $p.Refresh(); [T]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
  [T]::SetCursorPos([int]($r.x+[math]::Floor($r.w/2)),[int]($r.y+[math]::Floor($r.h/2))) | Out-Null
  # Bấm vào ô rồi cuộn, không phụ thuộc thiết lập Windows "cuộn cửa sổ không kích hoạt".
  [T]::mouse_event(0x0002,0,0,0,[UIntPtr]::Zero)
  [T]::mouse_event(0x0004,0,0,0,[UIntPtr]::Zero)
  for ($i=0; $i -lt 3; $i++) { [T]::mouse_event(0x0800,0,0,-120,[UIntPtr]::Zero); Start-Sleep -Milliseconds 150 }
}
function SplitWheelAndCheck($label,$panes) {
  foreach ($r in $panes) {
    $before = SplitScrollY (FreshProbe) $r.id
    SplitWheel $r
    $deadline = [DateTime]::UtcNow.AddSeconds(5)
    do { $after = SplitScrollY (FreshProbe) $r.id } while ($after -le $before -and [DateTime]::UtcNow -lt $deadline)
    Check "$label tab $($r.id): bánh xe thật cuộn đúng tài liệu" ($before -ge 0 -and $after -gt $before) "$before -> $after px"
  }
}
function TestSplitLayout($mode,$n,$barTop,$allIds) {
  $label = "chia $n ô mode=$mode bar_top=$barTop"
  $ids = @($allIds[0..($n-1)])
  Cmd '{"cmd":"unsplit"}'
  Cmd (@{cmd='settings';patch=@{bar_top=$barTop;compact=$false;sidebar_icons=$false;sidebar_right=$false;split_fold=$false}} | ConvertTo-Json -Compress)
  Cmd (@{cmd='activate';tab=$ids[0]} | ConvertTo-Json -Compress)
  $wantTop = if ($barTop) { 44 } else { 8 }
  $deadline = [DateTime]::UtcNow.AddSeconds(15)
  do {
    $single = FreshProbe
    $baseReady = $single -and $single.active -eq $ids[0] -and -not $single.split -and $single.top_inset -eq $wantTop -and
      $single.active_view -and $single.content_size -and $single.active_view[2] -eq ([int]$single.content_size[0]-8) -and
      $single.active_view[3] -eq ([int]$single.content_size[1]-$wantTop-8)
    if ($baseReady) { break }
  } while ([DateTime]::UtcNow -lt $deadline)
  Check "${label}: xác định gốc khung từ trang đơn" $baseReady "$($single.active_view -join ',')"
  if (-not $baseReady) { return }
  foreach ($i in 1..($n-1)) { Cmd (@{cmd='split';tab=$ids[$i]} | ConvertTo-Json -Compress) }
  Cmd (@{cmd='split_mode';mode=$mode} | ConvertTo-Json -Compress)
  Cmd '{"cmd":"split_even"}'
  $deadline = [DateTime]::UtcNow.AddSeconds(15)
  do {
    $state = FreshProbe
    $ready = $state -and ($state.split -join ',') -eq ($ids -join ',') -and $state.splitMode -eq $mode -and $state.top_inset -eq $wantTop -and $state.active_view -and $state.content_size -and ($state.content_size -join ',') -eq ($single.content_size -join ',')
    if ($ready) { break }
  } while ([DateTime]::UtcNow -lt $deadline)
  Check "${label}: đã chia đúng số trang/thứ tự và lề" $ready "split=$($state.split -join ','); top=$($state.top_inset)"
  if (-not $ready) { return }
  $p.Refresh(); [T]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
  $expected = @(SplitPhysicalRects $state $mode $n $single)
  $known = @(Traces | ForEach-Object { $_.Name })
  Cmd '{"cmd":"trace_input_start"}'
  $deadline = [DateTime]::UtcNow.AddSeconds(10)
  $fixture = $null; $panes = @()
  do {
    $fixture = Traces | Where-Object { $_.Name -notin $known } | Sort-Object LastWriteTime | Select-Object -Last 1
    if ($fixture) {
      $traceText = Get-Content $fixture.FullName -Raw -ErrorAction SilentlyContinue
      if ($traceText) { $panes = @(SplitHWNDs $traceText $expected $ids); if ($panes.Count -eq $n) { break } }
    }
    Start-Sleep -Milliseconds 100
  } while ([DateTime]::UtcNow -lt $deadline)
  Check "${label}: đúng $n HWND trang thật ở các ô khác nhau" ($expected.Count -eq $n -and $panes.Count -eq $n) "$($panes.hwnd -join ',')"
  if ($panes.Count -eq $n) {
    $stable = SplitRectsStable $panes
    SplitWheelAndCheck "$label trước xếp lại" $panes
    foreach ($i in 1..6) {
      Cmd 'relayout'
      $state = FreshProbe
      if (-not $state -or ($state.split -join ',') -ne ($ids -join ',') -or -not (SplitRectsStable $panes)) { $stable = $false }
    }
    Check "${label}: sáu lượt xếp lại không đổi vị trí/kích thước HWND" $stable ""
    SplitWheelAndCheck "$label sau xếp lại" $panes
    Check "${label}: tất cả HWND giữ nguyên sau cuộn" (SplitRectsStable $panes) ""
  }
  Cmd '{"cmd":"trace_input_stop"}'
  if (-not $fixture) { return }
  $deadline = [DateTime]::UtcNow.AddSeconds(10)
  do {
    $traceText = Get-Content $fixture.FullName -Raw -ErrorAction SilentlyContinue
    if ($traceText -match '# dung:') { break }
    Start-Sleep -Milliseconds 100
  } while ([DateTime]::UtcNow -lt $deadline)
  Check "${label}: trace đã dừng (không bị cắt theo giới hạn)" ($traceText -match '# dung:' -and $traceText -notmatch '# dung: (du gioi han|het 3 phut)') ""
  foreach ($r in $panes) {
    $handle = [regex]::Escape($r.hwnd)
    $wheel = [regex]::Matches($traceText, "\t(?:post|send)\tWM_MOUSEWHEEL\t$handle\t").Count
    $size = [regex]::Matches($traceText, "\t(?:post|send)\tWM_SIZE\t$handle\t").Count
    Check "$label tab $($r.id): HWND nhận bánh xe cả hai lượt" ($wheel -ge 2) "$wheel dòng"
    Check "$label tab $($r.id): không WM_SIZE trong lúc cuộn/xếp lại" ($size -eq 0) "$size dòng"
  }
  $manual = [regex]::Matches($traceText, '\tapp\tdat cho trang').Count
  Check "${label}: không đặt lại bounds thủ công ở cùng cỡ cửa sổ" ($manual -eq 0) "$manual lần"
}

$splitIds = @()
Cmd '{"cmd":"unsplit"}'
foreach ($i in 1..4) {
  $path = Join-Path $work "trace-split-$i.html"
  @"
<!doctype html><meta charset="utf-8"><title>trace-split-${i}:0</title>
<style>html{scroll-behavior:auto}body{margin:0;min-height:24000px;background:repeating-linear-gradient(#eee 0 120px,#acd 120px 240px)}</style>
<h1>Pane $i</h1>
<script>addEventListener('scroll',()=>{document.title='trace-split-${i}:'+Math.round(scrollY)})</script>
"@ | Set-Content -Path $path -Encoding utf8
  Cmd (@{cmd='new';url=([Uri]::new($path)).AbsoluteUri} | ConvertTo-Json -Compress)
  $deadline = [DateTime]::UtcNow.AddSeconds(15)
  do {
    $state = FreshProbe
    if ((ActiveTitle $state) -eq "trace-split-${i}:0" -and $state.active_view) { break }
  } while ([DateTime]::UtcNow -lt $deadline)
  $ready = (ActiveTitle $state) -eq "trace-split-${i}:0" -and $state.active_view
  Check "tài liệu chia $i đã sẵn sàng" $ready ""
  if ($ready) { $splitIds += $state.active }
}
if ($splitIds.Count -eq 4 -and @($splitIds | Select-Object -Unique).Count -eq 4) {
  foreach ($barTop in @($false,$true)) {
    TestSplitLayout 1 2 $barTop $splitIds
    TestSplitLayout 2 4 $barTop $splitIds
  }
  # Lưới ba ô khác hình lưới bốn; bốn hàng là trường hợp thường rộng nhưng thấp.
  TestSplitLayout 2 3 $true $splitIds
  TestSplitLayout 1 4 $true $splitIds
} else {
  Check "đủ 4 tab riêng biệt để thử chia màn hình" $false "$($splitIds -join ',')"
}
Cmd '{"cmd":"unsplit"}'

# 7. Lịch sử vuốt ngang: tài liệu HTTP thật trong renderer, nhịp wheel pixel qua CEF.
# Không có trackpad vật lý trên runner: phần này kiểm đường nhận sự kiện trusted,
# lịch sử, vùng cuộn ngang, thao tác giả từ JS, cài đặt tắt; không tuyên bố thử phần cứng.
node ci/test-history-swipe.js
Check "vuốt ngang: các ca quyết định cử chỉ" ($LASTEXITCODE -eq 0) ""
$swipeServer = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList @("-m","http.server","8789","--bind","127.0.0.1","--directory",(Resolve-Path ci/test-pages).Path)
try {
  $swipeBase = "http://127.0.0.1:8789/swipe.html"
  function WaitSwipeTitle($want) {
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    do { $title = ActiveTitle (FreshProbe); if ($title -eq $want) { return $true } } while ([DateTime]::UtcNow -lt $deadline)
    "  (tiêu đề thực: $title, cần $want)" | Write-Host
    return $false
  }
  Cmd '{"cmd":"settings","patch":{"bar_top":false,"sidebar_right":false,"history_swipe":true}}'
  Cmd (@{cmd='new';url="$($swipeBase)?step=1"} | ConvertTo-Json -Compress)
  Check "vuốt ngang: trang 1 sẵn sàng" (WaitSwipeTitle 'swipe:1') ""
  Cmd (@{cmd='go';text="$($swipeBase)?step=2"} | ConvertTo-Json -Compress)
  Check "vuốt ngang: trang 2 sẵn sàng" (WaitSwipeTitle 'swipe:2') ""
  Cmd 'page:for(let i=0;i<12;i++)document.body.dispatchEvent(new WheelEvent("wheel",{deltaX:-25,bubbles:true}))'; Start-Sleep 1
  Check "vuốt ngang: wheel giả không lùi trang" ((ActiveTitle (FreshProbe)) -eq 'swipe:2') ""
  Cmd 'wheel-burst:400,300,0,-24,10'; Start-Sleep 1
  Check "vuốt ngang: cuộn dọc không lùi trang" ((ActiveTitle (FreshProbe)) -eq 'swipe:2') ""
  # Hai nhịp coalesced kèm nhiễu chéo mô phỏng DirectManipulation; ngưỡng cũ
  # không nhận vì ít hơn bốn nhịp và không đủ 125px. Phải thực sự lùi trang.
  Cmd 'page:sessionStorage.removeItem("dw-ci-swipe-indicator")'
  Cmd '{"cmd":"trace_input_start"}'
  Cmd 'wheel-burst:400,300,-45,8,2'
  Check "vuốt ngang: hai nhịp pixel qua CEF quay lại trang 1" (WaitSwipeTitle 'swipe:1') ""
  Cmd 'page:document.title="indicator:"+sessionStorage.getItem("dw-ci-swipe-indicator")'
  Check "vuốt ngang: DOM thực đã hiện mũi tên theo cử chỉ" (WaitSwipeTitle 'indicator:1') ""
  Cmd 'page:document.title="swipe:"+new URL(location.href).searchParams.get("step")'
  Cmd '{"cmd":"trace_input_stop"}'
  $swipeTrace = Traces | Sort-Object LastWriteTime -Descending | Select-Object -First 1
  $swipeText = if ($swipeTrace) { Get-Content $swipeTrace.FullName -Raw } else { "" }
  Check "vuốt ngang: trace renderer có tổng cử chỉ, native nhận lùi" ($swipeText -match 'swipe render reason=commit count=2 small=2' -and $swipeText -match 'swipe native back') ""
  Start-Sleep 1
  Cmd 'wheel-burst:400,300,28,0,10'
  Check "vuốt ngang: nhịp ngược lại tiến tới trang 2" (WaitSwipeTitle 'swipe:2') ""
  Start-Sleep 1
  Cmd 'wheel-burst:400,300,-28,0,10'
  Check "vuốt ngang: nhịp wheel qua CEF quay lại trang 1" (WaitSwipeTitle 'swipe:1') ""
  Start-Sleep 1
  Cmd 'wheel-burst:400,300,28,0,10'
  Check "vuốt ngang: lặp lại tiến tới trang 2" (WaitSwipeTitle 'swipe:2') ""
  Start-Sleep 1
  # Cuộn trái ở đầu một carousel: không được lùi dù nó không còn chỗ cuộn.
  Cmd 'page:scrollTo(0,0);document.getElementById("strip").scrollLeft=0'
  Cmd 'wheel-burst:80,60,-28,0,10'; Start-Sleep 1
  Check "vuốt ngang: vùng cuộn ngang không lùi trang" ((ActiveTitle (FreshProbe)) -eq 'swipe:2') ""
  Cmd 'page:document.documentElement.style.overscrollBehaviorX="contain"'
  Cmd 'wheel-burst:400,300,-28,0,10'; Start-Sleep 1
  Check "vuốt ngang: overscroll contain không lùi trang" ((ActiveTitle (FreshProbe)) -eq 'swipe:2') ""
  Cmd 'page:document.documentElement.style.overscrollBehaviorX=""'
  Cmd 'page:sessionStorage.removeItem("dw-ci-swipe-indicator")'
  Cmd '{"cmd":"settings","patch":{"history_swipe":false}}'
  Cmd 'wheel-burst:400,300,-28,0,10'; Start-Sleep 1
  Check "vuốt ngang: tắt trong Cài đặt thì không lùi" ((ActiveTitle (FreshProbe)) -eq 'swipe:2') ""
  Cmd 'page:document.title="disabled-indicator:"+sessionStorage.getItem("dw-ci-swipe-indicator")'
  Check "vuốt ngang: tắt trong Cài đặt thì không hiện mũi tên" (WaitSwipeTitle 'disabled-indicator:null') ""
  Cmd 'page:document.title="swipe:"+new URL(location.href).searchParams.get("step")'
  Cmd '{"cmd":"settings","patch":{"history_swipe":true}}'
} finally {
  if ($swipeServer -and -not $swipeServer.HasExited) { Stop-Process -Id $swipeServer.Id -Force -ErrorAction SilentlyContinue }
}
Check "bản mới: Deskway còn chạy" (@(Get-Process Deskway -ErrorAction SilentlyContinue).Count -gt 0) ""
Stop-Dw
"TRACE tổng: $script:bad sai"
if ($script:bad -gt 0) { exit 1 }
exit 0
