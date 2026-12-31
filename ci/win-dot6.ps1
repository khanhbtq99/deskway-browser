# Bài thử cho đợt sau 0.2.220, bấm bằng chuột và phím thật:
# nút trên từng trang chia màn hình (Frost và Calm), phím F6/Tab/Enter/Esc, CPU khi đang chia,
# nơi lưu tệp tải (hỏi mỗi lần, thư mục mặc định, tên quá dài, bấm Huỷ), M5 (tối đa 4 khung, bỏ một bảng web,
# đóng đảo cha), thanh lệnh với hai cửa sổ, dịch ngay tại trang và RAM khi và sau khi dịch.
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
$server = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList @("-m", "http.server", "8792", "--bind", "127.0.0.1", "--directory", $www)
$base = "http://127.0.0.1:8792"
$scale = 1.0
$script:ok = 0; $script:bad = 0
function Check($name, $cond, $info) { if ($cond) { $script:ok++; "DOT6 OK   $name $info" } else { $script:bad++; "DOT6 SAI  $name $info" } }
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

$out = Join-Path $env:RUNNER_TEMP "dot6"; New-Item -ItemType Directory -Force $out | Out-Null
Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue

# ================= 1. Nút trên trang chia màn hình, hai giao diện =================
foreach ($look in @("frost", "calm")) {
  "===== nút trang chia: $look ====="
  $env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "dot6-profile-$look"
  Launch "$base/chu.html?1 $base/chu.html?2 $base/chu.html?3"
  Cmd ('{"cmd":"settings","patch":{"look":"' + $look + '"}}'); Start-Sleep 3
  $st = Probe; $t1 = IdOf $st "*chu.html?1"; $t2 = IdOf $st "*chu.html?2"; $t3 = IdOf $st "*chu.html?3"
  $want = if ($look -eq "calm") { 3 } else { 1 }
  Split2 $t1 $t2
  $st = Probe
  Check "$look chia đôi" (@($st.split).Count -eq 2) "split=$($st.split -join ',')"
  Check "$look hai trang có chỗ đặt nút" (@($st.test.pane.targets).Count -eq 2) "$(@($st.test.pane.targets).Count)"
  "  vùng trang $($st.active_view -join ','); chỗ nút: $(($st.test.pane.targets | ForEach-Object { "$($_.tab)@$($_.at -join ',')" }) -join ' ')"
  "  cửa sổ con đang hiện: $(($st.pops | Where-Object { $_.visible } | ForEach-Object { "$($_.name)@$($_.rect -join ',')" }) -join ' ')"
  "  trình duyệt sống: $($st.test.live -join ','); cửa sổ đang hoạt động: $([Q]::GetForegroundWindow() -eq $h)"
  Check "$look chưa rê chuột thì không hiện nút" (-not $st.test.pane.bar) ""
  $bar = HoverPane 1
  Check "$look rê lên trang thứ hai thì hiện nút" ($bar -ne $null) ""
  Check "$look số nút" ($bar -and @($bar.buttons).Count -eq $want) "$(if ($bar) { @($bar.buttons).Count })"
  Park; Start-Sleep 1
  Check "$look đưa chuột đi thì nút ẩn" (-not (Probe).test.pane.bar) ""
  if ($look -eq "calm") {
    $before = @((Probe).split)
    $bar = HoverPane 0; if ($bar) { ClickButton $bar 0 }
    $after = @((Probe).split)
    Check "calm nút đổi chỗ" ($after.Count -eq 2 -and $after[0] -eq $before[1] -and $after[1] -eq $before[0]) "$($before -join ',') -> $($after -join ',')"
    Split2 $t1 $t2
    $bar = HoverPane 1; $tab = if ($bar) { $bar.tab }
    if ($bar) { ClickButton $bar 2 }
    $st = Probe
    # Như việc 3 trong docs/viec-chung.md: bỏ trang khỏi màn hình chia, tab vẫn ở thanh bên.
    Check "calm nút đóng: bỏ trang khỏi màn hình chia" ($tab -and -not (@($st.split) -contains $tab)) "tab=$tab split=$($st.split -join ',')"
    Check "calm nút đóng: tab vẫn ở thanh bên" ($tab -and (Tabs $st | Where-Object { $_.id -eq $tab })) ""
    Split2 $t1 $t2
  }
  # Nút thu về: trang đó hiện cả cửa sổ, trang kia vẫn ở thanh bên.
  $bar = HoverPane 1; $tab = if ($bar) { $bar.tab }
  $ret = if ($look -eq "calm") { 1 } else { 0 }
  if ($bar) { ClickButton $bar $ret }
  $st = Probe
  Check "$look nút thu về: hết chia" (@($st.split).Count -le 1) "split=$($st.split -join ',')"
  Check "$look nút thu về: trang đó đang hiện" ($tab -and $st.active -eq $tab) "active=$($st.active) tab=$tab"
  Check "$look nút thu về: hai tab vẫn còn" ((Tabs $st | Where-Object { $_.id -eq $t1 -or $_.id -eq $t2 }).Count -eq 2) ""

  # Phím: bấm vào trang, F6 vào cụm nút, Tab đi tiếp, Esc thoát, Enter bấm.
  Split2 $t1 $t2; PageClick; Park
  Key 0x75
  $st = Probe
  Check "$look F6 vào cụm nút" ($st.test.pane.keyboard -ne $null -and $st.test.pane.bar -ne $null) "kb=$($st.test.pane.keyboard -join ',')"
  $k0 = "$($st.test.pane.keyboard -join ',')"
  Key 0x09
  $k1 = "$((Probe).test.pane.keyboard -join ',')"
  Check "$look Tab sang nút khác" ($k1 -and $k1 -ne $k0) "$k0 -> $k1"
  Key 0x1B
  Check "$look Esc thoát" (-not (Probe).test.pane.keyboard) ""
  Check "$look Esc không bỏ chia" (@((Probe).split).Count -eq 2) ""
  PageClick; Park; Key 0x75
  if ($look -eq "calm") { Key 0x09 }  # nút thứ hai của Calm là thu về
  Key 0x0D; Start-Sleep 1
  Check "$look Enter bấm nút thu về" (@((Probe).split).Count -le 1) "split=$((Probe).split -join ',')"

  # CPU khi đang chia (chuột để yên ở thanh bên) so với khi không chia.
  Split2 $t1 $t2; Park; Start-Sleep 3
  $c0 = CpuMs; Start-Sleep 20; $cs = ((CpuMs) - $c0) / 20000 * 100
  Cmd '{"cmd":"unsplit"}'; Park; Start-Sleep 3
  $c0 = CpuMs; Start-Sleep 20; $cn = ((CpuMs) - $c0) / 20000 * 100
  "DOT6 CPU ${look}: đang chia $([math]::Round($cs, 2))% một nhân, không chia $([math]::Round($cn, 2))%"
  Check "$look CPU thêm khi đang chia dưới 3% một nhân" (($cs - $cn) -lt 3) ""
  Check "$look Deskway còn chạy" (Alive) ""
  Kill-Dw
}

# ================= 2. Tải tệp: thư mục mặc định, tên dài, hỏi mỗi lần, Huỷ, chọn thư mục =================
"===== tải tệp ====="
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "dot6-profile-tai"
$dlA = Join-Path $env:RUNNER_TEMP "dot6-tai-a"; $dlB = Join-Path $env:RUNNER_TEMP "dot6-tai-b"
New-Item -ItemType Directory -Force $dlA, $dlB | Out-Null
Launch "$base/tai.html"
$jA = ConvertTo-Json $dlA -Compress
Cmd ('{"cmd":"settings","patch":{"download_ask":false,"download_dir":' + $jA + '}}'); Start-Sleep 2
Cmd 'page:document.getElementById("short").click()'; Start-Sleep 5
Check "tải vào thư mục mặc định" (Test-Path (Join-Path $dlA "ngan.txt")) "$((Get-ChildItem $dlA).Name -join ', ')"
Cmd '{"cmd":"reload"}'; Start-Sleep 3
Cmd 'page:document.getElementById("long").click()'; Start-Sleep 5
$long = Get-ChildItem $dlA | Where-Object { $_.Name -like "t*i-li*" } | Select-Object -First 1
"  tệp trong thư mục tải: $((Get-ChildItem $dlA | ForEach-Object { "$($_.Name.Length):$($_.Name.Substring(0, [math]::Min(30, $_.Name.Length))) " }) -join ' | ')"
Check "tên quá dài được cắt, còn đuôi .txt" ($long -and $long.Name.Length -le 150 -and $long.Name.EndsWith(".txt")) "$(if ($long) { "$($long.Name.Length) ký tự: $($long.Name.Substring(0, [math]::Min(40, $long.Name.Length)))…" } else { 'không có tệp' })"
Cmd '{"cmd":"settings","patch":{"download_ask":true}}'; Start-Sleep 2
Check "cài đặt hỏi mỗi lần đã bật" ((Probe).settings.download_ask -eq $true) ""
Cmd '{"cmd":"reload"}'; Start-Sleep 3
$saveClock = [Diagnostics.Stopwatch]::StartNew()
"  SAVE trigger ms=$([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())"
Cmd 'page:document.getElementById("short").click()'
$dlg = [IntPtr]::Zero; for ($i = 0; $i -lt 20 -and $dlg -eq [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 500; $dlg = [Q]::FindDialog((Pids)) }
Check "hỏi mỗi lần: hiện hộp Lưu thành" ($dlg -ne [IntPtr]::Zero) "ms=$($saveClock.ElapsedMilliseconds) hwnd=$dlg"
if ($dlg -eq [IntPtr]::Zero) {
  "  SAVE deadline: " + ([Q]::DialogWindows((Pids)) -join " | "); "  tải: " + ((Probe).dl | ConvertTo-Json -Compress -Depth 3)
}
if ($dlg -ne [IntPtr]::Zero) {
  [Q]::SetForegroundWindow($dlg) | Out-Null; Start-Sleep 1
  [System.Windows.Forms.SendKeys]::SendWait("^a"); Start-Sleep -Milliseconds 300
  [System.Windows.Forms.SendKeys]::SendWait((Join-Path $dlB "chon.txt")); Start-Sleep -Milliseconds 300
  [System.Windows.Forms.SendKeys]::SendWait("{ENTER}"); Start-Sleep 5
}
$saveOk = Test-Path (Join-Path $dlB "chon.txt")
Check "chọn chỗ lưu trong hộp: tệp ở đúng chỗ" $saveOk "$((Get-ChildItem $dlB).Name -join ', ')"
if (-not $saveOk) {
  # Chỉ thu thập bằng chứng SAU khi đã đánh sai, không cộng đạt nếu hộp đến muộn.
  # Dọn đúng hộp muộn trước khi thử lượt Huỷ khác để không nhận nhầm hộp của lượt trước.
  $late = [IntPtr]::Zero
  for ($i = 0; $i -lt 15 -and $late -eq [IntPtr]::Zero; $i++) {
    $late = [Q]::FindDialog((Pids)); if ($late -eq [IntPtr]::Zero) { Start-Sleep 1 }
  }
  "  SAVE late ms=$($saveClock.ElapsedMilliseconds) hwnd=$late windows=" + ([Q]::DialogWindows((Pids)) -join " | ")
  if ($late -ne [IntPtr]::Zero) { [Q]::SetForegroundWindow($late) | Out-Null; Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 4 }
  "  SAVE sau chẩn đoán: " + ((Probe).dl | ConvertTo-Json -Compress -Depth 3)
}
[Q]::SetForegroundWindow($h) | Out-Null
$nA = @(Get-ChildItem $dlA).Count; $nB = @(Get-ChildItem $dlB).Count
Cmd '{"cmd":"reload"}'; Start-Sleep 3
# URL và tên riêng phân biệt lượt Huỷ với lượt Lưu thành, kể cả khi hộp trước mở muộn.
Cmd 'page:(()=>{const a=document.getElementById("short");a.href="chu.html?cancel-download";a.download="cancel.txt";a.click()})()'
$dlg = [IntPtr]::Zero; for ($i = 0; $i -lt 20 -and $dlg -eq [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 500; $dlg = [Q]::FindDialog((Pids)) }
$cancelItem = (Probe).dl | Where-Object { $_.url -like "*?cancel-download" } | Select-Object -First 1
if ($dlg -ne [IntPtr]::Zero) { [Q]::SetForegroundWindow($dlg) | Out-Null; Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 4 }
$cancelAfter = (Probe).dl | Where-Object { $_.url -like "*?cancel-download" } | Select-Object -First 1
$log = Get-ChildItem $out -Filter "stderr-*.txt" | Sort-Object LastWriteTime | Select-Object -Last 1
# Shell xoá dòng cancelled chưa có đường dẫn. Dùng ID đã thấy trước ESC, không nhận nhầm lượt trước.
$cancelLogged = $false
if ($cancelItem -and $log) { $cancelLogged = [bool](Select-String -LiteralPath $log.FullName -SimpleMatch "[deskway-download-test] id=$($cancelItem.id) done=false canceled=true" | Select-Object -First 1) }
Check "bấm Huỷ: không có tệp mới" ($dlg -ne [IntPtr]::Zero -and @(Get-ChildItem $dlA).Count -eq $nA -and @(Get-ChildItem $dlB).Count -eq $nB) ""
Check "bấm Huỷ: đúng lượt tải đã bị huỷ" ($cancelItem -and $cancelLogged -and -not $cancelAfter) "id=$($cancelItem.id) terminal=$cancelLogged còn dòng=$([bool]$cancelAfter)"
Check "bấm Huỷ: Deskway còn chạy" (Alive) ""
[Q]::SetForegroundWindow($h) | Out-Null
Cmd '{"cmd":"open_settings"}'; Start-Sleep 4
Cmd 'page:document.querySelector("[data-open=\"download_choose_directory\"]").click()'
$dlg = [IntPtr]::Zero; for ($i = 0; $i -lt 20 -and $dlg -eq [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 500; $dlg = [Q]::FindDialog((Pids)) }
Check "nút Chọn thư mục: hiện hộp chọn" ($dlg -ne [IntPtr]::Zero) ""
if ($dlg -eq [IntPtr]::Zero) {
  "  cửa sổ của Deskway: " + ([Q]::Windows((Pids)) -join " | ")
  "  tab đang mở: " + ((Tabs (Probe) | ForEach-Object { $_.url }) -join " | ")
  Cmd 'page:document.title="nut:"+document.querySelectorAll("[data-open=\"download_choose_directory\"]").length+":"+location.href'; Start-Sleep 1
  "  trang Cài đặt: " + ((Tabs (Probe) | Where-Object { $_.title -like "nut:*" } | ForEach-Object { $_.title }) -join " ")
  Get-ChildItem $out -Filter "stderr-*.txt" | Sort-Object LastWriteTime | Select-Object -Last 1 | ForEach-Object { Get-Content $_.FullName | Select-String "download_choose|deskway-cmd" | Select-Object -Last 5 | ForEach-Object { "  | $_" } }
}
if ($dlg -ne [IntPtr]::Zero) { [Q]::SetForegroundWindow($dlg) | Out-Null; Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 2 }
$st = Probe
Check "Huỷ chọn thư mục: giữ thư mục cũ" ("$($st.settings.download_dir)" -eq $dlA) "$($st.settings.download_dir)"
Check "Deskway còn chạy sau phần tải" (Alive) ""
Get-ChildItem $out -Filter "stderr-*.txt" | Sort-Object LastWriteTime | Select-Object -Last 1 | ForEach-Object { Get-Content $_.FullName | Select-String "deskway-download-test|file_dialog_manager|select_file_dialog" | ForEach-Object { "  | $_" } }
Kill-Dw

# ================= 3. M5 =================
"===== M5 ====="
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "dot6-profile-m5"
Launch "$base/chu.html?1 $base/chu.html?2 $base/chu.html?3 $base/chu.html?4 $base/chu.html?5 $base/chu.html?6"
$st = Probe; $ids = 1..6 | ForEach-Object { IdOf $st "*chu.html?$_" }
Cmd ('{"cmd":"activate","tab":' + $ids[0] + '}')
foreach ($i in 1..3) { Cmd ('{"cmd":"split","tab":' + $ids[$i] + '}'); Start-Sleep 1 }
Check "chia 4 trang" (@((Probe).split).Count -eq 4) "$((Probe).split -join ',')"
Cmd ('{"cmd":"split","tab":' + $ids[4] + '}'); Start-Sleep 2
$st = Probe
Check "trang thứ 5 bị từ chối, giữ nguyên 4" (@($st.split).Count -eq 4 -and -not (@($st.split) -contains $ids[4])) "$($st.split -join ',')"
Cmd '{"cmd":"unsplit"}'; Start-Sleep 1
$np = @($st.settings.panels).Count
if ($np -ge 2) {
  Cmd '{"cmd":"panel","index":1}'; Start-Sleep 8
  $st = Probe; $open0 = $st.test.panel_open
  Cmd '{"cmd":"panel_remove","index":0}'; Start-Sleep 3
  $st = Probe
  Check "bỏ bảng web khác: bảng đang mở vẫn mở" ($open0 -eq 1 -and $st.test.panel_open -eq 0 -and (@($st.test.panels_live) -contains 0)) "trước $open0, sau $($st.test.panel_open), còn $($st.test.panels_live -join ',')"
  Check "bỏ bảng web: bớt đúng một bảng" (@($st.settings.panels).Count -eq $np - 1) "$np -> $(@($st.settings.panels).Count)"
  Cmd ('{"cmd":"panel","index":' + $st.test.panel_open + '}'); Start-Sleep 1
} else { "Chỉ có $np bảng web, bỏ qua phần bảng" }
Cmd ('{"cmd":"group","tabs":[' + $ids[0] + ',' + $ids[1] + '],"name":"Cha"}'); Start-Sleep 1
Cmd ('{"cmd":"group","tabs":[' + $ids[2] + '],"name":"Con"}'); Start-Sleep 1
$st = Probe; $isl = @($st.space.items | Where-Object { $_.kind -ne "tab" })
$pa = ($isl | Where-Object { $_.name -eq "Cha" }).id; $ch = ($isl | Where-Object { $_.name -eq "Con" }).id
Cmd ('{"cmd":"island_parent","island":' + $ch + ',"parent":' + $pa + '}'); Start-Sleep 1
Cmd ('{"cmd":"close_island","island":' + $pa + '}'); Start-Sleep 2
$st = Probe; $left = @(Tabs $st | ForEach-Object { $_.id })
Check "đóng đảo cha đóng cả đảo con" (-not ($left -contains $ids[0]) -and -not ($left -contains $ids[1]) -and -not ($left -contains $ids[2]) -and ($left -contains $ids[3])) "còn $($left -join ',')"
Check "Deskway còn chạy sau M5" (Alive) ""
Kill-Dw

# ================= 4. Thanh lệnh, hai cửa sổ =================
"===== thanh lệnh hai cửa sổ ====="
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "dot6-profile-k2"
Launch "$base/chu.html?1 $base/chu.html?2 $base/links.html"
Start-Sleep 2
function BarTry($label, [int]$win, [int]$other = -1) {
  [Q]::SetForegroundWindow($h) | Out-Null; Start-Sleep 1
  $fgBefore = [Q]::GetForegroundWindow()
  "  ${label}: cửa sổ trước $(if ($fgBefore -eq $h) { 'đúng' } else { 'khác' })"
  Cmd ('uiw:' + $win + ':(()=>{const i=$("#bar-input");window.__blur="";if(i&&!i.__w){i.__w=1;i.addEventListener("blur",()=>{window.__blur+=" blur@"+(Date.now()%100000)+"->"+(document.activeElement&&document.activeElement.id)+"/"+document.hasFocus()})}})()')
  # Không thêm khoảng ngủ: chỉ quan sát ô lệnh đã nhận bàn phím như người dùng thấy.
  # Chữ thật được gõ ngay sau tín hiệu này, rồi cố ý xen IPC nền từ cửa sổ còn lại.
  Key 0x4C -ctrl -NoWait
  $opened = Note $win "opened" 'barMode+"|"+document.activeElement.id+"|"+document.hasFocus()'
  [System.Windows.Forms.SendKeys]::SendWait("c")
  $mo = Note $win "mo" 'barMode+"|"+document.activeElement.id+"|"+document.hasFocus()+"|"+$("#bar-input").value+"|doc="+Math.round(performance.timeOrigin%1e7)+"|tuổi="+Math.round(performance.now())'
  "  ${label}: sau Ctrl+L và chữ đầu: $mo"
  $curBefore = (Probe).test.cur_win
  $fgFirst = [Q]::GetForegroundWindow()
  $first = @(); if ($mo) { $first = $mo.Split("|") }
  $firstOk = $opened -eq "go|bar-input|true" -and $first.Count -ge 5 -and $first[0] -eq "go" -and $first[1] -eq "bar-input" -and $first[2] -eq "true" -and $first[3] -ceq "c" -and $curBefore -eq $win -and $fgFirst -eq $h
  Check "${label}: Ctrl+L và gõ ngay chữ đầu" $firstOk "$opened -> $mo, cửa sổ $curBefore, HWND $fgFirst (cần $h)"
  if ($other -ge 0) {
    # Gọi đúng hàm mà bộ hẹn giờ của thanh bên kia gọi. Chờ ghi nhận lệnh nền đã
    # được gửi rồi mới gõ tiếp; không dựa vào việc canh thời điểm của timer 15 giây.
    $pollKey = "poll" + [guid]::NewGuid().ToString("N")
    Cmd ('uiw:' + $other + ':askExts();send({cmd:"test_note",key:"' + $pollKey + '",value:"done"})')
    $bg = Probe
    $deadline = (Get-Date).AddSeconds(5)
    while ($bg.test_notes.$pollKey -ne "done" -and (Get-Date) -lt $deadline) { $bg = Probe }
    $fgAfterPoll = [Q]::GetForegroundWindow()
    Check "${label}: hỏi tiện ích nền không đổi cửa sổ" ($firstOk -and $bg.test_notes.$pollKey -eq "done" -and $bg.test.cur_win -eq $win -and $fgBefore -eq $h -and $fgAfterPoll -eq $h) "cửa sổ $curBefore -> $($bg.test.cur_win), HWND $fgFirst -> $fgAfterPoll (cần $h), ghi nhận $($bg.test_notes.$pollKey)"
  }
  [System.Windows.Forms.SendKeys]::SendWait("hu"); Start-Sleep 3
  "  ${label}: lúc gõ: " + (Note $win "blur" '"bay ra:"+window.__blur+" bây giờ "+(Date.now()%100000)')
  Get-ChildItem $out -Filter "stderr-*.txt" | Sort-Object LastWriteTime | Select-Object -Last 1 | ForEach-Object { Get-Content $_.FullName | Select-String "deskway-pop" | Select-Object -Last 3 | ForEach-Object { "  | $_" } }
  $n = Note $win "sug" '(()=>{const s=$("#suggest");return (s&&!s.hidden?s.children.length:0)+"|"+($("#bar-input")||{}).value+"|bay="+JSON.stringify(sugInFlight)+"|cho="+JSON.stringify(sugQueued)+"|q="+JSON.stringify(sugQuery)+"|mode="+barMode+"|doc="+Math.round(performance.timeOrigin%1e7)+"|tuổi="+Math.round(performance.now())})()'
  $parts = @(); if ($n) { $parts = $n.Split("|") }
  $num = 0; $hasSug = $parts.Count -ge 2 -and [int]::TryParse($parts[0], [ref]$num) -and $num -gt 0
  $curAfter = (Probe).test.cur_win; $fgAfter = [Q]::GetForegroundWindow()
  $keptText = $parts.Count -ge 2 -and $parts[1] -ceq "chu" -and ($parts -contains "mode=go") -and $first.Count -ge 5 -and ($parts -contains $first[4]) -and $curAfter -eq $win -and $fgAfter -eq $h
  Check "${label}: gõ chữ thì có gợi ý" $hasSug "$n"
  Check "${label}: thanh lệnh giữ đủ chữ ở đúng cửa sổ" $keptText "$n, cửa sổ $curAfter, HWND $fgAfter (cần $h)"
  if (-not ($hasSug -and $keptText)) {
    Get-ChildItem $out -Filter "stderr-*.txt" | Sort-Object LastWriteTime | Select-Object -Last 1 | ForEach-Object { Get-Content $_.FullName | Select-String "deskway-(ui-load|ui-cmd|win|pop|key|bar-focus)" | Select-Object -Last 40 | ForEach-Object { "  | $_" } }
  }
  Key 0x1B; Key 0x1B
}
$h1 = $h
$beforeRing = (Probe).settings
# Ctrl+T mở đúng ô nhập thật. Dùng CSS đã nhúng trong Deskway để kiểm tra
# một vòng focus ở cả thanh (không thêm vòng xanh bên trong ô nhập).
foreach ($look in @("frost", "calm")) {
  foreach ($theme in @("light", "dark")) {
    foreach ($top in @($false, $true)) {
      $patch = @{cmd="settings"; patch=@{look=$look; theme=$theme; bar_top=$top; compact=$false}} | ConvertTo-Json -Depth 4 -Compress
      Cmd $patch; Start-Sleep 2
      [Q]::SetForegroundWindow($h) | Out-Null
      $owner = Note 0 "new_tab_owner" 'Boolean(document.getElementById("bar-input")?.ownerDocument===document)'
      Check "ô nhập luôn ở document gốc $look/$theme/top=$top" ($owner -eq "true") "$owner"
      Key 0x54 -ctrl -NoWait
      $ring = Note 0 "new_tab_ring" '(()=>{const i=$("#bar-input"),b=$("#bar"),cs=getComputedStyle(i),bs=getComputedStyle(b);return [barMode,document.activeElement===i,document.hasFocus(),document.documentElement.dataset.look,document.documentElement.dataset.theme,document.body.classList.contains("centerbar"),cs.outlineStyle,bs.outlineStyle,bs.outlineWidth,bs.boxShadow].join("|")})()'
      $center = "$top".ToLowerInvariant()
      Check "Ctrl+T: một vòng focus $look/$theme/top=$top" ($ring -eq "new|true|true|$look|$theme|$center|none|solid|2px|none") "$ring"
      [System.Windows.Forms.SendKeys]::SendWait("x")
      $typed = Note 0 "new_tab_typed" 'barMode+"|"+document.activeElement.id+"|"+document.hasFocus()+"|"+$("#bar-input").value'
      Check "Ctrl+T: gõ ngay chữ đầu $look/$theme/top=$top" ($typed -ceq "new|bar-input|true|x") "$typed"
      Key 0x1B; Key 0x1B
    }
  }
}
# Trả về bố cục trước phần thử nhập chữ ở hai cửa sổ.
Cmd (@{cmd="settings"; patch=@{look=$beforeRing.look; theme=$beforeRing.theme; bar_top=$beforeRing.bar_top; compact=$beforeRing.compact}} | ConvertTo-Json -Depth 4 -Compress); Start-Sleep 2
BarTry "cửa sổ 1" 0
Key 0x4E -ctrl; Start-Sleep 6
$wins = [Q]::TopWindows((Pids)); $h2 = $wins | Where-Object { $_ -ne $h1 } | Select-Object -First 1
Check "Ctrl+N mở cửa sổ thứ hai" ($h2 -ne $null -and (Probe).test.windows -ge 2) "$(@($wins).Count) cửa sổ"
if ($h2) {
  $h = $h2; [Q]::MoveWindow($h, 80, 60, 1400, 800, $true) | Out-Null
  BarTry "cửa sổ 2" 1 0
  $h = $h1; BarTry "quay lại cửa sổ 1" 0 1
  $h = $h2; BarTry "lại cửa sổ 2" 1 0
  $h = $h1
}
Check "Deskway còn chạy sau thanh lệnh" (Alive) ""
Kill-Dw

# ================= 5. Dịch ngay tại trang =================
"===== dịch tại trang ====="
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "dot6-profile-k3"
Launch "$base/en.html $base/chu.html?1"
$st = Probe; $en = IdOf $st "*en.html"
Cmd ('{"cmd":"activate","tab":' + $en + '}'); Start-Sleep 3
$nTabs = @(Tabs (Probe)).Count
$r0 = RamMb; "DOT6 RAM trước khi dịch: $r0 MB (cả Deskway, Windows đo)"
Cmd "translate"
$ph = $null; for ($i = 0; $i -lt 30; $i++) { Start-Sleep 1; $ph = (Probe).test.translation.phase; if ($ph -eq "Consent" -or $ph -eq "Ready" -or $ph -eq "Translating") { break } }
Check "dịch: hỏi tải mô hình" ($ph -eq "Consent") "bước $ph"
if ($ph -eq "Consent") {
  $c = $null
  Cmd 'ui:send({cmd:"test_note",key:"rect",value:""})'
  Cmd 'ui:(()=>{const e=$("[data-translate-consent=\"1\"]");const r=e&&e.getClientRects().length?e.getBoundingClientRect():null;const n=e?(Object.keys(POPS).find(k=>POPS[k].doc===e.ownerDocument)||""):"";send({cmd:"test_note",key:"rect",value:r?JSON.stringify([r.x+r.width/2,r.y+r.height/2,n]):"none"})})()'
  $st = Probe; $v = $st.test_notes.rect
  if ($v -and $v -ne "none") { $a = $v | ConvertFrom-Json; $ox = 0; $oy = 0; if ($a[2]) { $pp = $st.pops | Where-Object { $_.name -eq $a[2] }; $ox = $pp.rect[0]; $oy = $pp.rect[1] }; ClickAt ($a[0] + $ox) ($a[1] + $oy) }
  Check "bấm Tải mô hình trên thẻ" ($v -and $v -ne "none") "$v"
}
$peak = 0; $done = $false; $orig = "The river runs through the old town"
for ($i = 0; $i -lt 90 -and -not $done; $i++) {
  Start-Sleep 2; $m = RamMb; if ($m -gt $peak) { $peak = $m }
  Cmd 'page:document.title="p1:"+document.getElementById("p1").innerText.slice(0,60)'; Start-Sleep -Milliseconds 300
  $t = (Tabs (Probe) | Where-Object { $_.id -eq $en }).title
  if ($t -like "p1:*" -and $t -notlike "p1:$orig*") { $done = $true }
}
Check "trang được dịch tại chỗ (không mở tab mới)" ($done) "$t"
Check "không mở tab mới" (@(Tabs (Probe)).Count -eq $nTabs) "$nTabs -> $(@(Tabs (Probe)).Count) tab"
"  các tab: " + ((Tabs (Probe) | ForEach-Object { $_.url }) -join " | ")
"DOT6 RAM khi dịch: cao nhất $peak MB"
$gone = $false; for ($i = 0; $i -lt 60 -and -not $gone; $i++) { Start-Sleep 2; $gone = -not (Probe).test.translation.host }
Start-Sleep 10; $r1 = RamMb
Check "dịch xong: tắt trình duyệt ẩn của bộ dịch" ($gone) ""
"DOT6 RAM sau khi dịch: $r1 MB (trước $r0, cao nhất $peak)"
Check "RAM giữ lại sau khi dịch dưới 60 MB" (($r1 - $r0) -lt 60) "$($r1 - $r0) MB"
Check "Deskway còn chạy sau khi dịch" (Alive) ""
Kill-Dw

Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
"DOT6 tổng: $script:ok đạt, $script:bad sai"
Get-ChildItem $out -Filter "stderr-*.txt" | ForEach-Object { Get-Content $_.FullName | Select-String "panic|deskway-shot|thread .* panicked" | Select-Object -First 20 }
if ($script:bad -gt 0) { exit 1 }
exit 0
