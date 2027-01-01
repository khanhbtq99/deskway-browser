# Bài thử cho các lỗi trong báo cáo 0.2.260, bấm bằng chuột và phím thật: tab riêng tư trong gợi ý, nút Lùi ở tab con,
# đổi phím xem nhanh khi trang đã mở, liên kết từ tab ghim, thoát ẩn phần tử bằng Esc, tìm trong trang, nút X của bảng
# trong thanh bên và kéo rộng thanh bên rồi nhả chuột trên trang.
param([string]$Dir = "dist/Deskway")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class Q {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, int d, UIntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte sc, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool r);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  public struct RECT { public int L, T, R, B; }
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint cmd);
  // Chỉ metadata HWND của app thử và hộp thoại Windows; không lấy nội dung hay tiêu đề.
  public static string[] DialogWindows(uint[] pids) {
    var l = new List<string>();
    EnumWindows((h, x) => {
      uint pid; GetWindowThreadProcessId(h, out pid);
      var sb = new StringBuilder(64); GetClassName(h, sb, 64);
      if (Array.IndexOf(pids, pid) < 0 && sb.ToString() != "#32770") return true;
      IntPtr owner = GetWindow(h, 4); // GW_OWNER
      uint opid = 0; if (owner != IntPtr.Zero) GetWindowThreadProcessId(owner, out opid);
      RECT r; GetWindowRect(h, out r);
      l.Add(sb.ToString() + " hwnd=" + h + " pid=" + pid + " owner=" + owner + " ownerPid=" + opid + " visible=" + IsWindowVisible(h) + " enabled=" + IsWindowEnabled(h) + " size=" + (r.R-r.L) + "x" + (r.B-r.T));
      return true;
    }, IntPtr.Zero);
    return l.ToArray();
  }
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  // Hộp thoại của Windows (Lưu thành, Chọn thư mục) đang hiện, của một trong các tiến trình đã cho.
  public static IntPtr FindDialog(uint[] pids) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => {
      if (!IsWindowVisible(h)) return true;
      uint pid; GetWindowThreadProcessId(h, out pid);
      if (Array.IndexOf(pids, pid) < 0) return true;
      var sb = new StringBuilder(64); GetClassName(h, sb, 64);
      if (sb.ToString() == "#32770") { found = h; return false; }
      return true;
    }, IntPtr.Zero);
    return found;
  }
  // Mọi cửa sổ đang hiện của các tiến trình (lớp và cỡ), để xem khi không thấy hộp thoại.
  public static string[] Windows(uint[] pids) {
    var l = new List<string>();
    EnumWindows((h, x) => {
      if (!IsWindowVisible(h)) return true;
      uint pid; GetWindowThreadProcessId(h, out pid);
      if (Array.IndexOf(pids, pid) < 0) return true;
      var sb = new StringBuilder(64); GetClassName(h, sb, 64);
      RECT r; GetWindowRect(h, out r);
      l.Add(sb.ToString() + " " + (r.R - r.L) + "x" + (r.B - r.T));
      return true;
    }, IntPtr.Zero);
    return l.ToArray();
  }
  // Các cửa sổ chính (lớp của CEF Views) của Deskway đang hiện.
  public static IntPtr[] TopWindows(uint[] pids) {
    var l = new List<IntPtr>();
    EnumWindows((h, x) => {
      if (!IsWindowVisible(h)) return true;
      uint pid; GetWindowThreadProcessId(h, out pid);
      if (Array.IndexOf(pids, pid) < 0) return true;
      var sb = new StringBuilder(64); GetClassName(h, sb, 64);
      RECT r; GetWindowRect(h, out r);
      if (sb.ToString() != "#32770" && r.R - r.L > 400 && r.B - r.T > 300) l.Add(h);
      return true;
    }, IntPtr.Zero);
    return l.ToArray();
  }
}
"@
[Q]::SetProcessDPIAware() | Out-Null
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { "Không đổi được độ phân giải: $_" }
Start-Sleep 2
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$www = (Resolve-Path ci/test-pages).Path
$server = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList @("-m", "http.server", "8794", "--bind", "127.0.0.1", "--directory", $www)
$base = "http://127.0.0.1:8794"
$scale = 1.0
$script:ok = 0; $script:bad = 0
function Check($name, $cond, $info) { if ($cond) { $script:ok++; "DOT7 OK   $name $info" } else { $script:bad++; "DOT7 SAI  $name $info" } }
function Cmd($line) { Add-Content -Path (Join-Path $out "cmds.jsonl") -Value $line -Encoding utf8; Start-Sleep -Milliseconds 450 }
function Probe {
  $f = Join-Path $out "state.json"; Remove-Item $f -ErrorAction SilentlyContinue; Cmd "probe"
  for ($i = 0; $i -lt 40 -and -not (Test-Path $f); $i++) { Start-Sleep -Milliseconds 100 }
  Start-Sleep -Milliseconds 100; Get-Content $f -Raw -Encoding utf8 -ErrorAction SilentlyContinue | ConvertFrom-Json
}
function Pids { [uint32[]]@(Get-Process Deskway -ErrorAction SilentlyContinue | ForEach-Object { [uint32]$_.Id }) }
function Alive { @(Get-Process Deskway -ErrorAction SilentlyContinue).Count -gt 0 }
function Down { [Q]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero) }
function Up { [Q]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
function Pt($x, $y) { $r = New-Object Q+RECT; [Q]::GetWindowRect($h, [ref]$r) | Out-Null; , @([int]($r.L + $x * $scale), [int]($r.T + $y * $scale)) }
function MoveTo($x, $y) { $p2 = Pt $x $y; [Q]::SetCursorPos($p2[0] - 6, $p2[1]) | Out-Null; Start-Sleep -Milliseconds 60; [Q]::SetCursorPos($p2[0], $p2[1]) | Out-Null; Start-Sleep -Milliseconds 400 }
function ClickAt($x, $y) { MoveTo $x $y; Down; Start-Sleep -Milliseconds 60; Up; Start-Sleep -Milliseconds 700 }
function Park { MoveTo 120 400 }
function Key($vk, [switch]$ctrl, [switch]$shift, [switch]$NoWait) {
  if ($ctrl) { [Q]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero) }; if ($shift) { [Q]::keybd_event(0x10, 0, 0, [UIntPtr]::Zero) }
  [Q]::keybd_event($vk, 0, 0, [UIntPtr]::Zero); [Q]::keybd_event($vk, 0, 2, [UIntPtr]::Zero)
  if ($shift) { [Q]::keybd_event(0x10, 0, 2, [UIntPtr]::Zero) }; if ($ctrl) { [Q]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero) }; if (-not $NoWait) { Start-Sleep -Milliseconds 700 }
}
function Tabs($st) { $l = @(); foreach ($it in $st.space.items) { if ($it.kind -eq "tab") { $l += $it.tab } else { foreach ($t in $it.tabs) { $l += $t } } }; $l }
function IdOf($st, $like) { (Tabs $st | Where-Object { $_.url -like $like } | Select-Object -First 1).id }
function Note($win, $key, $js) {
  Cmd ('uiw:' + $win + ':send({cmd:"test_note",key:"' + $key + '",value:""})')
  Cmd ('uiw:' + $win + ':(()=>{let v;try{v=String(' + $js + ')}catch(e){v="err "+e}send({cmd:"test_note",key:"' + $key + '",value:v})})()')
  (Probe).test_notes.$key
}
function PageClick { $st = Probe; $a = $st.active_view; $r = New-Object Q+RECT; [Q]::GetWindowRect($h, [ref]$r) | Out-Null
  $x = [int]($r.L + ($a[0] + $a[2] * 0.5) * $scale); $y = [int]($r.T + ($a[1] + $a[3] * 0.7) * $scale)
  [Q]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 200; Down; Start-Sleep -Milliseconds 60; Up; Start-Sleep 1 }
function RamMb { [math]::Round((Get-Process Deskway -ErrorAction SilentlyContinue | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB) }
function CpuMs { (Get-Process Deskway -ErrorAction SilentlyContinue | ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum }
function Launch($urls) {
  $env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_WAIT = "1800"; $env:DESKWAY_SELFTEST_URLS = $urls
  Remove-Item (Join-Path $out "cmds.jsonl") -ErrorAction SilentlyContinue
  $script:p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr-$(Get-Random).txt")
  Start-Sleep 18; $script:p.Refresh(); $script:h = $script:p.MainWindowHandle
  [Q]::ShowWindow($script:h, 1) | Out-Null
  [Q]::MoveWindow($script:h, 20, 20, 1500, 860, $true) | Out-Null
  [Q]::SetForegroundWindow($script:h) | Out-Null; Start-Sleep 2
}
function Kill-Dw { Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 3 }
function Split2($a, $b) { Cmd ('{"cmd":"unsplit"}'); Cmd ('{"cmd":"activate","tab":' + $a + '}'); Cmd ('{"cmd":"split","tab":' + $b + '}'); Start-Sleep 2; [Q]::SetForegroundWindow($h) | Out-Null; Park; Start-Sleep 1 }
# Đưa chuột lên dải trên cùng của trang thứ i, đợi cụm nút hiện, trả về cụm nút.
function HoverPane($i) {
  $st = Probe; $tg = @($st.test.pane.targets)
  if ($tg.Count -le $i) { return $null }
  $a = $tg[$i].at; if (-not $a) { return $null }; MoveTo ($a[0] + $a[2] / 2) ($a[1] + $a[3] / 2); Start-Sleep -Milliseconds 400
  $st = Probe; if ($st.test.pane.bar -and $st.test.pane.bar.tab -eq $tg[$i].tab) { return $st.test.pane.bar }; $null
}
function ClickButton($bar, $n) { $b = @($bar.buttons)[$n]; if (-not $b) { "  (không có nút $n)"; return }; ClickAt ($b[0] + $b[2] / 2) ($b[1] + $b[3] / 2); Start-Sleep 1 }


. (Join-Path $PSScriptRoot "win-card-click.ps1")
function Alt($down) { [Q]::keybd_event(0x12, 0, $(if ($down) { 0 } else { 2 }), [UIntPtr]::Zero) }
function CtrlKey($down) { [Q]::keybd_event(0x11, 0, $(if ($down) { 0 } else { 2 }), [UIntPtr]::Zero) }
# Bấm chuột thật vào một phần tử của thanh bên (hay cửa sổ con của nó) theo bộ chọn CSS.
function ClickSide($sel) {
  $pt = Get-DwCardButtonPoint $sel
  if (-not $pt) { "  (không thấy $sel)"; return $false }
  [Q]::SetCursorPos($pt[0], $pt[1]) | Out-Null; Start-Sleep -Milliseconds 300; Down; Start-Sleep -Milliseconds 60; Up; Start-Sleep 1
  return $true
}
function PageTitle($tab) { (Tabs (Probe) | Where-Object { $_.id -eq $tab } | Select-Object -First 1).title }

$out = Join-Path $env:RUNNER_TEMP "dot7"; New-Item -ItemType Directory -Force $out | Out-Null
Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue

# ================= 1. Tab riêng tư không hiện trong gợi ý của không gian thường =================
"===== riêng tư ====="
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "dot7-profile-a"
Launch "$base/chu.html?thuong"
$st = Probe; $normal = $st.space.id
Cmd '{"cmd":"space_private"}'; Start-Sleep 3
Cmd ('{"cmd":"new","url":"' + $base + '/chu.html?bimat"}'); Start-Sleep 3
$st = Probe; $priv = $st.space.id
Check "đã mở tab trong không gian riêng tư" ($priv -ne $normal -and (IdOf $st "*chu.html?bimat")) "không gian $priv"
function SugText($q) {
  [Q]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
  Key 0x4C -ctrl; Start-Sleep 1
  [System.Windows.Forms.SendKeys]::SendWait($q); Start-Sleep 2.5
  $n = Note 0 "sg" 'sugItems.map(s=>s.type+":"+(s.url||"")).join(" | ")'
  Key 0x1B; Key 0x1B
  $n
}
$inPriv = SugText "bimat"
Check "trong chính không gian riêng tư thì thấy tab đó" ($inPriv -match "chu\.html\?bimat") "$inPriv"
Cmd ('{"cmd":"space_switch","space":' + $normal + '}'); Start-Sleep 2
$inNormal = SugText "bimat"
Check "không gian thường không gợi ý tab riêng tư" ($inNormal -notmatch "chu\.html\?bimat") "$inNormal"
Kill-Dw

# ================= 2. Nút Lùi ở tab con, phím xem nhanh, liên kết từ tab ghim =================
"===== nút Lùi, xem nhanh, tab ghim ====="
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "dot7-profile-b"
Launch "$base/dot7-me.html"
$st = Probe; $me = IdOf $st "*dot7-me.html"; $n0 = @(Tabs $st).Count
CtrlKey $true; PageClick; CtrlKey $false; Start-Sleep 2
$st = Probe; $con = IdOf $st "*chu.html?con"
Check "Ctrl+bấm mở tab con" ($con -and @(Tabs $st).Count -eq $n0 + 1) "$(@(Tabs $st).Count) tab"
if ($con) {
  Cmd ('{"cmd":"activate","tab":' + $con + '}'); Start-Sleep 2
  $bk = Note 0 "bk" '$("#btn-back").disabled+"|"+S.canBack'
  Check "tab con chưa có trang trước: nút Lùi vẫn sáng (Lùi sẽ đóng tab)" ($bk -eq "false|true") "$bk"
  [Q]::SetForegroundWindow($h) | Out-Null
  $hit = ClickSide "#btn-back"
  $st = Probe
  Check "bấm nút Lùi bằng chuột: đóng tab con, về tab mẹ" ($hit -and -not (IdOf $st "*chu.html?con") -and "$($st.active)" -eq "$me") "đang xem $($st.active), còn $(@(Tabs $st).Count) tab"
}
# Đổi phím xem nhanh khi trang đã mở sẵn: Alt+bấm phải mở xem nhanh ngay, không tải trang về.
foreach ($k in @("alt", "ctrl")) {
  Cmd ('{"cmd":"settings","patch":{"glance_key":"' + $k + '"}}'); Start-Sleep 1.5
  Cmd ('{"cmd":"activate","tab":' + $me + '}'); Start-Sleep 1
  $n1 = @(Tabs (Probe)).Count
  [Q]::SetForegroundWindow($h) | Out-Null
  if ($k -eq "alt") { Alt $true } else { CtrlKey $true }
  PageClick
  if ($k -eq "alt") { Alt $false } else { CtrlKey $false }
  Start-Sleep 2; $st = Probe
  Check "phím xem nhanh $k đặt khi trang đã mở: $k+bấm mở xem nhanh" ([bool]$st.peek_open) "peek=$($st.peek_open)"
  Check "$k+bấm không mở tab mới" (@(Tabs $st).Count -eq $n1) "$n1 -> $(@(Tabs $st).Count)"
  Cmd '{"cmd":"peek_close"}'; Start-Sleep 1.5
}
Cmd '{"cmd":"settings","patch":{"glance_key":"shift"}}'; Start-Sleep 1
# Tab ghim: bấm liên kết sang trang web khác (không mở tab mới) thì mở bằng xem nhanh, tab ghim giữ nguyên trang.
Cmd ('{"cmd":"new","url":"' + $base + '/dot7-far.html"}'); Start-Sleep 3
$st = Probe; $far = IdOf $st "*dot7-far.html"
Cmd ('{"cmd":"pin","tab":' + $far + ',"on":true}'); Start-Sleep 1.5
Cmd ('{"cmd":"activate","tab":' + $far + '}'); Start-Sleep 1.5
[Q]::SetForegroundWindow($h) | Out-Null; PageClick; Start-Sleep 2.5
$st = Probe
$farUrl = ($st.space.pinned | Where-Object { $_.id -eq $far } | Select-Object -First 1).url
Check "tab ghim: liên kết sang trang web khác mở bằng xem nhanh" ([bool]$st.peek_open) "peek=$($st.peek_open)"
Check "tab ghim giữ nguyên trang của nó" ($farUrl -like "*dot7-far.html") "$farUrl"
Cmd '{"cmd":"peek_close"}'; Start-Sleep 1
Check "Deskway còn chạy sau phần xem nhanh" (Alive) ""
Kill-Dw

# ================= 3. Ẩn phần tử, tìm trong trang, nút X của bảng, kéo rộng thanh bên =================
"===== ẩn phần tử, tìm trong trang, bảng, kéo thanh bên ====="
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "dot7-profile-c"
Launch "$base/dot7-long.html"
$st = Probe; $long = IdOf $st "*dot7-long.html"
Cmd ('{"cmd":"zap","tab":' + $long + '}'); Start-Sleep 1.5
[Q]::SetForegroundWindow($h) | Out-Null; Key 0x1B; Start-Sleep 1
$toast = Note 0 "ts" '$("#toast").textContent'
Check "Esc khi chưa chọn phần tử: báo không ẩn gì" ($toast -match "Không ẩn phần tử nào") "$toast"
Cmd 'page:document.title="sy:"+Math.round(scrollY)'; Start-Sleep 0.5
[Q]::SetForegroundWindow($h) | Out-Null
Key 0x46 -ctrl; Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("dich den cuoi trang"); Start-Sleep 2
$c1 = Note 0 "fc" '$("#shield").textContent+"|"+!$("#findctl").hidden'
Check "tìm: chưa chọn thì hiện số kết quả, có nút" ($c1 -eq "1 kết quả|true") "$c1"
Key 0x0D; Start-Sleep 2
$c2 = Note 0 "fc" '$("#shield").textContent'
Cmd 'page:document.title="sy:"+Math.round(scrollY)'; Start-Sleep 0.7
$sy = PageTitle $long
Check "tìm: Enter tới kết quả 1/1" ($c2 -eq "1/1") "$c2"
Check "tìm: trang cuộn tới kết quả ở cuối trang" ($sy -match "^sy:(\d+)$" -and [int]$Matches[1] -gt 3000) "$sy"
Key 0x1B; Start-Sleep 1
Cmd 'page:scrollTo(0,0)'; Start-Sleep 0.5
[Q]::SetForegroundWindow($h) | Out-Null
Key 0x46 -ctrl; Start-Sleep 2
$c3 = Note 0 "fc" '$("#bar-input").value+"|"+$("#shield").textContent'
Check "tìm: mở lại thì còn từ cũ và đủ vị trí/tổng" ($c3 -eq "dich den cuoi trang|1/1") "$c3"
$hit = ClickSide '[data-find="close"]'
$c4 = Note 0 "fc" 'String(barMode)+"|"+$("#findctl").hidden'
Check "tìm: nút Đóng bằng chuột đóng ô tìm" ($hit -and $c4 -eq "null|true") "$c4"
# Bảng trong thanh bên: nút X nằm đúng chỗ hàng trên (vùng kéo cửa sổ), bấm chuột phải đóng được.
Cmd 'ui:(()=>{panelMode="downloads";$("#panel").hidden=false;renderDownloads()})()'; Start-Sleep 1
$hit = ClickSide '#panel [data-act="settings-close"]'
$pv = Note 0 "pv" '$("#panel").hidden'
Check "bảng trong thanh bên: bấm X bằng chuột là đóng" ($hit -and $pv -eq "true") "$pv"
# Kéo mép thanh bên rồi nhả chuột trên trang, sau đó rê chuột lại thanh bên: độ rộng không đổi theo chuột nữa.
$w0 = [int](Note 0 "iw" 'innerWidth')
$pt = Get-DwCardButtonPoint '#resizer'
if ($pt) {
  [Q]::SetCursorPos($pt[0], $pt[1]) | Out-Null; Start-Sleep 0.4; Down
  foreach ($d in 10, 30, 60, 90, 120, 150) { [Q]::SetCursorPos($pt[0] + $d, $pt[1]) | Out-Null; Start-Sleep -Milliseconds 120 }
  Start-Sleep 0.4; Up; Start-Sleep 0.8
  foreach ($d in 120, 60, 0, -60, -120) { [Q]::SetCursorPos($pt[0] + $d, $pt[1] + 40) | Out-Null; Start-Sleep -Milliseconds 150 }
  Start-Sleep 1.5
  $w1 = [int](Note 0 "iw" 'innerWidth'); $saved = [int](Probe).settings.sidebar_width
  Check "kéo rộng thanh bên được" ($w1 -gt $w0 + 60) "$w0 -> $w1"
  Check "nhả chuột ngoài thanh bên: độ rộng thật khớp số đã lưu, không chạy theo chuột" ([math]::Abs($w1 - $saved) -le 4) "thật $w1, đã lưu $saved"
  Cmd '{"cmd":"settings","patch":{"sidebar_width":264}}'; Start-Sleep 1.5
  $w2 = [int](Note 0 "iw" 'innerWidth')
  Check "về mặc định: thanh bên về 264" ([math]::Abs($w2 - 264) -le 4) "$w2"
} else { Check "tìm thấy mép kéo thanh bên" $false "" }
Check "Deskway còn chạy" (Alive) ""
Kill-Dw

# ================= 4. Cài đặt: trùng phím tắt, Huỷ hay Esc rồi Esc lần nữa là thôi bắt phím =================
"===== Cài đặt: phím tắt trùng ====="
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "dot7-profile-d"
Launch "deskway://settings"
function PT($js) {
  # Trang Cài đặt tự gửi ghi chú thử qua đúng cầu nối của nó, không qua tiêu đề tab.
  Cmd 'page:deskway.send(JSON.stringify({cmd:"test_note",key:"pt",value:""}))'
  Cmd ('page:(()=>{let v;try{v=String(' + $js + ')}catch(e){v="err "+e}deskway.send(JSON.stringify({cmd:"test_note",key:"pt",value:v}))})()'); Start-Sleep 0.6
  $v = "$((Probe).test_notes.pt)"; if ($v -eq "") { return $null }; $v
}
function PageAt($js) {
  $r0 = PT $js; if (-not $r0) { return $null }
  # active_view đã là toạ độ màn hình (DIP), không cộng thêm vị trí cửa sổ.
  $a = $r0 | ConvertFrom-Json; $av = (Probe).active_view
  , @([int](($av[0] + $a[0]) * $scale), [int](($av[1] + $a[1]) * $scale))
}
function ClickPage($js) {
  $pt = PageAt $js; if (-not $pt) { return $false }
  [Q]::SetCursorPos($pt[0], $pt[1]) | Out-Null; Start-Sleep -Milliseconds 300; Down; Start-Sleep -Milliseconds 60; Up; Start-Sleep 1; $true
}
# Như báo cáo: đổi phím "Tab mới" sang Ctrl+L, trùng với "Thanh lệnh". Ctrl+T là phím Deskway tự giữ nên không dùng để thử.
$btn = '(()=>{const b=document.querySelector("[data-key=new_tab]");b.scrollIntoView({block:"center"});const r=b.getBoundingClientRect();return JSON.stringify([r.x+r.width/2,r.y+r.height/2])})()'
$state = '(()=>{const b=document.querySelector("[data-key=new_tab]");return document.getElementById("key-conflict").open+"|"+b.textContent})()'
# Phím kèm mã quét như bàn phím thật: trang Cài đặt đọc e.code, mã quét 0 thì trang không biết phím nào.
function KeySc($vk, $sc, [switch]$ctrl) {
  if ($ctrl) { [Q]::keybd_event(0x11, 0x1D, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40 }
  [Q]::keybd_event($vk, $sc, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [Q]::keybd_event($vk, $sc, 2, [UIntPtr]::Zero)
  if ($ctrl) { Start-Sleep -Milliseconds 40; [Q]::keybd_event(0x11, 0x1D, 2, [UIntPtr]::Zero) }
  Start-Sleep -Milliseconds 700
}
function NTabs { @(Tabs (Probe)).Count }
foreach ($way in @("nút Huỷ", "Esc")) {
  [Q]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
  $hit = ClickPage $btn; $s1 = PT $state
  if ($s1 -like "*|Đổi") { $hit = ClickPage $btn; $s1 = PT $state }
  Check "$way : bấm Đổi là bắt phím" ($hit -and $s1 -like "false|*" -and $s1 -notlike "*|Đổi") "$s1"
  KeySc 0x4C 0x26 -ctrl; Start-Sleep 1.2
  $s2 = PT $state
  Check "$way : Ctrl+L trùng với Thanh lệnh thì hiện hộp hỏi" ($s2 -like "true|*") "$s2"
  if ($way -eq "Esc" -or $s2 -notlike "true|*") { KeySc 0x1B 0x01 } else { ClickPage '(()=>{const r=document.getElementById("key-conflict-cancel").getBoundingClientRect();return JSON.stringify([r.x+r.width/2,r.y+r.height/2])})()' | Out-Null }
  Start-Sleep 1
  $s3 = PT $state
  Check "$way : huỷ thì đóng hộp, vẫn đang bắt phím" ($s3 -like "false|*" -and $s3 -notlike "*|Đổi") "$s3"
  KeySc 0x1B 0x01; Start-Sleep 1
  $s4 = PT $state
  Check "$way : Esc lần nữa là thôi bắt phím" ($s4 -eq "false|Đổi") "$s4"
  $keys = (Probe).settings.keys
  Check "$way : phím tắt không đổi" (-not $keys.focus_bar -and -not $keys.new_tab) "$($keys | ConvertTo-Json -Compress)"
  # Ctrl+T của Deskway mở ô lệnh ở chế độ tab mới (gõ rồi mới thành tab), không mở tab trống ngay.
  KeySc 0x54 0x14 -ctrl; Start-Sleep 1.2
  $bm = Note 0 "bm" 'String(barMode)'
  Check "$way : thôi bắt phím thì Ctrl+T lại mở ô tab mới" ($bm -eq "new") "$bm"
  KeySc 0x1B 0x01; Start-Sleep 0.8
  $sid = (Tabs (Probe) | Where-Object { $_.url -like 'deskway://settings*' } | Select-Object -First 1).id
  Cmd ('{"cmd":"activate","tab":' + $sid + '}'); Start-Sleep 1.5
}
Check "Deskway còn chạy sau phần Cài đặt" (Alive) ""
Kill-Dw

# ================= 5. Trang quản lý mật khẩu, dữ liệu giả: thêm, xem danh sách, xem mật khẩu không có Hello, xoá =================
"===== trang mật khẩu ====="
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "dot7-profile-e"
$secret = "fixture-dot7-" + [guid]::NewGuid().ToString("N")
Launch "deskway://settings"
[Q]::SetForegroundWindow($h) | Out-Null; Start-Sleep 1
Cmd 'page:location.hash="password-manager"'; Start-Sleep 2
function PW($js) { PT ('(()=>{try{return ' + $js + '}catch(e){return "err "+e}})()') }
Check "mở trang quản lý mật khẩu" ((PW 'document.body.classList.contains("pw-open")+"|"+!!document.querySelector("[data-pwm=add]")') -eq "true|true") ""
Cmd 'page:document.querySelector("[data-pwm=add]").click()'; Start-Sleep 1
Cmd ('page:(()=>{document.getElementById("pw-website").value="https://dot7.example.test/login";document.getElementById("pw-user").value="test-dot7";document.getElementById("pw-entry").value="' + $secret + '";document.getElementById("pw-form").requestSubmit()})()'); Start-Sleep 2.5
$n1 = PW '(document.querySelector(".pw-notice")||{}).textContent'
"  thông báo sau khi thêm: $n1"
Cmd 'page:location.hash="passwords"'; Start-Sleep 1; Cmd 'page:location.hash="password-manager"'; Start-Sleep 2
$list = PW 'document.getElementById("pw-manager").textContent'
Check "thêm tài khoản giả: danh sách có trang" ($list -match "dot7\.example\.test") ""
Check "danh sách không có mật khẩu" ($list -notmatch [regex]::Escape($secret)) ""
Cmd 'page:document.querySelector("[data-pw-site]").click()'; Start-Sleep 1
Cmd 'page:document.querySelector("[data-pw-account]").click()'; Start-Sleep 1
Cmd 'page:document.querySelector("[data-pwm=reveal]").click()'; Start-Sleep 6
$fg = [Q]::GetForegroundWindow(); "  cửa sổ đang trước sau khi bấm Xem: $(if ($fg -eq $h) { 'Deskway' } else { 'cửa sổ khác ' + $fg })"
# Nếu Windows tự mở hộp xác nhận thì bấm Esc để huỷ, như người dùng bấm Huỷ.
if ($fg -ne $h) { Key 0x1B; Start-Sleep 2; [Q]::SetForegroundWindow($h) | Out-Null; Start-Sleep 1 }
$after = $null
for ($i = 0; $i -lt 3 -and -not $after; $i++) { $after = PW 'document.querySelector("[data-pw-secret]")?.dataset.revealed'; if (-not $after) { "  (chưa đọc được trang, Probe có trả lời: $([bool](Probe)))"; Start-Sleep 2 } }
$inPage = PW ('document.documentElement.outerHTML.indexOf("' + $secret + '")>=0')
$note = PW '(document.querySelector(".pw-notice")||{}).textContent'
$after = "$after|$inPage|$note"
"  sau khi bấm Xem (máy thử không có Windows Hello): $after"
Check "không có Windows Hello thì không hiện mật khẩu" ($after -like "false|false|*") "$after"
Cmd 'page:document.querySelector("[data-pwm=copy]")&&document.querySelector("[data-pwm=copy]").click()'; Start-Sleep 5
$clip = Get-Clipboard -Raw -ErrorAction SilentlyContinue
Check "không có Windows Hello thì không chép mật khẩu" ("$clip" -notmatch [regex]::Escape($secret)) ""
# Bí mật không được nằm ở dạng chữ trong bất kỳ tệp nào của hồ sơ hay nhật ký.
$leak = @()
foreach ($dir in @($env:DESKWAY_PROFILE, $out)) {
  Get-ChildItem $dir -Recurse -File -ErrorAction SilentlyContinue | Where-Object { $_.Length -lt 50MB -and $_.Name -ne "cmds.jsonl" } | ForEach-Object {
    $b = $null
    try { $fs = [IO.File]::Open($_.FullName, 'Open', 'Read', 'ReadWrite'); $ms = New-Object IO.MemoryStream; $fs.CopyTo($ms); $fs.Close(); $b = $ms.ToArray() } catch { return }
    $t8 = [Text.Encoding]::UTF8.GetString($b); $t16 = [Text.Encoding]::Unicode.GetString($b)
    if ($t8.Contains($secret) -or $t16.Contains($secret)) { $leak += $_.FullName }
  }
}
Check "mật khẩu giả không nằm ở dạng chữ trong tệp nào của hồ sơ và nhật ký" ($leak.Count -eq 0) "$($leak -join ', ')"
Cmd 'page:document.querySelector("[data-pwm=remove]").click()'; Start-Sleep 1
Cmd 'page:document.querySelector("[data-pwm=delete-confirm]").click()'; Start-Sleep 2
Cmd 'page:location.hash="passwords"'; Start-Sleep 1; Cmd 'page:location.hash="password-manager"'; Start-Sleep 2
$list2 = PW 'document.getElementById("pw-manager").textContent'
Check "xoá tài khoản giả khỏi kho" ($list2 -notmatch "dot7\.example\.test") ""
Check "Deskway còn chạy sau phần mật khẩu" (Alive) ""
Kill-Dw

Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
"DOT7 tổng: $script:ok đạt, $script:bad sai"
Get-ChildItem $out -Filter "stderr-*.txt" | ForEach-Object { Get-Content $_.FullName | Select-String "thread .* panicked" | Select-Object -First 20 }
if ($script:bad -gt 0) { exit 1 }
exit 0
