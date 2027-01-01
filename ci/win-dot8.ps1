# Bài thử cho đợt sau 0.2.273: lúc trang mới chưa về (máy chủ chậm), thanh địa chỉ và vạch đang tải hiện gì,
# khi gõ địa chỉ, khi bấm liên kết và khi bấm Dừng.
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
$server = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList @((Resolve-Path ci/slow-server.py).Path, "8795", $www)
$base = "http://127.0.0.1:8795"
$scale = 1.0
$script:ok = 0; $script:bad = 0
function Check($name, $cond, $info) { if ($cond) { $script:ok++; "DOT8 OK   $name $info" } else { $script:bad++; "DOT8 SAI  $name $info" } }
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


$out = Join-Path $env:RUNNER_TEMP "dot8"; New-Item -ItemType Directory -Force $out | Out-Null
Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue
Start-Sleep 2

# ================= 1. Gõ địa chỉ tới máy chủ chậm =================
"===== trang chậm ====="
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "dot8-profile-a"
# Một luật ##+js chỉ cho máy chủ thử cục bộ (chỉ có tác dụng khi DESKWAY_SELFTEST).
$env:DESKWAY_TEST_FILTERS = "127.0.0.1##+js(set, dwScriptletTest, 1)"
Launch "$base/dot8-link.html"
$st = Probe
Check "mở được trang đầu" ($st.activeUrl -like "*dot8-link.html") "$($st.activeUrl)"
Cmd '{"cmd":"go","text":"http://127.0.0.1:8795/slow?typed","new_tab":false}'; Start-Sleep 2
$st = Probe
Check "gõ địa chỉ: thanh địa chỉ hiện ngay địa chỉ đang mở" ($st.activeUrl -like "*/slow?typed") "$($st.activeUrl)"
Check "gõ địa chỉ: đang tải được báo ngay, trước khi máy chủ trả lời" ($st.loading -eq $true) "loading=$($st.loading)"
$cls = Note 0 "bl" 'document.getElementById("bar").className'
Check "gõ địa chỉ: ô địa chỉ có vạch đang tải" ("$cls" -match "\bloading\b") "$cls"
Start-Sleep 9
$st = Probe
Check "gõ địa chỉ: tải xong thì hết báo đang tải" ($st.loading -eq $false -and $st.activeUrl -like "*/slow?typed") "loading=$($st.loading) $($st.activeUrl)"
$cls = Note 0 "bl2" 'document.getElementById("bar").className'
Check "gõ địa chỉ: tải xong thì hết vạch" ("$cls" -notmatch "\bloading\b") "$cls"

# ================= 2. Bấm liên kết tới máy chủ chậm =================
Cmd ('{"cmd":"go","text":"' + $base + '/dot8-link.html?lan2","new_tab":false}'); Start-Sleep 3
PageClick
Cmd 'page:document.getElementById("cham").click()'; Start-Sleep 2
$st = Probe
Check "bấm liên kết: đang tải được báo ngay" ($st.loading -eq $true) "loading=$($st.loading)"
Check "bấm liên kết: trang cũ còn hiện thì địa chỉ cũ vẫn giữ (trang không giả được địa chỉ)" ($st.activeUrl -like "*dot8-link.html?lan2") "$($st.activeUrl)"
Start-Sleep 9
$st = Probe
Check "bấm liên kết: tải xong thì sang địa chỉ mới" ($st.activeUrl -like "*/slow?link" -and $st.loading -eq $false) "loading=$($st.loading) $($st.activeUrl)"

# ================= 3. Dừng lúc đang chờ =================
Cmd '{"cmd":"go","text":"http://127.0.0.1:8795/slow?stop","new_tab":false}'; Start-Sleep 2
Cmd '{"cmd":"stop"}'; Start-Sleep 2
$st = Probe
Check "dừng: hết báo đang tải và trả lại địa chỉ đang hiện" ($st.loading -eq $false -and $st.activeUrl -like "*/slow?link") "loading=$($st.loading) $($st.activeUrl)"
Check "Deskway còn chạy" (Alive) ""

# ================= 3b. Trang có luật ##+js, máy chủ gửi phần đầu rồi dừng 5 giây =================
"===== luật script, máy chủ chậm ====="
Cmd ('{"cmd":"go","text":"' + $base + '/slowhead","new_tab":false}'); Start-Sleep 3
$st = Probe
$t0 = (Tabs $st | Where-Object { $_.id -eq $st.active }).title
Check "phần đầu trang về sớm dù đang chờ phần sau (đã thấy tiêu đề của trang)" ("$t0" -eq "dang-cho") "$t0"
Start-Sleep 6
$st = Probe
$t1 = (Tabs $st | Where-Object { $_.id -eq $st.active }).title
Check "script của luật chạy trước script của trang" ("$t1" -eq "v=1") "$t1"
$log = Get-ChildItem $out -Filter "stderr-*.txt" | ForEach-Object { Get-Content $_.FullName } | Select-String "deskway-scriptlet" | Select-Object -First 3
"  $log"

# ================= 4. Xem trước khi in =================
"===== xem trước khi in ====="
Cmd ('{"cmd":"go","text":"' + $base + '/chu.html?in","new_tab":false}'); Start-Sleep 3
$st = Probe; $src = $st.active
Cmd '{"cmd":"print"}'; Start-Sleep 6
$st = Probe
$pv = Tabs $st | Where-Object { $_.url -like "file:*print-preview*.pdf" } | Select-Object -First 1
Check "Ctrl+P mở bản xem trước ở tab mới" ($pv -and $st.active -eq $pv.id -and $st.active -ne $src) "active=$($st.active) $($pv.url)"
$lab = ((Probe).tabs | Where-Object { $_.id -eq $pv.id }).label
if (-not $lab) { $lab = Note 0 "lb" ('(function(){for(const it of S.space.items){const ts=it.kind==="tab"?[it.tab]:it.tabs;for(const t of ts)if(t.id===' + $pv.id + ')return t.label}return ""})()') }
Check "tab xem trước có nhãn Xem trước khi in" ("$lab" -like "Xem tr*") "$lab"
$dlg = [Q]::FindDialog((Pids))
Check "không mở hộp in của Windows khi xem trước" ($dlg -eq [IntPtr]::Zero) "$(([Q]::Windows((Pids))) -join '; ')"
if ($dlg -ne [IntPtr]::Zero) { Key 0x1B; Start-Sleep 1 }
$pdf = $null
if ($pv) { try { $pdf = ([uri]$pv.url).LocalPath } catch {} }
Check "tệp PDF xem trước có trên đĩa và có nội dung" ($pdf -and (Test-Path -LiteralPath $pdf) -and (Get-Item -LiteralPath $pdf).Length -gt 1000) "$pdf $(if ($pdf -and (Test-Path -LiteralPath $pdf)) { (Get-Item -LiteralPath $pdf).Length })"
if ($pv) { Cmd ('{"cmd":"close","tab":' + $pv.id + '}'); Start-Sleep 2 }
Check "đóng tab xem trước thì xoá tệp PDF" ($pdf -and -not (Test-Path $pdf)) "$pdf"
Check "Deskway còn chạy sau khi xem trước" (Alive) ""
Kill-Dw

Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:DESKWAY_TEST_FILTERS -ErrorAction SilentlyContinue

# ================= 5. Trang Thư viện bằng bàn phím (PR 30) =================
"===== thư viện bằng bàn phím ====="
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "dot8-profile-b"
Launch "$base/chu.html?lib1"
foreach ($n in 2..5) { Cmd ('{"cmd":"go","text":"' + $base + '/chu.html?lib' + $n + '","new_tab":false}'); Start-Sleep 2 }
Cmd '{"cmd":"open_library","section":"history"}'; Start-Sleep 3
$st = Probe; $lib = $st.active
# Trang nội bộ: đọc trạng thái qua cầu nối của chính trang (ghi chú thử), không qua tiêu đề tab.
function PT($js) {
  Cmd 'page:deskway.send(JSON.stringify({cmd:"test_note",key:"pt",value:""}))'
  Cmd ('page:(()=>{let v;try{v=String(' + $js + ')}catch(e){v="err "+e}deskway.send(JSON.stringify({cmd:"test_note",key:"pt",value:v}))})()'); Start-Sleep 0.6
  "$((Probe).test_notes.pt)"
}
function LibState {
  $v = PT '(()=>{const a=document.activeElement;const r=a&&a.closest(".item");return (a&&a.id==="q"?"q":r?r.dataset.url:(a?a.tagName:""))+"|"+document.querySelectorAll("#main .item").length})()'
  if ("$v" -match '^(.*)\|(\d+)$') { ,@($Matches[1], [int]$Matches[2]) } else { ,@("?$v", -1) } }
function KeyX($vk, [switch]$ctrl, [switch]$shift) {
  if ($ctrl) { [Q]::keybd_event(0x11, 0x1D, 0, [UIntPtr]::Zero) }; if ($shift) { [Q]::keybd_event(0x10, 0x2A, 0, [UIntPtr]::Zero) }
  [Q]::keybd_event($vk, 0, 1, [UIntPtr]::Zero); [Q]::keybd_event($vk, 0, 3, [UIntPtr]::Zero)
  if ($shift) { [Q]::keybd_event(0x10, 0x2A, 2, [UIntPtr]::Zero) }; if ($ctrl) { [Q]::keybd_event(0x11, 0x1D, 2, [UIntPtr]::Zero) }; Start-Sleep -Milliseconds 700 }
# active_view là toạ độ màn hình (DIP), không cộng vị trí cửa sổ.
function ScreenClick($x, $y) { [Q]::SetCursorPos([int]($x * $scale), [int]($y * $scale)) | Out-Null; Start-Sleep -Milliseconds 300; Down; Start-Sleep -Milliseconds 60; Up; Start-Sleep 1 }
# Bấm chuột thật vào ô tìm của trang Thư viện.
$rt = PT '(()=>{const r=document.getElementById("q").getBoundingClientRect();return "RECT|"+Math.round(r.x+r.width/2)+"|"+Math.round(r.y+r.height/2)})()'
$st = Probe; $a = $st.active_view
Check "thư viện đang mở ở tab trước mặt" ("$($st.activeUrl)" -like "*library*" -or "$($st.activeUrl)" -like "deskway://*") "$($st.activeUrl) $rt"
if ("$rt" -match '^RECT\|(\d+)\|(\d+)$') { ScreenClick ($a[0] + [int]$Matches[1]) ($a[1] + [int]$Matches[2]) }
$s0 = LibState
Check "thư viện: bấm chuột vào ô tìm thì ô tìm nhận phím" ($s0[0] -eq "q" -and $s0[1] -ge 4) "$($s0 -join ' ')"
KeyX 0x28; $s1 = LibState
Check "thư viện: mũi tên xuống từ ô tìm vào mục đầu" ($s1[0] -like "http*chu.html?lib*") "$($s1 -join ' ')"
KeyX 0x28; $s2 = LibState
Check "thư viện: mũi tên xuống sang mục kế" ($s2[0] -like "http*" -and $s2[0] -ne $s1[0]) "$($s2 -join ' ')"
KeyX 0x26; $s3 = LibState
Check "thư viện: mũi tên lên về mục trước" ($s3[0] -eq $s1[0]) "$($s3 -join ' ')"
KeyX 0x28; KeyX 0x2E; $s4 = LibState
Check "thư viện: Delete xoá mục và chuyển sang mục kế" ($s4[1] -eq $s2[1] - 1 -and $s4[0] -like "http*" -and $s4[0] -ne $s2[0]) "$($s4 -join ' ') trước: $($s2 -join ' ')"
$n0 = @(Tabs (Probe)).Count
KeyX 0x0D -ctrl; $st = Probe
Check "thư viện: Ctrl+Enter mở tab nền, vẫn ở Thư viện" (@(Tabs $st).Count -eq $n0 + 1 -and $st.active -eq $lib) "tab $(@(Tabs $st).Count) active=$($st.active)"
KeyX 0x0D -shift; Start-Sleep 2; $st = Probe
Check "thư viện: Shift+Enter mở xem nhanh" ($st.peek_open -eq $true) "peek=$($st.peek_open)"
if ($st.peek_open) { Cmd '{"cmd":"peek_close"}'; Start-Sleep 1; Cmd ('{"cmd":"activate","tab":' + $lib + '}'); Start-Sleep 2 }
$s5 = LibState
if ($s5[0] -notlike "http*") { KeyX 0x28; $s5 = LibState }
KeyX 0x1B; $s6 = LibState
Check "thư viện: Esc về ô tìm" ($s6[0] -eq "q") "$($s6 -join ' ')"
KeyX 0x28; $s7 = LibState; $n1 = @(Tabs (Probe)).Count
KeyX 0x0D; Start-Sleep 2; $st = Probe
Check "thư viện: Enter mở mục ở tab mới và chuyển sang đó" (@(Tabs $st).Count -eq $n1 + 1 -and $st.active -ne $lib -and $st.activeUrl -eq $s7[0]) "active=$($st.activeUrl) mục=$($s7[0])"
# Chuột vẫn như cũ: bấm một mục mở tab mới.
Cmd ('{"cmd":"activate","tab":' + $lib + '}'); Start-Sleep 2
$rt = PT '(()=>{const r=document.querySelector("#main .item [data-go]").getBoundingClientRect();return "RECT|"+Math.round(r.x+r.width/3)+"|"+Math.round(r.y+r.height/2)})()'
$st = Probe; $a = $st.active_view; $n2 = @(Tabs $st).Count
if ("$rt" -match '^RECT\|(\d+)\|(\d+)$') { ScreenClick ($a[0] + [int]$Matches[1]) ($a[1] + [int]$Matches[2]); Start-Sleep 2 }
$st = Probe
Check "thư viện: bấm chuột vào mục vẫn mở tab mới" (@(Tabs $st).Count -eq $n2 + 1 -and $st.active -ne $lib) "tab $(@(Tabs $st).Count) active=$($st.active)"
Check "Deskway còn chạy sau phần Thư viện" (Alive) ""
Kill-Dw

"DOT8 tổng: $script:ok đạt, $script:bad sai"
Get-ChildItem $out -Filter "stderr-*.txt" | ForEach-Object { Get-Content $_.FullName | Select-String "thread .* panicked" | Select-Object -First 20 }
if ($script:bad -gt 0) { exit 1 }
exit 0
