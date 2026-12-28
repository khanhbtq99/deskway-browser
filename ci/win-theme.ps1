# Hai theme Frost và Calm Workspace trên Windows thật: đổi theme bằng chuột ở Cài đặt, góc bo, viền trang đang tập trung,
# mở lại vẫn nhớ, file cài đặt cũ, hai cửa sổ; chụp ảnh từng màn hình. Mỗi dòng "THEME OK/SAI" là một phép thử.
param([string]$Dir = "dist/Deskway")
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
function Note($key, $js) { Ui "send({cmd:""test_note"",key:""$key"",value:String($js)})"; (Probe).test_notes.$key }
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

foreach ($run in @(
    @{ tag = "sang-100"; scale = 1.0; dark = $false; old = '{"theme":"light","sidebar_width":264,"tab_temps":true}'; bar = "false" },
    @{ tag = "toi-125"; scale = 1.25; dark = $true; old = '{"theme":"dark","sidebar_width":264}'; bar = "true" })) {
  $tag = $run.tag; $scale = $run.scale
  "===== $tag ====="
  $out = Join-Path $env:RUNNER_TEMP "theme-$tag"; New-Item -ItemType Directory -Force $out | Out-Null
  $env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "theme-profile-$tag"; New-Item -ItemType Directory -Force $env:DESKWAY_PROFILE | Out-Null
  # File cài đặt của bản cũ: chưa có trường theme mới.
  [IO.File]::WriteAllText((Join-Path $env:DESKWAY_PROFILE "settings.json"), $run.old)
  if ($scale -ne 1.0) { $env:DESKWAY_CHROMIUM_FLAGS = "--force-device-scale-factor=$scale" } else { Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue }
  Launch "https://vnexpress.net/ https://vi.wikipedia.org/wiki/H%C3%A0_N%E1%BB%99i https://github.com/khanhbtq99/deskway-browser https://dantri.com.vn/ $base/chu.html?5"
  $st = Probe
  Check "file cài đặt cũ vẫn đọc được, theme là Frost" ($st.settings.look -eq "frost" -and $st.settings.theme -eq $(if ($run.dark) { "dark" } else { "light" })) "look=$($st.settings.look) theme=$($st.settings.theme)"
  $vn = IdOf $st "*vnexpress*"; $wk = IdOf $st "*wikipedia*"; $gh = IdOf $st "*github*"; $dt = IdOf $st "*dantri*"; $c5 = IdOf $st "*chu.html?5"
  Cmd ('{"cmd":"group","tabs":[' + $vn + ',' + $dt + '],"name":"Đọc báo"}'); Cmd ('{"cmd":"group","tabs":[' + $wk + ',' + $gh + '],"name":"Tra cứu"}')
  Cmd '{"cmd":"space_add","name":"Công việc","icon":"work","color":"blue"}'; $s0 = @((Probe).spaces)[0].id; Cmd ('{"cmd":"space_switch","space":' + $s0 + '}')
  foreach ($x in @($gh, $wk, $vn)) { Cmd ('{"cmd":"activate","tab":' + $x + '}'); Start-Sleep 3 }
  foreach ($x in @($dt, $c5)) { Cmd ('{"cmd":"sleep","tab":' + $x + '}') }
  Start-Sleep 6; MoveTo 900 60
  Check "Frost: góc trang 8 px, không viền" ((Corners) -match "8x8 hien=1" -and -not (Ring).Count) ""
  Shot "frost-1-thanh-ben.jpg"
  if (Card) { ClickSel ".card.perm .x"; Start-Sleep 1; "Đã đóng thẻ xin quyền của trang báo, còn thẻ: $(Card)" }

  # --- Chọn theme bằng chuột trong Cài đặt ---
  Cmd '{"cmd":"open_settings"}'; Start-Sleep 3
  Cmd 'page:document.querySelector(".looks").scrollIntoView({block:"start",behavior:"instant"})'; Start-Sleep 1; Shot "frost-2-cai-dat.jpg"
  ClickPage ".look.calm"; $st = Probe
  Check "bấm ô Calm Workspace" ($st.settings.look -eq "calm") $st.settings.look
  Check "thanh bên đổi ngay" ((Note "lk" 'document.documentElement.dataset.look+" "+getComputedStyle(document.body).backgroundColor+" "+!!document.getElementById("look-css")') -like "calm*true") "$((Probe).test_notes.lk)"
  Check "góc trang 12 px" ((Corners) -match "12x12 hien=1") ""
  Shot "calm-1-cai-dat.jpg"
  Cmd 'page:document.querySelector("#memory").scrollIntoView({block:"start",behavior:"instant"})'; Start-Sleep 1; Shot "calm-1b-cai-dat-tab.jpg"
  if ($run.dark) { Cmd '{"cmd":"settings","patch":{"bar_top":true}}'; Start-Sleep 3 }

  # --- Thanh bên, tab ngủ, bảng RAM ---
  Cmd ('{"cmd":"activate","tab":' + $vn + '}'); Start-Sleep 5; MoveTo 900 60; Shot "calm-2-thanh-ben.jpg"
  "Chữ dòng RAM: $(Note 'mem' '$("#mem").innerText+" | tràn="+($("#mem .ml").scrollWidth-$("#mem .ml").clientWidth)')"
  Check "tab ngủ dùng mặt trăng" ((Note "mn" 'document.querySelectorAll(".tab.sleeping .zz.ice").length+" "+(sleepIcon()===ICON.moon)') -like "2 true") "$((Probe).test_notes.mn)"
  ClickSel "#mem"; Start-Sleep 1; Shot "calm-3-bang-ram.jpg"; ClickSel "#mem"
  # --- Menu ---
  Ui '(()=>{const t=document.querySelector(".tab.active");const r=t.getBoundingClientRect();t.dispatchEvent(new MouseEvent("contextmenu",{bubbles:true,cancelable:true,clientX:r.left+40,clientY:r.top+10}))})()'; Start-Sleep 1
  Shot "calm-4-menu.jpg"; Ui 'menu.hidden=true'
  # --- Thẻ xin quyền ---
  Cmd ('{"cmd":"new","url":"' + $base + '/quyen.html?geolocation"}'); Start-Sleep 3; PageClick; Start-Sleep 1
  $pr = (Probe).pops | Where-Object { $_.name -eq "dw-perm" }; Check "thẻ xin quyền vừa nội dung" ($pr.visible -and $pr.rect[3] -gt 60 -and $pr.rect[3] -le 130) "$($pr.rect -join ',')"
  Shot "calm-5-the-xin-quyen.jpg"; ClickSel ".card.perm .x"
  $q0 = IdOf (Probe) "*quyen.html*"; Cmd ('{"cmd":"close","tab":' + $q0 + '}'); Start-Sleep 1
  # --- Thanh lệnh ---
  Cmd ('{"cmd":"activate","tab":' + $wk + '}'); Start-Sleep 2; [Q]::SetForegroundWindow($h) | Out-Null
  [System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("in"); Start-Sleep 3
  "Nhóm gợi ý: $(Note 'sg' '[...$("#suggest").children].map(e=>e.className==="sg"?"["+e.textContent+"]":sugItems[+e.dataset.sug].type).join(" ")')"
  Shot "calm-6-thanh-lenh.jpg"
  [System.Windows.Forms.SendKeys]::SendWait("{DOWN}{DOWN}{DOWN}"); Start-Sleep 1; "Sau 3 lần mũi tên xuống: dòng $(Note 'ss' 'sugSel')"
  [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
  # --- Kéo tab ra trang, chia màn hình, viền trang đang tập trung ---
  Cmd ('{"cmd":"activate","tab":' + $vn + '}'); Start-Sleep 2
  DragToPage ('[data-tab="' + $wk + '"]') "calm-7-keo-tab.jpg"
  if (Card) { ClickSel ".card.perm .x"; Start-Sleep 1 }
  $st = Probe; Check "thả vào cạnh phải thì chia đôi" (@($st.split).Count -eq 2) "$($st.split -join ',')"
  Cmd '{"cmd":"split_keep_sidebar"}'; Start-Sleep 2; MoveTo 900 60; Start-Sleep 1
  $rg = Ring; Check "viền trang đang tập trung đủ 4 góc 4 cạnh" ($rg.Count -eq 8) "$($rg.Count) | $($rg -join ' ; ')"
  Shot "calm-8-chia-doi.jpg"; $np = RingPainted "calm-8-chia-doi.jpg"; Check "bốn cạnh viền vẽ ra thật trên màn hình" (-not $np) $np
  Cmd ('{"cmd":"activate","tab":' + $vn + '}'); Start-Sleep 2; $r2 = Ring
  Check "bấm sang trang kia thì viền đi theo" ($r2.Count -eq 8 -and ($r2 -join "") -ne ($rg -join "")) "$($r2 -join ' ; ')"
  Shot "calm-8b-trang-kia.jpg"
  # Đổi theme nhiều lần khi đang chia.
  $okn = $true
  foreach ($i in 1..6) { foreach ($l in "frost", "calm") { Cmd ('{"cmd":"settings","patch":{"look":"' + $l + '"}}'); Start-Sleep -Milliseconds 700; if (-not (Alive "đổi theme lượt $i")) { $okn = $false; break } }; if (-not $okn) { break } }
  Check "đổi theme 12 lần khi đang chia màn hình" $okn ""
  if (-not $okn) { continue }
  Start-Sleep 1; Check "sau đó góc và viền đúng của Calm" ((Ring).Count -eq 8 -and (Corners) -notmatch "8x8 hien=1") "$((Ring).Count), thẻ: $(Card)"
  # Đổi cỡ cửa sổ: viền đi theo trang.
  [Q]::MoveWindow($h, 20, 20, [int](1280 * $scale), [int](720 * $scale), $true) | Out-Null; Start-Sleep 2; $rs = Ring; Check "đổi cỡ cửa sổ thì viền theo" ($rs.Count -eq 8 -and ($rs -join "") -ne ($r2 -join "")) "$($rs -join ' ; ')"
  [Q]::MoveWindow($h, 20, 20, [int](1400 * $scale), [int](770 * $scale), $true) | Out-Null; Start-Sleep 2
  Cmd ('{"cmd":"split","tab":' + $gh + '}'); Start-Sleep 3; Cmd '{"cmd":"split_mode","mode":2}'; Start-Sleep 2; Shot "calm-9-chia-ba.jpg"
  Cmd ('{"cmd":"split","tab":' + $dt + '}'); Start-Sleep 5; MoveTo 900 60; Shot "calm-9b-chia-bon.jpg"; "Chia 4: $((Ring).Count) lớp viền, trang $(@((Probe).split).Count)"
  if (Card) { ClickSel ".card.perm .x"; Start-Sleep 1 }
  # Thẻ nổi trong lúc chia: viền không bao giờ đè lên thẻ.
  foreach ($t in @($vn, $wk, $dt)) { Cmd ('{"cmd":"activate","tab":' + $t + '}'); Start-Sleep 1
    Ui 'openBoost("https://vnexpress.net/")'; Start-Sleep 2; $rh = RingHit; Check "bảng nổi không bị viền đè (tab $t)" ($rh -eq 0) "đè $rh, viền $((Ring).Count) lớp, bảng: $(@((Probe).pops | Where-Object { $_.visible } | ForEach-Object { $_.name + '=' + ($_.rect -join ',') }) -join ' ')"
    if ($t -eq $vn) { Shot "calm-9c-bang-noi.jpg" }; Ui 'closeBoost()'; Start-Sleep 1 }
  Check "đóng bảng nổi thì viền trở lại" ((Ring).Count -eq 8) "$((Ring).Count)"
  Cmd '{"cmd":"unsplit"}'; Start-Sleep 2; Check "hết chia thì hết viền" ((Ring).Count -eq 0) ""
  # --- Tab mới, Thư viện, trang cảnh báo, mặt bàn, cột biểu tượng, thanh bên hẹp ---
  Cmd '{"cmd":"new"}'; Start-Sleep 4; [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 2; Shot "calm-10-tab-moi.jpg"
  Check "số RAM ở trang tab mới khớp thanh bên" ((Note "nt" '(()=>{const s=JSON.parse(sendNewtab.last).stat;const t=$("#mem").innerText;return t.includes(s.mb+" MB")&&(!s.asleep||t.includes(s.asleep+" tab ngủ"))})()') -eq "true") "$(Note 'nt2' '$("#mem").innerText+" | "+JSON.stringify(JSON.parse(sendNewtab.last).stat)')"
  Cmd '{"cmd":"open_library","section":"history"}'; Start-Sleep 3; Shot "calm-11-thu-vien.jpg"
  Cmd ('{"cmd":"activate","tab":' + $vn + '}'); Start-Sleep 2; Ui '__dw.toggleDesk()'; Start-Sleep 3; Shot "calm-12-mat-ban.jpg"; Ui 'closeDesk()'; Start-Sleep 1
  Cmd '{"cmd":"settings","patch":{"sidebar_icons":true}}'; Start-Sleep 2; MoveTo 900 60; Start-Sleep 1; Shot "calm-13-cot-bieu-tuong.jpg"; Cmd '{"cmd":"settings","patch":{"sidebar_icons":false,"sidebar_width":200}}'; Start-Sleep 2; Shot "calm-14-thanh-ben-hep.jpg"
  Cmd '{"cmd":"settings","patch":{"sidebar_width":264}}'
  [Q]::MoveWindow($h, 20, 20, [int](760 * $scale), [int](640 * $scale), $true) | Out-Null; Start-Sleep 2; Shot "calm-15-cua-so-hep.jpg"
  [Q]::MoveWindow($h, 20, 20, [int](1400 * $scale), [int](770 * $scale), $true) | Out-Null; Start-Sleep 2
  Ui 'S.downloads=[{id:1,name:"Deskway-Setup.exe",state:"running",received:52428800,total:142606336,speed:4194304,percent:37,path:""},{id:2,name:"bao-cao-thang-12.pdf",state:"done",received:1048576,total:1048576,path:"C:\\Users\\x\\Downloads\\bao-cao-thang-12.pdf"}];panelMode="downloads";$("#panel").hidden=false;renderDownloads()'; Start-Sleep 1; Shot "calm-16-tai-xuong.jpg"; Ui '$("#panel").hidden=true'
  # --- Bảng web bên cạnh (Zalo, chỉ mở trang đăng nhập) ---
  Cmd '{"cmd":"panel","index":0}'; Start-Sleep 22; MoveTo 700 60; Shot "calm-17-bang-zalo.jpg"; Cmd '{"cmd":"panel","index":0}'; Start-Sleep 1
  # --- Thẻ xin quyền để nguyên trong lúc mở Boost, mặt bàn, thu thanh bên, chia màn hình ---
  Cmd ('{"cmd":"new","url":"' + $base + '/quyen.html?geolocation"}'); Start-Sleep 3; PageClick; Start-Sleep 1; "Thẻ xin quyền: $(Card)"
  Ui 'openBoost("http://127.0.0.1/")'; Start-Sleep 1; Ui 'closeBoost()'; Ui '__dw.toggleDesk()'; Start-Sleep 2; Ui 'closeDesk()'; Start-Sleep 1
  foreach ($ic in "true", "false") { Cmd ('{"cmd":"settings","patch":{"sidebar_icons":' + $ic + '}}'); Start-Sleep 1 }
  Cmd ('{"cmd":"split","tab":' + $vn + '}'); Start-Sleep 2; $rh = RingHit; Check "thẻ xin quyền không bị viền đè" ($rh -eq 0) "đè $rh, viền $((Ring).Count) lớp"; Cmd '{"cmd":"unsplit"}'; Start-Sleep 1
  Cmd ('{"cmd":"close","tab":' + (IdOf (Probe) "*quyen.html*") + '}'); Start-Sleep 1
  # --- Hai cửa sổ, rồi mở lại vẫn nhớ theme ---
  Cmd '{"cmd":"new_window"}'; Start-Sleep 5
  Check "cửa sổ thứ hai cũng là Calm" ((Note "l2" 'document.documentElement.dataset.look') -eq "calm") "$((Probe).test_notes.l2), cửa sổ: $((Probe).test.windows)"
  foreach ($l in "frost", "calm", "frost", "calm") { Cmd ('{"cmd":"settings","patch":{"look":"' + $l + '"}}'); Start-Sleep 1 }
  Check "đổi theme khi có hai cửa sổ" (Alive "hai cửa sổ") ""
  "Lỗi JS thanh bên: $(Note 'errs' 'JSON.stringify(__dwErrs)')"
  Start-Sleep 6; Kill-Dw; Launch "$base/chu.html?9"
  Check "mở lại vẫn là Calm" ((Probe).settings.look -eq "calm" -and (Note "l3" 'document.documentElement.dataset.look') -eq "calm") ""
  Cmd '{"cmd":"settings","patch":{"look":"khong-co"}}'; Start-Sleep 1; Check "tên theme lạ thì về Frost" ((Note "l4" 'document.documentElement.dataset.look+" "+!!document.getElementById("look-css")') -eq "frost false") "$((Probe).test_notes.l4)"
  Cmd ('{"cmd":"activate","tab":' + (IdOf (Probe) "*chu.html?9") + '}'); Start-Sleep 2; Check "về Frost thì góc lại 8 px" ((Corners) -match "8x8 hien=1" -and (Corners) -notmatch "12x12 hien=1") ""
  Kill-Dw
  Get-ChildItem $out -Filter "stderr*" | ForEach-Object { Get-Content $_.FullName | Select-String "panic|FATAL|CHECK|không hiểu|deskway-js" | Select-Object -First 12 | ForEach-Object { "LOG $($_.Line)" } }
}
"THEME tổng: đúng $script:ok, sai $script:bad"
Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
exit 0
