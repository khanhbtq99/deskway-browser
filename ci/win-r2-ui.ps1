# Chỉ ở nhánh thử, không chặn: thẻ xin quyền, Dọn và hoàn tác, dải RAM, chia màn hình hẹp. Bấm bằng chuột thật.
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
$server = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList @("-m", "http.server", "8791", "--bind", "127.0.0.1", "--directory", $www)
$base = "http://127.0.0.1:8791"
$script:ok = 0; $script:bad = 0
function Check($name, $cond, $info) { if ($cond) { $script:ok++; "R2 OK   $name $info" } else { $script:bad++; "R2 SAI  $name $info" } }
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
function PermissionId {
  Cmd 'ui:send({cmd:"test_note",key:"permission_id",value:String((S.prompts||[]).find(p=>p.perms)?.id||"")})'
  (Probe).test_notes.permission_id
}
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

foreach ($run in @(
    @{ tag = "sang-100"; scale = 1.0; patch = '{"theme":"light","bar_top":false,"sidebar_width":264}' },
    @{ tag = "toi-125"; scale = 1.25; patch = '{"theme":"dark","bar_top":true,"sidebar_width":200}' })) {
  $tag = $run.tag; $scale = $run.scale
  "===== $tag ====="
  $out = Join-Path $env:RUNNER_TEMP "r2ui-$tag"; New-Item -ItemType Directory -Force $out | Out-Null
  $env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "r2ui-profile-$tag"
  # Thiết bị camera/micro giả trong CI, không dùng cờ tự cấp quyền (vẫn phải bấm thẻ thật).
  $env:DESKWAY_CHROMIUM_FLAGS = "--use-fake-device-for-media-stream"
  if ($scale -ne 1.0) { $env:DESKWAY_CHROMIUM_FLAGS += " --force-device-scale-factor=$scale" }
  Launch "$base/chu.html?1 $base/chu.html?2 $base/chu.html?3 $base/chu.html?4 $base/chu.html?5 $base/quyen.html?geolocation"
  Cmd ('{"cmd":"settings","patch":' + $run.patch + '}'); Start-Sleep 2
  $st = Probe
  "Cửa sổ: vùng trang $($st.active_view -join ','); cửa sổ con $(($st.pops | ForEach-Object { $_.name }) -join ',')"

  # --- Thẻ xin quyền ---
  $geo = IdOf $st "*geolocation"
  Cmd ('{"cmd":"activate","tab":' + $geo + '}'); Start-Sleep 2
  PageClick; Check "thẻ xin quyền hiện" (Card) ""
  $pr = (Probe).pops | Where-Object { $_.name -eq "dw-perm" }; Check "thẻ cao vừa nội dung" ($pr.rect[3] -gt 60 -and $pr.rect[3] -le 110) "$($pr.rect -join ',')"
  Shot "1-the-xin-quyen.jpg"
  ClickSel ".card.perm .x"; Start-Sleep 1
  Check "nút × đóng thẻ" (-not (Card)) ""
  $t = TitleOf (Probe) "*geolocation"; Check "bấm × thì trang vẫn được hỏi lại" ($t -eq "geolocation=prompt") $t
  PageClick; Check "lần sau trang hỏi lại" (Card) ""
  $permId = PermissionId; Check "có mã thẻ quyền thật" ([bool]$permId) "$permId"
  # Mô phỏng IPC cú bấm đến muộn: gửi từ chính thanh bên sau khi đổi tab.
  $otherTab = IdOf (Probe) "*chu.html?1"
  Cmd ('{"cmd":"activate","tab":' + $otherTab + '}'); Start-Sleep 1
  Check "đổi tab: thẻ quyền không hiện ở tab khác" (-not (Card)) ""
  if ($permId) {
    Cmd ('ui:send({cmd:"permission",id:' + $permId + ',allow:true,remember:true})')
    $st = Probe
    Check "cú bấm quyền cũ khác tab không cấp quyền" ((TitleOf $st "*geolocation") -eq "geolocation=prompt" -and @($st.settings.site_permissions.PSObject.Properties).Count -eq 0) ""
  }
  Cmd ('{"cmd":"activate","tab":' + $geo + '}'); Start-Sleep 1
  if (-not (Card)) { PageClick }
  Check "tab nguồn vẫn xin quyền" (Card) ""
  $permId = PermissionId
  # Cú bấm trễ từ cửa sổ cũ không được tự kích hoạt cửa sổ đó hay đổi quyền.
  Cmd '{"cmd":"new_window"}'; Start-Sleep 5
  $st = Probe
  $permissionWin = $st.test.cur_win
  Check "có cửa sổ thứ hai để thử thẻ quyền" ($st.test.windows -eq 2 -and $permissionWin -ne 0) "$permissionWin"
  if ($permId -and $permissionWin -ne 0) {
    Cmd ('uiw:0:send({cmd:"permission",id:' + $permId + ',allow:true,remember:true})')
    $st = Probe
    Check "IPC quyền cũ không đổi cửa sổ, không lưu quyền" ($st.test.cur_win -eq $permissionWin -and @($st.settings.site_permissions.PSObject.Properties).Count -eq 0) "$($st.test.cur_win)"
  }
  if ($permissionWin -ne 0) { Cmd ('{"cmd":"close_window","win":' + $permissionWin + '}'); Start-Sleep 3 }
  Cmd '{"cmd":"focus_window","win":0}'; [Q]::SetForegroundWindow($h) | Out-Null; Start-Sleep 2
  $st = Probe
  Check "về tab nguồn chưa bị cấp quyền bởi IPC cũ" ((TitleOf $st "*geolocation") -eq "geolocation=prompt") ""
  if (-not (Card)) { PageClick }
  # Chia 2 ô: vẫn cho bấm thẻ của tab đang hiện nhưng không được chọn.
  Cmd ('{"cmd":"split","tab":' + $otherTab + '}'); Start-Sleep 2
  Cmd ('{"cmd":"activate","tab":' + $otherTab + '}'); Start-Sleep 1
  Check "thẻ quyền của ô bên cạnh vẫn hiện khi chia" (Card) ""
  ClickSel ".card.perm .x"; Check "bấm thật đóng thẻ quyền trong chia" (-not (Card)) ""
  Cmd '{"cmd":"unsplit"}'; Start-Sleep 1
  Cmd ('{"cmd":"activate","tab":' + $geo + '}'); Start-Sleep 1
  PageClick; Check "xin quyền lại trước khi tải lại trang" (Card) ""
  $permId = PermissionId
  Cmd '{"cmd":"reload"}'; Start-Sleep 3
  Check "tải lại trang cũ: thẻ quyền cũ biến mất" (-not (Card)) ""
  if ($permId) {
    Cmd ('ui:send({cmd:"permission",id:' + $permId + ',allow:true,remember:true})')
    $st = Probe
    Check "cú bấm quyền cũ sau reload không cấp quyền" ((TitleOf $st "*geolocation") -eq "geolocation=prompt" -and @($st.settings.site_permissions.PSObject.Properties).Count -eq 0) ""
  }
  Cmd ('{"cmd":"close","tab":' + $geo + '}'); Start-Sleep 1
  # "Lần này": thử bằng quyền thông báo ở một địa chỉ khác (localhost). Vị trí thì Chromium còn hỏi thêm Windows, máy ảo không có.
  $lo = "http://localhost:8791/quyen.html?notifications"
  Cmd ('{"cmd":"new","url":"' + $lo + '"}'); Start-Sleep 3
  PageClick; ClickSel '.card.perm [data-allow="1"][data-remember="0"]'; Start-Sleep 1
  $t = TitleOf (Probe) "*localhost*"; Check "cho phép lần này" ($t -eq "notifications=granted") $t
  Cmd '{"cmd":"reload"}'; Start-Sleep 2; $t = TitleOf (Probe) "*localhost*"; Check "tải lại trang vẫn còn quyền" ($t -eq "notifications=granted") $t
  $l1 = IdOf (Probe) "*localhost*"; Cmd ('{"cmd":"close","tab":' + $l1 + '}'); Start-Sleep 2
  Cmd ('{"cmd":"new","url":"' + $lo + '"}'); Start-Sleep 3
  $t = TitleOf (Probe) "*localhost*"; Check "đóng tab rồi mở lại: phải hỏi lại" ($t -eq "notifications=prompt") $t
  $l1 = IdOf (Probe) "*localhost*"; Cmd ('{"cmd":"close","tab":' + $l1 + '}'); Start-Sleep 1
  Cmd ('{"cmd":"new","url":"' + $base + '/quyen.html?notifications"}'); Start-Sleep 3
  PageClick; Check "thẻ thông báo hiện" (Card) ""
  Shot "2-the-thong-bao.jpg"
  ClickSel '.card.perm [data-allow="0"][data-remember="1"]'; Start-Sleep 1
  $t = TitleOf (Probe) "*notifications"; Check "chặn" ($t -eq "notifications=denied") $t
  $o = ((Probe).settings.site_permissions.PSObject.Properties | Select-Object -First 1).Name; "origin đã nhớ: $o"
  Cmd ('{"cmd":"site_perm_forget","origin":"' + $o + '"}'); Start-Sleep 1
  $t = TitleOf (Probe) "*notifications"; Check "Quên thì trang được hỏi lại" ($t -eq "notifications=prompt") $t
  # Chromium không hỏi lần hai trong cùng một lượt mở trang, nên tải lại trước.
  Cmd '{"cmd":"reload"}'; Start-Sleep 3
  PageClick; ClickSel '.card.perm [data-allow="1"][data-remember="1"]'; Start-Sleep 1
  $nt = IdOf (Probe) "*notifications"; Cmd ('{"cmd":"close","tab":' + $nt + '}'); Start-Sleep 1
  Cmd ('{"cmd":"new","url":"' + $base + '/quyen.html?notifications"}'); Start-Sleep 3
  $t = TitleOf (Probe) "*notifications"; Check "luôn cho phép: mở lại vẫn còn" ($t -eq "notifications=granted") $t
  # Không gian riêng tư dùng context khác: quyền mới không được ghi vào cấu hình.
  # Dùng vị trí; Chromium có thể chặn thông báo riêng tư ngay từ đầu.
  $st = Probe; $permissionSpace = $st.test.active_space
  $rememberedBefore = ($st.settings.site_permissions | ConvertTo-Json -Compress)
  Cmd '{"cmd":"space_private"}'; Start-Sleep 3
  $privateSpace = (Probe).test.active_space
  Cmd ('{"cmd":"new","url":"' + $base + '/quyen.html?geolocation"}'); Start-Sleep 3
  $t = TitleOf (Probe) "*geolocation"; Check "vị trí riêng tư chưa cấp quyền" ($t -eq "geolocation=prompt") $t
  PageClick; Check "riêng tư hiện thẻ quyền riêng" (Card) ""
  ClickSel '.card.perm [data-allow="0"][data-remember="1"]'; Start-Sleep 1
  $st = Probe; $t = TitleOf $st "*geolocation"
  Check "chặn riêng tư không đổi quyền ngoài" ($t -eq "geolocation=denied" -and ($st.settings.site_permissions | ConvertTo-Json -Compress) -eq $rememberedBefore) $t
  Cmd ('{"cmd":"space_remove","space":' + $privateSpace + '}'); Start-Sleep 2
  Cmd ('{"cmd":"space_switch","space":' + $permissionSpace + '}'); Start-Sleep 2
  $t = TitleOf (Probe) "*notifications"; Check "ngoài riêng tư quyền cũ vẫn còn" ($t -eq "notifications=granted") $t
  foreach ($x in @("*notifications", "*geolocation")) { $id = IdOf (Probe) $x; if ($id) { Cmd ('{"cmd":"close","tab":' + $id + '}') } }

  # Đường MediaAccessCallback khác quyền vị trí/thông báo: thiết bị giả, xin camera+micro thật.
  Cmd ('{"cmd":"new","url":"' + $base + '/quyen.html?media"}'); Start-Sleep 3
  $media = IdOf (Probe) "*quyen.html?media"
  PageClick; Check "camera/micro hiện thẻ quyền" (Card) ""
  $permId = PermissionId; Check "camera/micro có mã thẻ thật" ([bool]$permId) "$permId"
  $rememberedBefore = ((Probe).settings.site_permissions | ConvertTo-Json -Compress)
  Cmd ('{"cmd":"activate","tab":' + $otherTab + '}'); Start-Sleep 1
  if ($permId) { Cmd ('ui:send({cmd:"permission",id:' + $permId + ',allow:true,remember:true})') }
  $st = Probe; $t = TitleOf $st "*quyen.html?media"
  Check "cú bấm camera/micro cũ không cấp hoặc lưu quyền" ($t -ne "media=granted" -and ($st.settings.site_permissions | ConvertTo-Json -Compress) -eq $rememberedBefore) $t
  Cmd ('{"cmd":"activate","tab":' + $media + '}'); Start-Sleep 1
  if (-not (Card)) { PageClick }
  Check "về tab camera/micro: thẻ hiện" (Card) ""
  ClickSel '.card.perm [data-allow="1"][data-remember="0"]'; Start-Sleep 2
  $t = TitleOf (Probe) "*quyen.html?media"; Check "bấm thật cấp camera/micro một lần" ($t -eq "media=granted") $t
  Cmd ('{"cmd":"close","tab":' + $media + '}'); Start-Sleep 1

  # --- Dọn và hoàn tác ---
  $st = Probe; $i2 = IdOf $st "*chu.html?2"; $i3 = IdOf $st "*chu.html?3"; $i4 = IdOf $st "*chu.html?4"; $i1 = IdOf $st "*chu.html?1"; $i5 = IdOf $st "*chu.html?5"
  Cmd ('{"cmd":"group","tabs":[' + $i2 + ',' + $i3 + '],"name":"Đọc sau"}'); Start-Sleep 1
  foreach ($x in @($i1, $i2, $i3, $i5, $i4)) { Cmd ('{"cmd":"activate","tab":' + $x + '}'); Start-Sleep 1 }
  Start-Sleep 7
  $before = Shape (Probe); "Trước khi dọn: $before"
  Shot "3-truoc-khi-don.jpg"
  $c = Center ".space-name"; MoveTo $c[0] $c[1]; ClickSel ".clear-btn"; Start-Sleep 1
  $a = Shape (Probe); Check "Dọn chỉ đóng tab lẻ" ($a -eq "[$i2 $i3]") $a
  Shot "4-vua-don.jpg"
  ClickSel "#undo button"; Start-Sleep 1
  $st = Probe; $a = Shape $st; Check "Hoàn tác về đúng chỗ" ($a -eq $before) $a
  Check "Tab đang xem trở lại" ($st.active -eq $i4) "$($st.active)"
  Shot "5-hoan-tac.jpg"
  [Q]::SetForegroundWindow($h) | Out-Null
  Key 0x4B -ctrl -shift; Start-Sleep 1; $a = Shape (Probe); Check "Ctrl+Shift+K dọn" ($a -eq "[$i2 $i3]") $a
  Key 0x54 -ctrl -shift; Start-Sleep 1; $a = Shape (Probe); Check "Ctrl+Shift+T mở lại cả đợt" ($a -eq $before) $a
  # Thanh bên thu gọn: dọn bằng phím thì thanh bên hiện ra một lúc có nút Hoàn tác.
  MoveTo 900 500
  Cmd '{"cmd":"settings","patch":{"compact":true}}'; Start-Sleep 2; [Q]::SetForegroundWindow($h) | Out-Null
  Key 0x4B -ctrl -shift; Start-Sleep 1; Shot "6-don-khi-thu-gon.jpg"
  ClickSel "#undo button"; Start-Sleep 1; $a = Shape (Probe); Check "Hoàn tác khi thanh bên thu gọn" ($a -eq $before) $a
  MoveTo 900 500; Cmd '{"cmd":"settings","patch":{"compact":false}}'; Start-Sleep 2

  # --- Dải RAM ---
  foreach ($x in @($i1, $i5)) { Cmd ('{"cmd":"activate","tab":' + $x + '}'); Start-Sleep 1 }
  Cmd ('{"cmd":"activate","tab":' + $i4 + '}'); Start-Sleep 7
  foreach ($x in @($i1, $i5)) { Cmd ('{"cmd":"sleep","tab":' + $x + '}') }
  Start-Sleep 6
  $st = Probe; $sv = @(Tabs $st | Where-Object { $_.savedMb -gt 0 } | ForEach-Object { $_.savedMb })
  Check "Dải RAM biết đã đỡ bao nhiêu" ($sv.Count -ge 2) "$($sv -join ' + ') MB, tổng đang giữ $($st.mem_total) MB"
  Cmd 'ui:send({cmd:"test_note",key:"mem",value:$("#mem").innerText+" | tràn="+($("#mem .ml").scrollWidth-$("#mem .ml").clientWidth)})'
  "Chữ trên dải RAM: $((Probe).test_notes.mem)"
  Shot "7-dai-ram.jpg"

  # --- Chia màn hình hẹp ---
  Cmd ('{"cmd":"activate","tab":' + $i2 + '}'); $w0 = (Probe).active_view[2]
  Cmd ('{"cmd":"split","tab":' + $i3 + '}'); Start-Sleep 3; MoveTo 700 60
  # Biểu tượng cột hẹp nằm thẳng hàng: tâm mọi biểu tượng tab lệch nhau không quá 1 px.
  Cmd 'ui:send({cmd:"test_note",key:"cot",value:JSON.stringify([...document.querySelectorAll(".tab .fav, .pn img, .new-tab svg")].map(e=>{const r=e.getBoundingClientRect();return Math.round(r.x+r.width/2)}))})'
  $cot = (Probe).test_notes.cot | ConvertFrom-Json; Check "Cột biểu tượng thẳng hàng" ((($cot | Measure-Object -Maximum).Maximum - ($cot | Measure-Object -Minimum).Minimum) -le 1) ($cot -join ",")
  $st = Probe; "Chia: thu thanh bên $($st.splitFold), có vách $($st.splitDiv), trang $($st.active_view -join ',') (một trang: $w0)"
  $narrow = ((1400 - $st.settings.sidebar_width - 16) / 2) -lt 600
  Check "Thanh bên tự thu khi trang dưới 600" ($st.splitFold -eq $narrow) "trang giờ rộng $($st.active_view[2])"
  $dv = $st.pops | Where-Object { $_.name -eq "dw-div" }; Check "Vách nằm giữa hai trang" ($dv.visible -and $dv.rect[2] -eq 8) "$($dv.rect -join ',')"
  Shot "8-chia-doi.jpg"
  $wb = $st.active_view[2]; $x0 = $dv.rect[0] + 4; $y0 = $dv.rect[1] + 300
  MoveTo $x0 $y0; Start-Sleep -Milliseconds 300; Down; for ($i = 1; $i -le 15; $i++) { $q2 = Pt ($x0 - 10 * $i) $y0; [Q]::SetCursorPos($q2[0], $q2[1]) | Out-Null; Start-Sleep -Milliseconds 40 }; Shot "9-dang-keo-vach.jpg"; Up; Start-Sleep 1
  $st = Probe; Check "Kéo vách sang trái 150" ([math]::Abs($st.active_view[2] - $wb - 150) -le 4) "trang phải $wb -> $($st.active_view[2])"
  $dv = $st.pops | Where-Object { $_.name -eq "dw-div" }
  MoveTo ($dv.rect[0] + 4) $y0; Down; Up; Start-Sleep -Milliseconds 80; Down; Up; Start-Sleep 1
  $st = Probe; Check "Bấm đúp thì bằng nhau" ([math]::Abs($st.active_view[2] - $wb) -le 2) "$($st.active_view[2])"
  # Bấm phím sau khi kéo vách: bàn phím vẫn về trang.
  if ($st.splitFold) {
    if (-not $st.settings.bar_top) {
      # Cột biểu tượng vẫn thu nhỏ được cửa sổ bằng chuột, nút không chạy mất vì thanh bên bung ra.
      ClickSel '.wc .min'; Start-Sleep 1; $r = New-Object Q+RECT; [Q]::GetWindowRect($h, [ref]$r) | Out-Null
      Check "Cột hẹp: bấm nút thu nhỏ cửa sổ" ($r.L -lt -10000) "$($r.L)"
      [Q]::ShowWindow($h, 9) | Out-Null; Start-Sleep 2; [Q]::SetForegroundWindow($h) | Out-Null; MoveTo 900 400; Start-Sleep 1
    }
    MoveTo 30 400; Start-Sleep 1; Shot "10-re-chuot-vao-cot-hep.jpg"
    ClickSel '.foot [data-act="compact"]'; Start-Sleep 1; MoveTo 900 60
    $st = Probe; Check "Giữ thanh bên mở" (-not $st.splitFold) "trang rộng $($st.active_view[2])"
    Shot "11-giu-thanh-ben.jpg"
  }
  Cmd '{"cmd":"split_mode","mode":1}'; Start-Sleep 2
  $st = Probe; $dv = $st.pops | Where-Object { $_.name -eq "dw-div" }; Check "Chia hàng: vách nằm ngang" ($dv.rect[3] -eq 8) "$($dv.rect -join ',')"
  Cmd '{"cmd":"split_mode","mode":0}'; Cmd '{"cmd":"unsplit"}'; Start-Sleep 2
  $st = Probe; $dv = $st.pops | Where-Object { $_.name -eq "dw-div" }
  Check "Hết chia: thanh bên và trang như cũ" ((-not $st.splitFold) -and (-not $dv.visible) -and $st.active_view[2] -eq $w0) "$($st.active_view[2])"

  # --- Tắt đột ngột khi còn quyền "lần này" ---
  Cmd ('{"cmd":"new","url":"' + $lo + '"}'); Start-Sleep 3; PageClick
  ClickSel '.card.perm [data-allow="1"][data-remember="0"]'; Start-Sleep 2
  $t = TitleOf (Probe) "*localhost*"; Check "Trước khi tắt đột ngột: đang được phép" ($t -eq "notifications=granted") $t
  Cmd 'ui:send({cmd:"test_note",key:"errs",value:JSON.stringify(__dwErrs)})'; "Lỗi JS thanh bên: $((Probe).test_notes.errs)"
  Start-Sleep 28  # Chromium ghi quyền xuống đĩa chậm vài giây; chờ để chắc nó đã nằm trên đĩa.
  Kill-Dw
  Launch $lo
  $g = @(Tabs (Probe) | Where-Object { $_.url -like "*localhost*" -and -not $_.sleeping } | Select-Object -Last 1).title
  Check "Tắt đột ngột rồi mở lại: phải hỏi lại" ($g -eq "notifications=prompt") $g
  Check "Deskway còn chạy" (-not $p.HasExited) ""
  Kill-Dw
  Get-ChildItem $out -Filter "stderr*" | ForEach-Object { Get-Content $_.FullName | Select-String "panic|deskway-perm|FATAL|CHECK" | Select-Object -First 12 | ForEach-Object { "LOG $($_.Line)" } }
}
"R2 tổng: đúng $script:ok, sai $script:bad"
Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
exit 0
