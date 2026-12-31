# Kiểm tra tự động trên Windows các tính năng chưa thử bằng tay: điều khiển Deskway qua file lệnh (chỉ khi chạy thử),
# kết hợp bàn phím, chuột thật. Gọi từ win-ui.ps1 khi Deskway đang mở: cần $out, $h, $r, $p, $exe, hàm Click, Shot.
function Cmd($line) { Add-Content -Path (Join-Path $out "cmds.jsonl") -Value $line -Encoding utf8; Start-Sleep -Milliseconds 900 }
function Probe { Remove-Item (Join-Path $out "state.json") -ErrorAction SilentlyContinue; Cmd "probe"; Start-Sleep 1; Get-Content (Join-Path $out "state.json") -Raw -Encoding utf8 | ConvertFrom-Json }
function TabsOf($st) { $l = @(); foreach ($t in $st.space.pinned) { $l += $t }; foreach ($it in $st.space.items) { if ($it.kind -eq "tab") { $l += $it.tab } else { foreach ($t in $it.tabs) { $l += $t } } }; $l }
$base = "http://127.0.0.1:8770/test-pages"
# Mỗi phép thử có kết quả mong đợi: in "KIỂM-ĐẠT" hay "KIỂM-SAI", và cuối bài SAI nào cũng làm bài hỏng.
$script:sai = 0
function Expect($name, $ok) { if ($ok) { "  KIỂM-ĐẠT $name" } else { $script:sai++; "  KIỂM-SAI $name" } }
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 1
[W]::GetWindowRect($h, [ref]$r) | Out-Null

# 1. Đăng nhập riêng lưu trên đĩa: cookie ở không gian thường không sang không gian có đăng nhập riêng.
$st = Probe
$sp0 = $st.test.active_space
Cmd ('{"cmd":"go","text":"' + $base + '/cookie.html?set"}'); Start-Sleep 3
Cmd '{"cmd":"space_add","name":"Thử riêng","icon":"","color":"teal"}'; Start-Sleep 1
$st = Probe
$sp1 = $st.test.active_space
Cmd ('{"cmd":"space_profile","space":' + $sp1 + ',"own":true}'); Start-Sleep 1
# Không gian mới chưa có tab nên đang mở tab ghim dùng chung (luôn ở hồ sơ chung): mở tab mới của chính không gian này.
Cmd ('{"cmd":"new","url":"' + $base + '/cookie.html"}')
# Hồ sơ riêng tạo mới trên đĩa nên trang có thể tải chậm: chờ tới 15 giây.
for ($i = 0; $i -lt 15; $i++) {
  Start-Sleep 1; $st = Probe
  $c1 = TabsOf $st | Where-Object { $_.url -like "*cookie.html" } | Select-Object -First 1
  if ($c1.title -like "cookie:*") { break }
}
$t1 = $c1.title
"KIỂM-1 chi tiết: tab $($c1.id), không gian đang xem $($st.test.active_space) (cần $sp1), đang tải $($c1.loading), ngủ $($c1.sleeping), đang xem $($st.active), địa chỉ $($c1.url)"
Shot "kiem-1-dang-nhap-rieng.jpg"
Cmd 'page:document.title="js-chay:"+document.readyState+":"+location.href'; Start-Sleep 1
"KIỂM-1 trang có chạy JS: '$((TabsOf (Probe) | Where-Object { $_.url -like "*cookie.html" } | Select-Object -First 1).title)'"
"KIỂM-1 nhật ký Chromium: $((Get-Content (Join-Path $env:DESKWAY_PROFILE 'deskway.log') -Tail 40 -ErrorAction SilentlyContinue | Where-Object { $_ -match 'ERROR|WARNING|FATAL|rofile|equest' } | Select-Object -Last 12) -join ' / ')"
"KIỂM-1 trình duyệt của tab: $(((Probe).live_browser | Where-Object { $_[0] -eq $c1.id } | ForEach-Object { $_[1] }) -join ',') (-1 là CEF chưa tạo)"
Start-Sleep 30; $st = Probe; $c1b = TabsOf $st | Where-Object { $_.id -eq $c1.id }
"KIỂM-1 sau 45 giây: tiêu đề '$($c1b.title)', đang tải $($c1b.loading), trình duyệt $((($st.live_browser | Where-Object { $_[0] -eq $c1.id }) | ForEach-Object { $_[1] }) -join ',')"
Cmd '{"cmd":"reload"}'; Start-Sleep 8; $c1c = TabsOf (Probe) | Where-Object { $_.id -eq $c1.id }
"KIỂM-1 sau khi tải lại: tiêu đề '$($c1c.title)', đang tải $($c1c.loading)"
"KIỂM-1 tệp trong hồ sơ riêng: $((Get-ChildItem (Join-Path $env:DESKWAY_PROFILE "User Data\Space-kg$sp1") -ErrorAction SilentlyContinue | Select-Object -First 20 | ForEach-Object { $_.Name }) -join ', ')"
"KIỂM-1 đăng nhập riêng: tab ở không gian riêng thấy '$t1' (đúng là cookie:trong); thư mục hồ sơ có trên đĩa: $(Test-Path (Join-Path $env:DESKWAY_PROFILE "User Data\Space-kg$sp1"))"
Expect "1 đăng nhập riêng: không thấy cookie của không gian thường" ($t1 -like "*cookie:trong")
Cmd ('{"cmd":"space_switch","space":' + $sp0 + '}'); Start-Sleep 1
Cmd ('{"cmd":"go","text":"' + $base + '/cookie.html"}'); Start-Sleep 3
$st = Probe
$t0 = (TabsOf $st | Where-Object { $_.url -like "*cookie.html" } | Select-Object -First 1).title
"KIỂM-1b không gian thường vẫn thấy cookie: '$t0' (đúng là cookie:dw=1)"
Expect "1b không gian thường vẫn thấy cookie" ($t0 -like "*cookie:dw=1")

# 2. Cho cả không gian ngủ.
Cmd ('{"cmd":"new","url":"' + $base + '/article.html?k=2"}'); Start-Sleep 2
Cmd ('{"cmd":"new","url":"' + $base + '/links.html?k=2"}'); Start-Sleep 2
$st = Probe; $before = $st.test.live.Count
Cmd ('{"cmd":"sleep_space","space":' + $sp0 + ',"others":false}'); Start-Sleep 2
$st = Probe; $after = $st.test.live.Count
"KIỂM-2 cho không gian ngủ: tab đang chạy $before -> $after"
Expect "2 cho không gian ngủ" ($after -lt $before)

# 3. Ctrl+lăn chuột trên thanh bên đổi không gian.
$st = Probe; $a0 = $st.test.active_space
[W]::SetCursorPos(($r.L + 200), ($r.T + 400)) | Out-Null; Start-Sleep 0.5
[W]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 100
[W]::mouse_event(0x0800, 0, 0, [uint32]4294967176, [UIntPtr]::Zero); Start-Sleep -Milliseconds 300
[W]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero); Start-Sleep 2
$st = Probe
"KIỂM-3 Ctrl+lăn chuột: không gian $a0 -> $($st.test.active_space)"
Expect "3 Ctrl+lăn chuột đổi không gian" ($st.test.active_space -ne $a0)
Cmd ('{"cmd":"space_switch","space":' + $sp0 + '}'); Start-Sleep 1

# 4. Phím xem nhanh Alt: Alt+bấm liên kết mở Glance.
Cmd '{"cmd":"settings","patch":{"glance_key":"alt"}}'
Cmd ('{"cmd":"go","text":"' + $base + '/links.html"}'); Start-Sleep 3
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
[W]::SetCursorPos(($r.L + 520), ($r.T + 90)) | Out-Null; Start-Sleep 0.3
[W]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 100
[W]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 100
[W]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero); Start-Sleep 3
$st = Probe
"KIỂM-4 Alt+bấm liên kết: khung xem nhanh = '$($st.peek)'"
Expect "4 Alt+bấm mở xem nhanh" ([bool]$st.peek)
Shot "kiem-4-alt-xem-nhanh.jpg"
Cmd '{"cmd":"peek_close"}'
Cmd '{"cmd":"settings","patch":{"glance_key":"shift"}}'

# 5. Tab ghim về trang đã ghim.
$st = Probe
$pin = $st.space.pinned | Select-Object -First 1
if ($pin) {
  Cmd ('{"cmd":"activate","tab":' + $pin.id + '}'); Start-Sleep 2
  Cmd ('{"cmd":"go","text":"' + $base + '/links.html?lac=1"}'); Start-Sleep 3
  $st = Probe; $moved = ($st.space.pinned | Where-Object { $_.id -eq $pin.id }).url
  Cmd ('{"cmd":"pin_url","tab":' + $pin.id + ',"reset":true}'); Start-Sleep 3
  $st = Probe; $back = ($st.space.pinned | Where-Object { $_.id -eq $pin.id })
  "KIỂM-5 tab ghim: đi sang '$moved', về lại '$($back.url)', trang ghim '$($back.pinUrl)'"
  Expect "5 tab ghim về trang ghim" ($back.url -eq $back.pinUrl -and $moved -ne $back.url)
} else { "KIỂM-5 không có tab ghim" }

# 6. Ctrl+Tab theo lần dùng gần nhất.
Cmd '{"cmd":"settings","patch":{"ctrl_tab_recent":true}}'
$st = Probe
$ids = @(TabsOf $st | Where-Object { -not $_.pinned } | ForEach-Object { $_.id } | Select-Object -Last 3)
if ($ids.Count -ge 3) {
  foreach ($i in $ids) { Cmd ('{"cmd":"activate","tab":' + $i + '}') }
  [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
  [System.Windows.Forms.SendKeys]::SendWait("^{TAB}"); Start-Sleep 2
  $st = Probe
  "KIỂM-6 Ctrl+Tab gần nhất: mở lần lượt $($ids -join ','), sau Ctrl+Tab đang ở $($st.active) (đúng là $($ids[1]))"
  Expect "6 Ctrl+Tab về tab vừa dùng" ("$($st.active)" -eq "$($ids[1])")
} else { "KIỂM-6 không đủ tab" }
Cmd '{"cmd":"settings","patch":{"ctrl_tab_recent":false}}'

# 7. Đổi phím tắt: Tab mới thành Ctrl+Shift+Y.
$st = Probe; $n0 = (TabsOf $st).Count
Cmd '{"cmd":"settings","patch":{"keys":{"new_tab":"Ctrl+Shift+Y"}}}'; Start-Sleep 1
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
# Tab mới mở thanh lệnh (như Zen): gõ địa chỉ rồi Enter mới thành tab.
[System.Windows.Forms.SendKeys]::SendWait("^+y"); Start-Sleep 1.5
[System.Windows.Forms.SendKeys]::SendWait("127.0.0.1:8770/test-pages/links.html?phim=1"); Start-Sleep 0.5
[System.Windows.Forms.SendKeys]::SendWait("{ENTER}"); Start-Sleep 2.5
$st = Probe; $n1 = (TabsOf $st).Count
"KIỂM-7 phím tắt đổi: số tab $n0 -> $n1"
Expect "7 phím tắt đã đổi mở được tab" ($n1 -eq $n0 + 1)
Cmd '{"cmd":"settings","patch":{"keys":{}}}'
Start-Sleep 1
# 7b. Phím mặc định có Ctrl+Alt (chia lưới Ctrl+Alt+G) có ăn không.
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
[System.Windows.Forms.SendKeys]::SendWait("^%g"); Start-Sleep 2
$st = Probe
"KIỂM-7b Ctrl+Alt+G: chia màn hình = '$($st.split -join ',')', kiểu $($st.splitMode)"
Expect "7b Ctrl+Alt+G chia màn hình" (@($st.split).Count -ge 2)
Cmd '{"cmd":"unsplit"}'

# 8. Mở cùng Windows.
Cmd '{"cmd":"settings","patch":{"launch_on_login":true}}'; Start-Sleep 1
$run = (Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -ErrorAction SilentlyContinue).PSObject.Properties | Where-Object { $_.Name -like "*Deskway*" } | ForEach-Object { "$($_.Name)=$($_.Value)" }
"KIỂM-8 mở cùng Windows: $run"
Expect "8 bật mở cùng Windows" ([bool]$run)
Cmd '{"cmd":"settings","patch":{"launch_on_login":false}}'; Start-Sleep 1
$run2 = (Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -ErrorAction SilentlyContinue).PSObject.Properties | Where-Object { $_.Name -like "*Deskway*" }
"KIỂM-8b tắt lại thì gỡ: $(-not $run2)"
Expect "8b tắt mở cùng Windows" (-not $run2)

# 9. Gợi ý tìm kiếm khi gõ.
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("thoi tiet ha"); Start-Sleep 3
Shot "kiem-9-goi-y-tim-kiem.jpg"
"KIỂM-9 gợi ý tìm kiếm: $((Select-String -Path (Join-Path $out "stderr.txt") -Pattern "deskway-suggest" | Select-Object -Last 3 | ForEach-Object { $_.Line }) -join ' / ')"
Expect "9 có gợi ý tìm kiếm" (@(Select-String -Path (Join-Path $out "stderr.txt") -Pattern "deskway-suggest").Count -gt 0)
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1

# 10. Đổi chỗ trang khi chia màn hình (lệnh mà kéo thả trong thanh bên gửi).
$st = Probe
$ids = @(TabsOf $st | Where-Object { -not $_.pinned } | ForEach-Object { $_.id } | Select-Object -Last 2)
if ($ids.Count -ge 2) {
  Cmd ('{"cmd":"activate","tab":' + $ids[0] + '}')
  Cmd ('{"cmd":"split","tab":' + $ids[1] + '}'); Start-Sleep 2
  $st = Probe; $s0 = $st.split -join ','
  Cmd ('{"cmd":"split_swap","a":' + $ids[1] + ',"b":' + $ids[0] + '}'); Start-Sleep 2
  $st = Probe; $s1 = $st.split -join ','
  "KIỂM-10 đổi chỗ trang chia: $s0 -> $s1"
  Expect "10 đổi chỗ trang chia" ($s1 -and $s0 -ne $s1)
  Shot "kiem-10-doi-cho-chia.jpg"
  Cmd '{"cmd":"unsplit"}'
}

# 11. Bảng thông tin trang.
Cmd ('{"cmd":"go","text":"' + $base + '/article.html?si=1"}'); Start-Sleep 3
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("thong tin trang"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("{DOWN}{ENTER}"); Start-Sleep 2
Shot "kiem-11-thong-tin-trang.jpg"

# 12. Kéo cửa sổ: ở hàng trên thanh bên (vùng kéo của trang thanh bên) và ở dải hở phía trên trang.
function DragFrom($x, $y) {
  [W]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 200
  [W]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 200
  for ($i = 1; $i -le 10; $i++) { [W]::SetCursorPos(($x + 8 * $i), ($y + 5 * $i)) | Out-Null; Start-Sleep -Milliseconds 40 }
  [W]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 1
}
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
if ([W]::IsZoomed($h)) { [W]::ShowWindow($h, 9) | Out-Null; Start-Sleep 1 }
[W]::GetWindowRect($h, [ref]$r) | Out-Null; $l0 = $r.L; $t0 = $r.T
DragFrom ($r.L + 250) ($r.T + 22)
[W]::GetWindowRect($h, [ref]$r) | Out-Null
"KIỂM-12a kéo ở hàng trên thanh bên: cửa sổ dời ($($r.L - $l0), $($r.T - $t0))"
Expect "12a kéo cửa sổ ở hàng trên thanh bên" (($r.L - $l0) -ne 0 -or ($r.T - $t0) -ne 0)
$l0 = $r.L; $t0 = $r.T
DragFrom ($r.L + 700) ($r.T + 3)
[W]::GetWindowRect($h, [ref]$r) | Out-Null
"KIỂM-12b kéo ở dải trên trang: cửa sổ dời ($($r.L - $l0), $($r.T - $t0))"
Expect "12b kéo cửa sổ ở dải trên trang" (($r.L - $l0) -ne 0 -or ($r.T - $t0) -ne 0)

# 13. Đảo lồng nhau: tạo đảo con trong một đảo có sẵn, xem đảo con có ghi đảo cha và nằm trong đảo cha.
$st = Probe
$isl = @($st.space.items | Where-Object { $_.kind -ne "tab" })
if ($isl.Count -ge 1) {
  $pid13 = $isl[0].id
  Cmd ('{"cmd":"island_child","island":' + $pid13 + '}'); Start-Sleep 2
  $st = Probe
  $kids = @($st.space.items | Where-Object { $_.kind -ne "tab" -and $_.parent -eq $pid13 })
  "KIỂM-13 đảo con: đảo cha $pid13 có $($kids.Count) đảo con"
  Expect "13 tạo đảo con" ($kids.Count -ge 1)
  Shot "kiem-13-dao-con.jpg"
  if ($kids.Count -ge 1) { Cmd ('{"cmd":"island_parent","island":' + $kids[0].id + '}'); Start-Sleep 1; $st = Probe; "KIỂM-13b tách ra: còn $(@($st.space.items | Where-Object { $_.kind -ne 'tab' -and $_.parent -eq $pid13 }).Count) đảo con" }
} else { "KIỂM-13 đảo con: không có đảo nào để thử" }

# 14. Kiểm tra chính tả: gõ chữ sai vào ô nhập, chuột phải xem gợi ý (từ điển Chromium tự tải lần đầu).
# Đóng menu còn mở (bài trước có thể để lại), rồi bấm vào ô nhập trong trang (bên phải thanh bên).
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.3
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 0.3
Cmd ('{"cmd":"new","url":"' + $base + '/spell.html"}'); Start-Sleep 6
$st = Probe; $sw = [int]$st.settings.sidebar_width; if ($st.settings.compact -or $st.settings.sidebar_icons) { $sw = 60 }
[W]::GetWindowRect($h, [ref]$r) | Out-Null
"KIỂM-14 vị trí: cửa sổ ($($r.L),$($r.T)), thanh bên $sw"
[W]::SetCursorPos(($r.L + $sw + 60), ($r.T + 50)) | Out-Null
[W]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 0.5
[System.Windows.Forms.SendKeys]::SendWait("helo wrold tieng viet ngừoi "); Start-Sleep 4
[W]::mouse_event(0x0008, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(0x0010, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 1.5
Shot "kiem-14-chinh-ta.jpg"
[System.Windows.Forms.SendKeys]::SendWait("{ESC}")
"KIỂM-14 chính tả: xem ảnh kiem-14 (chữ sai gạch chân, menu có gợi ý sửa)"

# 15. Thanh bên thu gọn hiện thoáng khi đổi tab bằng Ctrl+Tab.
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 0.3
[W]::GetWindowRect($h, [ref]$r) | Out-Null; [W]::SetCursorPos(($r.R - 80), ($r.B - 80)) | Out-Null
Cmd '{"cmd":"settings","patch":{"compact":true}}'; Start-Sleep 3
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
[System.Windows.Forms.SendKeys]::SendWait("^{TAB}"); Start-Sleep 0.4
Shot "kiem-15-hien-thoang.jpg"
Start-Sleep 2
Shot "kiem-15b-sau-khi-an.jpg"
Cmd '{"cmd":"settings","patch":{"compact":false}}'; Start-Sleep 1
"KIỂM-15 hiện thoáng: xem ảnh kiem-15 (đang hiện) và kiem-15b (đã ẩn)"

# 16. Thanh lệnh nổi giữa màn hình khi thanh bên thu gọn.
Cmd '{"cmd":"settings","patch":{"compact":true}}'; Start-Sleep 2
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
[W]::GetWindowRect($h, [ref]$r) | Out-Null
[W]::SetCursorPos(($r.R - 80), ($r.B - 80)) | Out-Null; Start-Sleep 0.5
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("thoi tiet"); Start-Sleep 2
Shot "kiem-16-thanh-lenh-noi.jpg"
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
Shot "kiem-16b-dong-thanh-lenh.jpg"
Cmd '{"cmd":"settings","patch":{"compact":false}}'; Start-Sleep 1
"KIỂM-16 thanh lệnh nổi: $((Select-String -Path (Join-Path $out "stderr.txt") -Pattern "deskway-peek\] true true" | Measure-Object).Count) lần mở giữa (xem ảnh kiem-16)"

# 17. Cửa sổ thứ hai (Ctrl+N): mỗi cửa sổ một không gian, thanh bên riêng; đổi qua lại; đóng thì tab về cửa sổ chính.
function TabWin($st, $t) { (@($st.test.view_win) | Where-Object { $_[0] -eq $t } | ForEach-Object { $_[1] }) -join ',' }
$st = Probe; "KIỂM-17 trước: $($st.test.windows) cửa sổ, không gian $($st.test.active_space)"
$mainSpace = $st.test.active_space
function DwMem { [math]::Round(((Get-Process deskway -ErrorAction SilentlyContinue | Measure-Object -Property PrivateMemorySize64 -Sum).Sum) / 1MB) }
Start-Sleep 2; $m0 = DwMem
Cmd '{"cmd":"new_window"}'; Start-Sleep 5
Start-Sleep 3; $m1 = DwMem
"KIỂM-17 RAM: trước $m0 MB, có cửa sổ thứ hai $m1 MB (thêm $($m1 - $m0) MB)"
$st = Probe
$w2 = if ($st.test.cur_win -ne 0) { $st.test.cur_win } else { @($st.test.win_spaces)[0][0] }
"KIỂM-17a mở cửa sổ mới: $($st.test.windows) cửa sổ, đang dùng $($st.test.cur_win), không gian $($st.test.active_space) (cửa sổ chính $mainSpace), cửa sổ khác: $((@($st.test.win_spaces) | ForEach-Object { $_ -join ':' }) -join ',')"
Expect "17a mở cửa sổ thứ hai" ($st.test.windows -eq 2)
Shot "kiem-17-hai-cua-so.jpg"
Cmd ('{"cmd":"focus_window","win":' + $w2 + '}'); Start-Sleep 1.5
Cmd ('{"cmd":"new","url":"' + $base + '/links.html?cuaso=2"}'); Start-Sleep 3
$st = Probe; $t2 = $st.active
"KIỂM-17b tab mới ở cửa sổ $w2 : tab $t2, nằm ở cửa sổ $(TabWin $st $t2), đang dùng $($st.test.cur_win)"
Expect "17b tab mới nằm ở cửa sổ thứ hai" ((TabWin $st $t2) -eq "$w2")
Cmd '{"cmd":"focus_window","win":0}'; Start-Sleep 1.5
$st = Probe; "KIỂM-17c về cửa sổ chính: đang dùng $($st.test.cur_win), không gian $($st.test.active_space) (đúng là $mainSpace)"
Expect "17c về cửa sổ chính" ($st.test.cur_win -eq 0 -and "$($st.test.active_space)" -eq "$mainSpace")
Shot "kiem-17b-ve-cua-so-chinh.jpg"
Cmd ('{"cmd":"close_window","win":' + $w2 + '}'); Start-Sleep 3
$st = Probe
"KIỂM-17d đóng cửa sổ $w2 : còn $($st.test.windows) cửa sổ, đang dùng $($st.test.cur_win); tab $t2 nằm ở cửa sổ $(TabWin $st $t2); Deskway chạy: $(-not $p.HasExited)"
Expect "17d đóng cửa sổ thứ hai" ($st.test.windows -eq 1 -and -not $p.HasExited)
"KIỂM-17 nhật ký: $((Select-String -Path (Join-Path $out "stderr.txt") -Pattern "deskway-win" | Select-Object -Last 6 | ForEach-Object { $_.Line }) -join ' / ')"
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
[System.Windows.Forms.SendKeys]::SendWait("^n"); Start-Sleep 5
$st = Probe; "KIỂM-17e Ctrl+N: $($st.test.windows) cửa sổ"
Expect "17e Ctrl+N mở cửa sổ" ($st.test.windows -eq 2)
$w3 = @($st.test.win_spaces | ForEach-Object { $_[0] }) + @($st.test.cur_win) | Where-Object { $_ -ne 0 } | Select-Object -First 1
if ($w3) { Cmd ('{"cmd":"close_window","win":' + $w3 + '}'); Start-Sleep 3 }
$st = Probe; "KIỂM-17f đóng lại: $($st.test.windows) cửa sổ; Deskway chạy: $(-not $p.HasExited)"
Expect "17f đóng cửa sổ" ($st.test.windows -eq 1)
Start-Sleep 3; "KIỂM-17 RAM sau khi đóng: $(DwMem) MB"
Cmd '{"cmd":"focus_window","win":0}'; Start-Sleep 1

# KIỂM-18: tab nóng lạnh. Mỗi tab đang chạy phải báo RAM; bảng RAM mở được.
Start-Sleep 6
$st = Probe
"KIỂM-18 RAM theo tab: $($st.mem_entries) tab báo số, tổng $($st.mem_total) MB (Deskway tổng $(DwMem) MB); nóng lạnh bật: $($st.settings.tab_temps)"
Expect "18 tab báo RAM" ($st.mem_entries -ge 1)
$ids = @(TabsOf $st | Where-Object { -not $_.sleeping } | ForEach-Object { $_.id })
if ($ids.Count -ge 2) { Cmd ("age " + $ids[1] + " 25") }
Cmd 'ui:document.getElementById("mem").click()'; Start-Sleep 2
Shot "kiem-18-bang-ram.jpg"
Cmd 'ui:document.getElementById("mempop")&&document.getElementById("mempop").remove()'; Start-Sleep 1
"KIỂM-18 nhật ký: $((Select-String -Path (Join-Path $out "stderr.txt") -Pattern "deskway-mem" | Select-Object -Last 2 | ForEach-Object { $_.Line }) -join ' / ')"

# KIỂM-19: mặt bàn mở và đóng, trang vẫn nguyên, không tắt ngang.
$m0 = DwMem
Cmd 'ui:__dw.toggleDesk()'; Start-Sleep 3
$st = Probe; $m1 = DwMem
"KIỂM-19 mở mặt bàn: $($st.desk); ảnh tab trên đĩa: $($st.thumb_files); RAM trước $m0 MB, khi mở $m1 MB"
Expect "19 mở mặt bàn" ($st.desk -eq $true)
Shot "kiem-19-mat-ban.jpg"
Cmd 'ui:__dw.toggleDesk()'; Start-Sleep 2
$st = Probe; "KIỂM-19 đóng mặt bàn: $($st.desk); Deskway chạy: $(-not $p.HasExited)"
Expect "19 đóng mặt bàn" ($st.desk -eq $false)


# ---------------- Bấm chuột thật vào các nút Khánh dùng hằng ngày ----------------
# Lấy chỗ của một phần tử trong thanh bên (thanh bên tự báo qua test_note), rồi bấm chuột thật vào giữa nó.
function SelRect($sel) {
  $js = 'ui:(()=>{const e=document.querySelector(' + (ConvertTo-Json $sel -Compress) + ');if(e&&e.scrollIntoView)e.scrollIntoView({block:"nearest"});const r=e&&e.getClientRects().length?e.getBoundingClientRect():null;send({cmd:"test_note",key:"rect",value:r?JSON.stringify([r.x,r.y,r.width,r.height]):"none"})})()'
  Cmd 'ui:send({cmd:"test_note",key:"rect",value:""})'
  Cmd $js; Start-Sleep 0.4
  $v = (Probe).test_notes.rect
  if (-not $v -or $v -eq "none") { return $null }
  return ($v | ConvertFrom-Json)
}
function ClickSel($sel, $right) {
  $a = SelRect $sel
  if (-not $a) { "  (không thấy $sel)"; return $false }
  [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.2
  [W]::GetWindowRect($h, [ref]$r) | Out-Null
  Click ([int]($r.L + $a[0] + $a[2] / 2)) ([int]($r.T + $a[1] + $a[3] / 2)) $right
  return $true
}
# Đưa cửa sổ Deskway lên trước: đóng hộp thoại của Windows (máy thử hay hiện "System Properties" về tệp hoán đổi),
# mở lại nếu đang thu nhỏ.
function Front {
  Get-Process | Where-Object { $_.MainWindowTitle -eq "System Properties" } | ForEach-Object { try { $_.CloseMainWindow() | Out-Null } catch {} }
  $dlg = [W]::FindWindow($null, "System Properties"); if ($dlg -ne [IntPtr]::Zero) { [W]::PostMessage($dlg, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 0.5 }
  if ([W]::IsIconic($h)) { [W]::ShowWindow($h, 9) | Out-Null; Start-Sleep 0.8 }
  [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.4
}
function Alive($what) { if ($p.HasExited -and $script:dead -eq 0) { "  TẮT NGANG sau: $what"; $script:dead++; Show-DwCrash $what } }
$dead = 0

# KIỂM-21: khung xem nhanh (Shift+bấm). Bấm chuột thật vào từng nút cạnh khung, nhiều lần, trên trang nặng
# và trang đang phát tiếng. Tắt ngang là chặn phát hành.
$pages = @("https://vnexpress.net/", "https://www.youtube.com/watch?v=jfKfPfyJRdk", "https://github.com/khanhbtq99/deskway-browser", ($base + "/links.html"))
$ok21 = 0; $tries21 = 0
foreach ($u in $pages) {
  for ($round = 0; $round -lt 2; $round++) {
    foreach ($btn in 0, 1, 2) {
      if ($p.HasExited) { break }
      $st0 = Probe; $act0 = $st0.active
      Cmd ('{"cmd":"glance","url":"' + $u + '"}'); Start-Sleep 4
      $st = Probe
      if (-not $st.peek_bar) { "  KIỂM-21 không thấy cột nút ($u)"; continue }
      [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.2
      [W]::GetWindowRect($h, [ref]$r) | Out-Null
      $bx = $st.peek_bar[0]; $by = $st.peek_bar[1]
      $tries21++
      Click ($r.L + $bx + 18) ($r.T + $by + 18 + $btn * 36)
      Start-Sleep 2.5
      Alive "nút $btn của khung xem nhanh ($u)"
      if ($p.HasExited) { break }
      $st = Probe
      if (-not $st.peek_open) { $ok21++ } else { "  KIỂM-21 nút $btn chưa đóng khung ($u)"; Cmd '{"cmd":"peek_close"}'; Start-Sleep 1 }
      # Dọn: nút 2 mở thành tab, nút 3 chia đôi.
      if ($btn -eq 1 -and $st.active -ne $act0) { Cmd ('{"cmd":"close","tab":' + $st.active + '}'); Start-Sleep 1 }
      if ($btn -eq 2) { Cmd '{"cmd":"unsplit"}'; Start-Sleep 1; $s2 = Probe; if ($s2.active -ne $act0) { Cmd ('{"cmd":"close","tab":' + $s2.active + '}'); Start-Sleep 1 } }
    }
  }
}
"KIỂM-21 nút xem nhanh bấm chuột thật: $ok21/$tries21 lần đóng đúng; Deskway chạy: $(-not $p.HasExited)"
Expect "21 nút xem nhanh đóng đúng" ($tries21 -gt 0 -and $ok21 -eq $tries21)
# Đóng bằng bấm ra vùng tối, và bằng Ctrl+O.
if (-not $p.HasExited) {
  Cmd ('{"cmd":"glance","url":"' + $base + '/links.html"}'); Start-Sleep 3
  # Bấm vào phần trang bị phủ tối (góc dưới trái của trang, ngoài khung), không phải thanh bên.
  $av = (Probe).active_view
  if ($av) { Click ([int]$av[0] + 30) ([int]($av[1] + $av[3] - 30)) } else { [W]::GetWindowRect($h, [ref]$r) | Out-Null; Click ($r.R - 60) ($r.B - 30) }
  Start-Sleep 2; Alive "bấm vùng tối"
  "KIỂM-21b bấm vùng tối quanh khung: khung còn mở = $((Probe).peek_open)"
  Expect "21b bấm ra ngoài đóng khung" (-not (Probe).peek_open)
  Cmd ('{"cmd":"glance","url":"' + $base + '/links.html"}'); Start-Sleep 3
  [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.3
  [System.Windows.Forms.SendKeys]::SendWait("^o"); Start-Sleep 2.5; Alive "Ctrl+O"
  $st = Probe; "KIỂM-21c Ctrl+O: khung còn mở = $($st.peek_open)"
  Expect "21c Ctrl+O đóng khung" (-not $st.peek_open)
  if (-not $st.peek_open) { Cmd ('{"cmd":"close","tab":' + $st.active + '}'); Start-Sleep 1 }
}

# KIỂM-21d: Glance dùng đúng cookie của tab nguồn. Chỉ dùng trang HTTP cục bộ và hồ sơ CI.
# Đặt cookie khác nhau trong Glance, đọc lại qua Shift+bấm thật và qua tab vừa mở thành tab thường.
# ci/test-extension/content.js thêm đúng tiền tố này ở hồ sơ có tiện ích.
# Không bỏ bất kỳ phần nào của giá trị cookie trong tiêu đề trang kiểm thử.
function CookieFixtureTitle($title) {
  return ([string]$title) -creplace '^\[dw-ext\] ', ''
}
function WaitPeekTitle($want) {
  for ($try = 0; $try -lt 8; $try++) {
    $st = Probe
    if ($st.peek_open -and (CookieFixtureTitle $st.peek_title) -ceq $want) { return $true }
  }
  Write-Host "  Glance title: '$($st.peek_title)', open=$($st.peek_open), expected '$want'"
  return $false
}
function CookieGlanceClick {
  Front
  $av = (Probe).active_view
  if ($av) {
    [W]::keybd_event(0x10, 0, 0, [UIntPtr]::Zero)
    try { Click ([int]$av[0] + 46) ([int]$av[1] + 78) } finally { [W]::keybd_event(0x10, 0, 2, [UIntPtr]::Zero) }
  }
}
if (-not $p.HasExited) {
  $beforeGlance = Probe
  $spaceBeforeGlance = $beforeGlance.test.active_space
  $tabBeforeGlance = $beforeGlance.active
  Cmd '{"cmd":"unsplit"}'
  Cmd ('{"cmd":"space_switch","space":' + $sp0 + '}')
  Cmd ('{"cmd":"new","url":"' + $base + '/cookie.html?set=glance-main"}'); Start-Sleep 3
  $tabMainGlance = (Probe).active
  Cmd ('{"cmd":"space_switch","space":' + $sp1 + '}')
  Cmd ('{"cmd":"new","url":"' + $base + '/cookie.html?set=glance-own"}'); Start-Sleep 4
  $tabOwnGlance = (Probe).active
  CookieGlanceClick
  Expect "21d Shift+bấm trong không gian riêng thấy đúng cookie" (WaitPeekTitle "cookie:dw=glance-own")
  Cmd '{"cmd":"peek_close"}'
  Cmd ('{"cmd":"glance","url":"' + $base + '/cookie.html?set=glance-own-new"}')
  Expect "21e Glance đặt được cookie hồ sơ riêng" (WaitPeekTitle "dat cookie")
  Cmd '{"cmd":"peek_close"}'
  CookieGlanceClick
  Expect "21e Glance đọc được cookie mới của hồ sơ riêng" (WaitPeekTitle "cookie:dw=glance-own-new")
  Cmd '{"cmd":"peek_to_tab"}'; Start-Sleep 3
  $stG = Probe
  $tabG = TabsOf $stG | Where-Object { $_.id -eq $stG.active } | Select-Object -First 1
  Expect "21e mở Glance thành tab vẫn ở hồ sơ riêng" ($stG.test.active_space -eq $sp1 -and -not $stG.peek_open -and (CookieFixtureTitle $tabG.title) -ceq "cookie:dw=glance-own-new")
  if ($stG.active -ne $tabOwnGlance) { Cmd ('{"cmd":"close","tab":' + $stG.active + '}') }
  # Essentials dùng hồ sơ chung ngay cả khi tab đang hiện trong không gian đăng nhập riêng.
  Cmd ('{"cmd":"space_switch","space":' + $sp0 + '}')
  Cmd ('{"cmd":"activate","tab":' + $tabMainGlance + '}')
  Cmd ('{"cmd":"share","tab":' + $tabMainGlance + ',"on":true}')
  Cmd ('{"cmd":"space_switch","space":' + $sp1 + '}')
  Cmd ('{"cmd":"activate","tab":' + $tabMainGlance + '}')
  CookieGlanceClick
  Expect "21e Glance từ ghim dùng chung giữ cookie chính" (WaitPeekTitle "cookie:dw=glance-main")
  Cmd '{"cmd":"peek_to_tab"}'
  $stG = Probe
  Expect "21e không mở Glance thành tab ở hồ sơ khác" ($stG.peek_open -and $stG.test.active_space -eq $sp1 -and $stG.active -eq $tabMainGlance)
  Cmd '{"cmd":"peek_close"}'
  Cmd ('{"cmd":"space_switch","space":' + $sp0 + '}')
  Cmd ('{"cmd":"activate","tab":' + $tabMainGlance + '}')
  Cmd ('{"cmd":"share","tab":' + $tabMainGlance + ',"on":false}')
  Cmd ('{"cmd":"space_switch","space":' + $sp1 + '}')
  Cmd ('{"cmd":"close","tab":' + $tabOwnGlance + '}')
  Cmd '{"cmd":"space_private"}'
  $spGPrivate = (Probe).test.active_space
  Cmd ('{"cmd":"new","url":"' + $base + '/cookie.html"}'); Start-Sleep 4
  CookieGlanceClick
  Expect "21f Shift+bấm riêng tư không thấy cookie hồ sơ chính/hồ sơ riêng" (WaitPeekTitle "cookie:trong")
  Cmd '{"cmd":"peek_close"}'
  Cmd ('{"cmd":"glance","url":"' + $base + '/cookie.html?set=glance-private"}')
  Expect "21f Glance riêng tư đặt được cookie" (WaitPeekTitle "dat cookie")
  Cmd '{"cmd":"peek_close"}'
  CookieGlanceClick
  Expect "21f Glance riêng tư đọc đúng cookie riêng tư" (WaitPeekTitle "cookie:dw=glance-private")
  Cmd ('{"cmd":"space_switch","space":' + $sp0 + '}')
  Expect "21f đổi không gian phải đóng Glance riêng tư" (-not (Probe).peek_open)
  Cmd ('{"cmd":"space_remove","space":' + $spGPrivate + '}')
  Cmd ('{"cmd":"space_switch","space":' + $sp0 + '}')
  Cmd ('{"cmd":"activate","tab":' + $tabMainGlance + '}'); Start-Sleep 2
  CookieGlanceClick
  Expect "21g Glance riêng không sửa cookie hồ sơ chính" (WaitPeekTitle "cookie:dw=glance-main")
  Cmd '{"cmd":"peek_close"}'
  Cmd ('{"cmd":"close","tab":' + $tabMainGlance + '}')
  Cmd ('{"cmd":"space_switch","space":' + $spaceBeforeGlance + '}')
  if ($tabBeforeGlance) { Cmd ('{"cmd":"activate","tab":' + $tabBeforeGlance + '}') }
}

# KIỂM-22: chuột thật trên thanh bên: không gian, đảo, mặt bàn, bảng RAM, Boost, menu chuột phải.
if (-not $p.HasExited) {
  $st = Probe; $sp0 = $st.space.id
  Cmd '{"cmd":"space_add","name":"Thử chuột","icon":"work","color":"blue"}'; Start-Sleep 1.5
  Cmd ('{"cmd":"space_switch","space":' + $sp0 + '}'); Start-Sleep 1
  $st = Probe
  $other = @($st.spaces | Where-Object { $_.id -ne $sp0 } | Select-Object -First 1).id
  if ($other) {
    $null = ClickSel ('#spaces [data-space="' + $other + '"]'); Start-Sleep 1.5; Alive "bấm biểu tượng không gian"
    "KIỂM-22a bấm biểu tượng không gian: $sp0 -> $((Probe).space.id) (đúng là $other)"
    Expect "22a bấm biểu tượng không gian" ("$((Probe).space.id)" -eq "$other")
    $null = ClickSel ('#spaces [data-space="' + $sp0 + '"]'); Start-Sleep 1.5
  }
  $null = ClickSel '.island-head'; Start-Sleep 1; Alive "bấm đầu đảo"
  $null = ClickSel '.island-head'; Start-Sleep 1
  "KIỂM-22b bấm đầu đảo hai lần: Deskway chạy $(-not $p.HasExited)"
  $dr = SelRect '#app [data-act="desk"]'; "  (nút mặt bàn ở $($dr -join ','))"
  $null = ClickSel '#app [data-act="desk"]'; Start-Sleep 3; Alive "nút mặt bàn"
  Shot "kiem-22c-nut-mat-ban.jpg"
  $st = Probe; "KIỂM-22c nút mặt bàn: mở = $($st.desk)"
  Expect "22c nút mặt bàn" ($st.desk -eq $true)
  $sheet = SelRect '.dgrid .dsheet[data-desk-tab]'
  if ($sheet) {
    $want = $null
    Cmd 'ui:send({cmd:"test_note",key:"sheet",value:String(document.querySelector(".dgrid .dsheet[data-desk-tab]").dataset.deskTab)})'; Start-Sleep 0.4
    $want = (Probe).test_notes.sheet
    $null = ClickSel '.dgrid .dsheet[data-desk-tab]'; Start-Sleep 2.5; Alive "bấm tờ trên mặt bàn"
    $st = Probe; "KIỂM-22d bấm tờ: mặt bàn mở = $($st.desk), tab đang xem $($st.active) (đúng là $want)"
    Expect "22d bấm tờ mở đúng tab" ($want -and "$($st.active)" -eq "$want")
  }
  if ((Probe).desk) { Cmd 'ui:__dw.toggleDesk()'; Start-Sleep 1 }
  $null = ClickSel '#mem'; Start-Sleep 1.5; Alive "bấm dải RAM"
  $n0 = @(TabsOf (Probe) | Where-Object { $_.sleeping }).Count
  $null = ClickSel '#mempop [data-sleep]'; Start-Sleep 2; Alive "nút cho ngủ trong bảng RAM"
  $n1 = @(TabsOf (Probe) | Where-Object { $_.sleeping }).Count
  "KIỂM-22e bảng RAM, nút cho ngủ: tab ngủ $n0 -> $n1"
  Expect "22e nút cho ngủ" ($n1 -gt $n0)
  [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 0.5
  # Chỉ lấy tab thường (tab ghim vẽ ra dạng .pin ở hàng trên, không phải .tab).
  $st22 = Probe; $items22 = @(); foreach ($it in $st22.space.items) { if ($it.kind -eq "tab") { $items22 += $it.tab } else { foreach ($t in $it.tabs) { $items22 += $t } } }
  $wt = $items22 | Where-Object { -not $_.sleeping -and $_.url -like "http*" } | Select-Object -First 1
  $tsel = if ($wt) { '.tab[data-tab="' + $wt.id + '"]' } else { '.tab[data-tab]:not(.sleeping)' }
  # Đếm sự kiện chuột phải mà thanh bên nhận được, để biết menu không hiện là do chuột hay do thanh bên.
  Cmd 'ui:if(!window.__dwCtx){window.__dwCtx={n:0,last:"",down:"",up:""};document.addEventListener("contextmenu",e=>{__dwCtx.n++;__dwCtx.last=(e.target&&e.target.className)||"";},true);addEventListener("pointerdown",e=>{__dwCtx.down+=e.button+"@"+Math.round(e.clientX)+","+Math.round(e.clientY)+" ";},true);addEventListener("pointerup",e=>{__dwCtx.up+=e.button+" ";},true);}'
  $a22 = SelRect $tsel
  $null = ClickSel $tsel $true; Start-Sleep 1; Alive "chuột phải trên tab"
  $m = SelRect '#menu:not([hidden])'
  Cmd 'ui:send({cmd:"test_note",key:"ctx",value:JSON.stringify({n:__dwCtx.n,last:String(__dwCtx.last).slice(0,60),down:__dwCtx.down.slice(-60),up:__dwCtx.up.slice(-30),hidden:$("#menu").hidden,html:$("#menu").innerHTML.length,focus:document.hasFocus()})})'
  "KIỂM-22f chi tiết: chọn $tsel ở $($a22 -join ','); thanh bên nhận: $((Probe).test_notes.ctx)"
  if (-not $m) {
    # Thử lại: rê chuột tới rồi mới nhấn nút phải, có nghỉ giữa nhấn và thả.
    $a22 = SelRect $tsel
    if ($a22) {
      [W]::GetWindowRect($h, [ref]$r) | Out-Null
      $x = [int]($r.L + $a22[0] + $a22[2] / 2); $y = [int]($r.T + $a22[1] + $a22[3] / 2)
      [W]::SetCursorPos($x - 5, $y) | Out-Null; Start-Sleep -Milliseconds 200; [W]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 200
      [W]::mouse_event(0x0008, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 120; [W]::mouse_event(0x0010, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 1
      $m = SelRect '#menu:not([hidden])'
      Cmd 'ui:send({cmd:"test_note",key:"ctx",value:JSON.stringify({n:__dwCtx.n,down:__dwCtx.down.slice(-60),up:__dwCtx.up.slice(-30),hidden:$("#menu").hidden})})'
      "KIỂM-22f lần 2 (rê chuột rồi bấm chậm): có menu = $([bool]$m); thanh bên nhận: $((Probe).test_notes.ctx)"
    }
  }
  "KIỂM-22f chuột phải trên tab: có menu = $([bool]$m)"
  Expect "22f chuột phải trên tab có menu" ([bool]$m)
  Cmd 'ui:send({cmd:"test_note",key:"menu",value:JSON.stringify({h:innerHeight,top:$("#menu").getBoundingClientRect().top,ch:$("#menu").clientHeight,sh:$("#menu").scrollHeight,n:$("#menu").querySelectorAll("button").length,boost:(()=>{const b=$("#menu [data-m^=\"boost:\"]");if(!b)return null;const r=b.getBoundingClientRect();return [r.y,r.height]})()})})'; Start-Sleep 0.4
  "KIỂM-22g menu trước khi bấm (cao cửa sổ, đỉnh menu, cao thấy được, cao thật, số mục, vị trí mục Boost): $((Probe).test_notes.menu)"
  Shot "kiem-22f-menu-tab.jpg"
  $null = ClickSel '#menu [data-m^="boost:"]'; Start-Sleep 3; Alive "mục Boost trong menu"
  $b = SelRect '#boost'
  $cp = (Probe).pops | Where-Object { $_.name -eq "dw-card" }
  "KIỂM-22g Boost từ menu chuột phải: bảng hiện = $([bool]$b -or [bool]$cp.visible) (trong thanh bên $([bool]$b), nổi bên ngoài $([bool]$cp.visible))"
  Expect "22g Boost từ menu chuột phải" ([bool]$b -or [bool]$cp.visible)
  Shot "kiem-22-boost.jpg"
  $null = ClickSel '#boost [data-boost-hue="210"]'; Start-Sleep 1; Alive "đổi màu Boost"
  $null = ClickSel '#boost [data-act="boost-reset"]'; Start-Sleep 1; Alive "Bỏ Boost"
  $null = ClickSel '#bar' ; Start-Sleep 0.8
  [System.Windows.Forms.SendKeys]::SendWait("face"); Start-Sleep 2
  Shot "kiem-22-goi-y.jpg"
  [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 0.5
  "KIỂM-22 xong; Deskway chạy: $(-not $p.HasExited)"
}
# KIỂM-24: bảng nổi ngoài thanh bên nhận chuột thật: mở Boost rồi bấm nút Xong trong bảng.
if (-not $p.HasExited) {
  $wt = TabsOf (Probe) | Where-Object { -not $_.sleeping -and $_.url -like "http*" } | Select-Object -First 1
  if ($wt) { Cmd ('{"cmd":"activate","tab":' + $wt.id + '}'); Start-Sleep 1.5 }
  Cmd 'ui:openBoost(S.activeUrl)'; Start-Sleep 2.5
  Cmd 'ui:(()=>{const p=POPS["dw-card"];const b=p&&p.doc?[...p.doc.querySelectorAll("button")].find(x=>x.textContent.trim()==="Xong"):null;const r=b?b.getBoundingClientRect():null;send({cmd:"test_note",key:"done",value:r?JSON.stringify([r.x,r.y,r.width,r.height]):"none"})})()'
  $st = Probe; $cp = $st.pops | Where-Object { $_.name -eq "dw-card" }; $dn = $st.test_notes.done
  if ($cp.visible -and $dn -and $dn -ne "none") {
    $a = $dn | ConvertFrom-Json
    [W]::SetForegroundWindow($h) | Out-Null; [W]::GetWindowRect($h, [ref]$r) | Out-Null
    Click ([int]($r.L + $cp.rect[0] + $a[0] + $a[2] / 2)) ([int]($r.T + $cp.rect[1] + $a[1] + $a[3] / 2)); Start-Sleep 2
    $cp2 = (Probe).pops | Where-Object { $_.name -eq "dw-card" }
    "KIỂM-24 bấm Xong trong bảng Boost nổi: bảng còn hiện = $($cp2.visible) (đúng là False)"
    Expect "24 nút Xong đóng bảng Boost nổi" (-not $cp2.visible)
  } else { "KIỂM-24 không mở được bảng Boost nổi (hiện $($cp.visible), nút $dn)"; Expect "24 mở được bảng Boost nổi" $false; Cmd 'ui:closeBoost&&closeBoost()' }
  Alive "bấm trong bảng nổi"
}

# KIỂM-23: thanh địa chỉ đổi chỗ ngay, không mở lại; bấm chuột thật vào ô địa chỉ trên trang rồi gõ.
if (-not $p.HasExited) {
  Cmd '{"cmd":"settings","patch":{"bar_top":true}}'; Start-Sleep 4
  $st = Probe; $top = $st.pops | Where-Object { $_.name -eq "dw-top" }
  "KIỂM-23 thanh trên: có = $([bool]$top), hiện = $($top.visible), mép trang $($st.top_inset)"
  Expect "23 thanh địa chỉ trên trang hiện" ([bool]$top -and $top.visible)
  if ($top) {
    [W]::GetWindowRect($h, [ref]$r) | Out-Null
    Click ($r.L + $top.rect[0] + 200) ($r.T + 22); Start-Sleep 0.6
    [System.Windows.Forms.SendKeys]::SendWait("github.com/khanhbtq99"); Start-Sleep 1.5
    Cmd 'ui:send({cmd:"test_note",key:"bar",value:JSON.stringify({v:$("#bar-input").value,mode:barMode,float:!!topFloatOn.on,focus:document.activeElement&&document.activeElement.id,has:document.hasFocus(),errs:__dwErrs})})'
    "KIỂM-23 ô địa chỉ khi đang gõ: $((Probe).test_notes.bar)"
    "KIỂM-23 nhật ký: $((Select-String -Path (Join-Path $out 'stderr.txt') -Pattern 'deskway-peek|deskway-pop' | Select-Object -Last 8 | ForEach-Object { $_.Line }) -join ' / ')"
    Shot "kiem-23-thanh-tren-dang-go.jpg"
    [System.Windows.Forms.SendKeys]::SendWait("/deskway-browser{ENTER}"); Start-Sleep 5; Alive "gõ ở thanh trên"
    "KIỂM-23 gõ địa chỉ ở thanh trên: trang đang mở $((Probe).activeUrl)"
    Expect "23 gõ địa chỉ ở thanh trên" ("$((Probe).activeUrl)" -like "*github.com/khanhbtq99/deskway-browser*")
    # Bấm chuột thật vào nút Lùi trong thanh trên (cửa sổ con phải nhận chuột).
    $u0 = (Probe).activeUrl
    Cmd ('{"cmd":"go","text":"' + $base + '/article.html?k=lui"}'); Start-Sleep 3
    Cmd 'ui:(()=>{const e=$("#btn-back");const r=e?e.getBoundingClientRect():null;send({cmd:"test_note",key:"back",value:r?JSON.stringify([r.x,r.y,r.width,r.height]):"none"})})()'
    $bk = (Probe).test_notes.back
    if ($bk -and $bk -ne "none") {
      $a = $bk | ConvertFrom-Json; $top = (Probe).pops | Where-Object { $_.name -eq "dw-top" }
      [W]::GetWindowRect($h, [ref]$r) | Out-Null
      Click ([int]($r.L + $top.rect[0] + $a[0] + $a[2] / 2)) ([int]($r.T + $top.rect[1] + $a[1] + $a[3] / 2)); Start-Sleep 3
      "KIỂM-23 bấm nút Lùi ở thanh trên: trước $u0, giờ $((Probe).activeUrl) (đúng là quay về trang trước)"
      Expect "23 nút Lùi ở thanh trên" ("$((Probe).activeUrl)" -eq "$u0")
    } else { "KIỂM-23 không thấy nút Lùi ở thanh trên"; Expect "23 có nút Lùi ở thanh trên" $false }
  }
  for ($i = 0; $i -lt 3; $i++) { Cmd '{"cmd":"settings","patch":{"bar_top":false}}'; Start-Sleep 1.5; Cmd '{"cmd":"settings","patch":{"bar_top":true}}'; Start-Sleep 1.5 }
  Alive "đổi chỗ thanh địa chỉ nhiều lần"
  Cmd '{"cmd":"settings","patch":{"bar_top":false}}'; Start-Sleep 2
  $st = Probe; "KIỂM-23 về thanh bên: mép trang $($st.top_inset); Deskway chạy $(-not $p.HasExited)"
}
if (-not $p.HasExited) {
# KIỂM-20: trang không bao giờ bị thu nhỏ sau khi Deskway chụp ảnh tab (lỗi 0.2.69: trang kẹt ở nửa cỡ, góc trên trái).
# Trang thử tô kín một màu; góc dưới phải phần trang phải mang màu đó. Bị thu nhỏ thì góc đó trắng.
function PageFull($label) {
  [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.4
  [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 0.3
  $st = Probe
  $v = $st.active_view
  if (-not $v) { Write-Host "KIỂM-20 $label : không biết chỗ trang"; return $true }
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $x1 = [math]::Min($b.Width - 1, $v[0] + [int]($v[2] * 0.9)); $y1 = [math]::Min($b.Height - 1, $v[1] + [int]($v[3] * 0.9))
  $x2 = [math]::Min($b.Width - 1, $v[0] + [int]($v[2] * 0.6)); $y2 = [math]::Min($b.Height - 1, $v[1] + [int]($v[3] * 0.6))
  $c = $bmp.GetPixel($x1, $y1); $c2 = $bmp.GetPixel($x2, $y2)
  $g.Dispose(); $bmp.Dispose()
  $ok = ($c.R -gt 150 -and $c.G -lt 90 -and $c.B -gt 40 -and $c.B -lt 160) -and ($c2.R -gt 150 -and $c2.G -lt 90)
  Write-Host "KIỂM-20 $label : trang ở $($v -join ','); góc dưới phải $($c.R),$($c.G),$($c.B); giữa $($c2.R),$($c2.G),$($c2.B) -> $(if ($ok) { 'đủ cỡ' } else { 'BỊ THU NHỎ' })"
  return $ok
}
function ActiveId { (Probe).active }
$bad = 0
# Dọn cảnh trước khi thử: thôi chia màn hình, đóng thanh lệnh, đóng cửa sổ Cửa hàng Chrome nếu còn.
Cmd '{"cmd":"unsplit"}'; [System.Windows.Forms.SendKeys]::SendWait("{ESC}")
Get-Process | Where-Object { $_.MainWindowTitle -like "*Cửa hàng Chrome*" -or $_.MainWindowTitle -like "Deskway – Tiện ích*" } | ForEach-Object { try { $_.CloseMainWindow() | Out-Null } catch {} }
Cmd '{"cmd":"go","text":"data:text/html,<title>Mau thu</title><body style=\"margin:0;background:%23d01060;min-height:100vh\"><h1 style=\"color:white;font:40px sans-serif\">Deskway</h1>","new_tab":true}'; Start-Sleep 3
$red = ActiveId
Cmd '{"cmd":"go","text":"https://www.tiktok.com/login","new_tab":true}'; Start-Sleep 6
$tt = ActiveId
Cmd '{"cmd":"go","text":"https://github.com/khanhbtq99/deskway-browser","new_tab":true}'; Start-Sleep 5
$gh = ActiveId
"KIỂM-20 tab thử: màu $red, TikTok $tt, GitHub $gh"
Cmd ('{"cmd":"activate","tab":' + $red + '}'); Start-Sleep 3
if (-not (PageFull "lúc đầu")) { $bad++ }
# Chuyển tab đúng lúc Deskway đang chụp ảnh (khoảng 1,2 giây sau khi mở tab, và 1,5 giây sau khi tải xong).
foreach ($ms in 0, 100, 200, 250, 300, 350, 400, 500, 700) {
  Add-Content -Path (Join-Path $out "cmds.jsonl") -Value ('{"cmd":"activate","tab":' + $red + '}') -Encoding utf8
  Start-Sleep -Milliseconds (900 + $ms)
  Add-Content -Path (Join-Path $out "cmds.jsonl") -Value ('{"cmd":"activate","tab":' + $gh + '}') -Encoding utf8
  Start-Sleep -Milliseconds 700
}
Cmd ('{"cmd":"activate","tab":' + $red + '}'); Start-Sleep 3
if (-not (PageFull "sau khi chuyển tab nhanh")) { $bad++ }
# Tải lại trang màu rồi rời đi đúng lúc chụp sau khi tải xong.
foreach ($ms in 1200, 1400, 1500, 1600, 1800) {
  Add-Content -Path (Join-Path $out "cmds.jsonl") -Value ('{"cmd":"activate","tab":' + $red + '}') -Encoding utf8
  Start-Sleep 2
  Add-Content -Path (Join-Path $out "cmds.jsonl") -Value '{"cmd":"reload"}' -Encoding utf8
  Start-Sleep -Milliseconds $ms
  Add-Content -Path (Join-Path $out "cmds.jsonl") -Value ('{"cmd":"activate","tab":' + $tt + '}') -Encoding utf8
  Start-Sleep -Milliseconds 800
}
Cmd ('{"cmd":"activate","tab":' + $red + '}'); Start-Sleep 3
if (-not (PageFull "sau khi tải lại rồi rời tab")) { $bad++ }
# Mặt bàn mở rồi đóng liên tục.
for ($i = 0; $i -lt 4; $i++) { Cmd 'ui:__dw.toggleDesk()'; Start-Sleep -Milliseconds 300; Cmd 'ui:__dw.toggleDesk()'; Start-Sleep -Milliseconds 400 }
Start-Sleep 2
if (-not (PageFull "sau khi mở đóng mặt bàn")) { $bad++ }
# Cho ngủ rồi đánh thức.
Cmd ('{"cmd":"activate","tab":' + $gh + '}'); Start-Sleep 1
Cmd ('{"cmd":"sleep","tab":' + $red + '}'); Start-Sleep 2
Cmd ('{"cmd":"activate","tab":' + $red + '}'); Start-Sleep 1.1
Cmd ('{"cmd":"activate","tab":' + $gh + '}'); Start-Sleep 1
Cmd ('{"cmd":"activate","tab":' + $red + '}'); Start-Sleep 4
if (-not (PageFull "sau khi ngủ và thức")) { $bad++ }
# TikTok: trang trong ảnh của Khánh.
foreach ($ms in 0, 200, 400) {
  Add-Content -Path (Join-Path $out "cmds.jsonl") -Value ('{"cmd":"activate","tab":' + $tt + '}') -Encoding utf8
  Start-Sleep -Milliseconds (1000 + $ms)
  Add-Content -Path (Join-Path $out "cmds.jsonl") -Value ('{"cmd":"activate","tab":' + $gh + '}') -Encoding utf8
  Start-Sleep -Milliseconds 600
}
Cmd ('{"cmd":"activate","tab":' + $tt + '}'); Start-Sleep 3
Shot "kiem-20-tiktok.jpg"
Cmd ('{"cmd":"activate","tab":' + $red + '}'); Start-Sleep 70
if (-not (PageFull "sau 70 giây (lần chụp định kỳ)")) { $bad++ }
Shot "kiem-20-trang-mau.jpg"
"KIỂM-20 tổng: $bad lần trang bị thu nhỏ; Deskway chạy: $(-not $p.HasExited)"
Expect "20 trang không bị thu nhỏ" ($bad -eq 0)
if ($p.HasExited -and $dead -eq 0) { $dead++; Show-DwCrash "KIỂM-20" }
}
# KIỂM-25: công tắc trong trang Cài đặt, bấm chuột thật (bản 0.2.101 đến 0.2.163 bấm không ăn).
# Trang Cài đặt cuộn mượt: phải cuộn tức thì và đợi một chút rồi mới đo chỗ công tắc, đo sớm là bấm trượt.
if (-not $p.HasExited) {
  Front
  $look0 = (Probe).settings.look
  foreach ($look in "frost", "calm") {
  Cmd ('{"cmd":"settings","patch":{"look":"' + $look + '"}}'); Start-Sleep 1
  Cmd '{"cmd":"go","text":"deskway://settings"}'; Start-Sleep 3
  foreach ($k in "search_suggestions", "adblock") {
    $v0 = (Probe).settings.$k
    # Trang Cài đặt có cầu nối riêng (send): báo chỗ của công tắc qua test_note.
    # Đo trúng lúc mục đang dựng lại thì chỗ ra 0: đo lại (tới 3 lần) trước khi bấm.
    foreach ($m in 1..3) {
      Cmd 'ui:send({cmd:"test_note",key:"sw",value:""})'
      Cmd ('page:(()=>{const e=document.querySelector(''[data-sw="' + $k + '"]'');if(!e){send({cmd:"test_note",key:"sw",value:"none"});return}e.scrollIntoView({block:"center",behavior:"instant"});setTimeout(()=>{const r=e.getBoundingClientRect();send({cmd:"test_note",key:"sw",value:JSON.stringify([r.x,r.y,r.width,r.height])})},400)})()'); Start-Sleep 1.2
      $st = Probe; $rt = $st.test_notes.sw
      if ($rt -and $rt -ne "none" -and ($rt | ConvertFrom-Json)[2] -gt 0) { break }
      "KIỂM-25 đo chỗ công tắc $k ra $rt, đo lại"
    }
    if (-not $rt -or $rt -eq "none" -or -not $st.active_view) { "KIỂM-25 không thấy công tắc $k (tiêu đề $rt)"; Expect "25 thấy công tắc $k trong Cài đặt" $false; continue }
    $a = $rt | ConvertFrom-Json; $av = $st.active_view
    Front
    if ($k -eq "search_suggestions") { Shot "kiem-25a-truoc-khi-bam-$look.jpg" }
    Click ([int]($av[0] + $a[0] + $a[2] / 2)) ([int]($av[1] + $a[1] + $a[3] / 2)); Start-Sleep 1.5
    $v1 = (Probe).settings.$k
    if ([bool]$v0 -eq [bool]$v1) {
      # Bấm lại một lần (máy thử đôi khi hiện hộp thoại của Windows che cửa sổ) và thử bằng JS để biết lỗi ở mã hay ở chỗ bấm.
      Shot "kiem-25b-bam-khong-an-$look-$k.jpg"
      Front; Click ([int]($av[0] + $a[0] + $a[2] / 2)) ([int]($av[1] + $a[1] + $a[3] / 2)); Start-Sleep 1.5
      $v1 = (Probe).settings.$k
      "KIỂM-25 bấm lại lần 2: $v0 -> $v1 (công tắc ở $($a -join ','), trang ở $($av -join ','))"
      if ([bool]$v0 -eq [bool]$v1) {
        Cmd ('page:document.querySelector(''[data-sw="' + $k + '"]'').click()'); Start-Sleep 1.5
        "KIỂM-25 bấm bằng JS (chỉ để chẩn đoán): $v0 -> $((Probe).settings.$k)"
      }
    }
    "KIỂM-25 ($look) công tắc $k trong Cài đặt: $v0 -> $v1"
    Expect "25 ($look) bấm công tắc $k trong Cài đặt đổi được cài đặt" ([bool]$v0 -ne [bool]$v1)
    Cmd ('{"cmd":"settings","patch":{"' + $k + '":' + $(if ($v0) { "true" } else { "false" }) + '}}'); Start-Sleep 0.5
  }
  Shot "kiem-25-cong-tac-cai-dat-$look.jpg"
  }
  Cmd ('{"cmd":"settings","patch":{"look":"' + $(if ($look0) { $look0 } else { "frost" }) + '"}}'); Start-Sleep 1
}

# KIỂM-28: trang web không giả được lệnh nội bộ của Deskway (trước 0.2.17x trang gọi console.log("[deskway-…]")
# là mở được xem nhanh, hiện thẻ lưu mật khẩu, hiện loa, ẩn cả trang), còn các đường thật vẫn chạy.
# Đọc một giá trị trong trang web thường (không có cầu nối send): ghi vào tiêu đề, đọc tiêu đề tab, rồi trả tiêu đề cũ.
function PageNote($key, $js) {
  Cmd ('page:window.__dwT=window.__dwT||document.title;document.title="NOTE:"+String(' + $js + ')'); Start-Sleep 0.8
  $t = "$((ActiveTab).title)"
  Cmd 'page:if(window.__dwT){document.title=window.__dwT;delete window.__dwT}'
  $i = $t.IndexOf("NOTE:"); if ($i -lt 0) { return $null }
  return $t.Substring($i + 5)
}
function Prompts { Cmd 'ui:send({cmd:"test_note",key:"pr",value:JSON.stringify((S.prompts||[]).map(p=>p.kind))})'; Start-Sleep 0.4; return "$((Probe).test_notes.pr)" }
function ActiveTab { $st = Probe; TabsOf $st | Where-Object { "$($_.id)" -eq "$($st.active)" } | Select-Object -First 1 }
if (-not $p.HasExited) {
  Front
  Cmd '{"cmd":"settings","patch":{"glance_key":"alt"}}'
  Cmd ('{"cmd":"new","url":"' + $base + '/gia-lenh.html"}'); Start-Sleep 5
  $st = Probe; $tg = ActiveTab; $pr = Prompts
  $vis = PageNote "noidung" 'document.getElementById("noi-dung")&&document.getElementById("noi-dung").offsetParent!==null'
  "KIỂM-28a trang giả lệnh: tiêu đề '$($tg.title)', xem nhanh $($st.peek_open), loa $($tg.audible), thẻ $pr, video $(@($st.video) -contains $tg.id), nổi $(@($st.pip) -contains $tg.id), nội dung còn $vis, ẩn phần tử đã lưu '$((@($st.settings.zapped.'127.0.0.1')) -join ',')'"
  Expect "28a trang đã gọi các dòng giả" ($tg.title -like "*Đã gọi xong*")
  Expect "28a trang không mở được xem nhanh" (-not $st.peek_open)
  Expect "28a trang không hiện được loa" (-not $tg.audible)
  Expect "28a trang không hiện được thẻ lưu mật khẩu" ($pr -notmatch "login|genpw")
  Expect "28a trang không báo được video hay video nổi" (-not (@($st.video) -contains $tg.id) -and -not (@($st.pip) -contains $tg.id))
  Expect "28a trang không ẩn được phần tử" ($vis -eq "true" -and -not ((@($st.settings.zapped.'127.0.0.1')) -contains "body"))
  if ($st.peek_open) { Cmd '{"cmd":"peek_close"}'; Start-Sleep 1 }
  Shot "kiem-28a-trang-gia-lenh.jpg"

  # Ẩn phần tử thật: bật từ lệnh của Deskway rồi bấm chuột thật vào đoạn văn.
  Cmd ('{"cmd":"zap","tab":' + $tg.id + '}'); Start-Sleep 1.5
  $rt = PageNote "zp" '(()=>{const r=document.getElementById("noi-dung").getBoundingClientRect();return JSON.stringify([r.x,r.y,r.width,r.height])})()'
  $av = (Probe).active_view
  if ($rt -and $av) {
    $a = $rt | ConvertFrom-Json; Front
    [W]::SetCursorPos([int]($av[0] + $a[0] + 20), [int]($av[1] + $a[1] + $a[3] / 2)) | Out-Null; Start-Sleep 0.5
    Click ([int]($av[0] + $a[0] + 20)) ([int]($av[1] + $a[1] + $a[3] / 2)) $false; Start-Sleep 1
    [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
  }
  $st = Probe; $zl = @($st.settings.zapped.'127.0.0.1')
  $vis = PageNote "noidung2" 'document.getElementById("noi-dung").offsetParent!==null'
  "KIỂM-28b ẩn phần tử bằng chuột thật: đã lưu '$($zl -join ',')', đoạn văn còn hiện $vis"
  Expect "28b ẩn phần tử thật lưu được và ẩn đoạn văn" ((($zl -join ' ') -match "noi-dung") -and $vis -eq "false")
  Cmd '{"cmd":"unzap","host":"127.0.0.1"}'; Start-Sleep 0.5

  # Hỏi lưu mật khẩu thật: trang đăng nhập thử tự điền và bấm Đăng nhập. Bài trước đã lưu đúng tên và mật khẩu này,
  # nên xoá trước, nếu không Deskway (đúng) chỉ hiện thẻ Điền mà không hỏi lưu.
  Cmd '{"cmd":"password_remove","host":"127.0.0.1","user":"nguoi-moi"}'; Start-Sleep 0.5
  Cmd ('{"cmd":"new","url":"http://127.0.0.1:8770/login-site/save.html"}'); Start-Sleep 7
  $pr = Prompts
  "KIỂM-28c trang đăng nhập: thẻ $pr"
  Expect "28c hỏi lưu mật khẩu sau khi đăng nhập" ($pr -match "login")
  # Hai tab cùng yêu cầu lưu: mã và thao tác phải độc lập. Dùng trang thử cục bộ, không mật khẩu thật.
  function LoginCardId {
    Cmd 'ui:send({cmd:"test_note",key:"loginCard",value:String((S.prompts||[]).filter(p=>p.kind==="login").map(p=>p.id).join(","))})'
    Start-Sleep 0.4
    return "$((Probe).test_notes.loginCard)"
  }
  $la = ActiveTab; $ida = LoginCardId
  Cmd '{"cmd":"new","url":"http://127.0.0.1:8770/login-site/save.html?tab=2"}'; Start-Sleep 7
  $lb = ActiveTab; $idb = LoginCardId
  Expect "28c2 hai tab có mã thẻ riêng, không hiện thẻ cũ" ($ida -match '^\d+$' -and $idb -match '^\d+$' -and $ida -ne $idb -and $la.id -ne $lb.id)
  Cmd ('ui:send({cmd:"login_save",save:false,id:' + $ida + '})'); Start-Sleep 0.5
  Expect "28c3 lệnh đến muộn của tab cũ không bỏ thẻ mới" ((LoginCardId) -eq $idb)
  . (Join-Path $PSScriptRoot "win-card-click.ps1")
  $point = Get-DwCardButtonPoint ('#cards [data-act=login-no][data-card-id="' + $idb + '"]')
  Expect "28c nút Không có thật trong thẻ đang hiện" ([bool]$point)
  if ($point) { Click $point[0] $point[1] $false }
  $hit = Test-DwCardButtonHit
  Expect "28c4 bỏ đúng thẻ của tab mới" ($hit -and -not (LoginCardId))
  Cmd ('{"cmd":"activate","tab":' + $la.id + '}'); Start-Sleep 0.5
  Expect "28c5 quay về tab đầu còn đúng thẻ ban đầu" ((LoginCardId) -eq $ida)
  $point = Get-DwCardButtonPoint ('#cards [data-act=login-no][data-card-id="' + $ida + '"]')
  if ($point) { Click $point[0] $point[1] $false }
  $hit = Test-DwCardButtonHit
  Expect "28c6 bỏ thẻ của tab đầu qua nút thật" ($point -and $hit -and -not (LoginCardId))

  # Âm thanh thật: bấm chuột thật vào nút Phát.
  Cmd ('{"cmd":"new","url":"' + $base + '/am-thanh.html"}'); Start-Sleep 3
  $ta = ActiveTab
  $rt = PageNote "phat" '(()=>{const r=document.getElementById("phat").getBoundingClientRect();return JSON.stringify([r.x,r.y,r.width,r.height])})()'
  $av = (Probe).active_view
  if ($rt -and $av) { $a = $rt | ConvertFrom-Json; Front; Click ([int]($av[0] + $a[0] + $a[2] / 2)) ([int]($av[1] + $a[1] + $a[3] / 2)) $false; Start-Sleep 3 }
  $ta = TabsOf (Probe) | Where-Object { $_.id -eq $ta.id }
  "KIỂM-28d âm thanh: tiêu đề '$($ta.title)', loa $($ta.audible)"
  Expect "28d tab phát âm thanh hiện loa" ([bool]$ta.audible)
  Cmd ('{"cmd":"close","tab":' + $ta.id + '}'); Start-Sleep 1

  # Video và video nổi thật: trang video tự phát; rời tab thì video nổi lên.
  Cmd ('{"cmd":"new","url":"' + $base + '/pip.html"}'); Start-Sleep 4
  $tv = ActiveTab; $st = Probe
  "KIỂM-28e video: tab $($tv.id) đang phát video $(@($st.video) -contains $tv.id)"
  Expect "28e trang có video đang phát được nhận ra" (@($st.video) -contains $tv.id)
  Cmd ('{"cmd":"activate","tab":' + $tg.id + '}'); Start-Sleep 4
  $st = Probe
  "KIỂM-28e rời tab video: video nổi $(@($st.pip) -contains $tv.id)"
  Expect "28e rời tab video thì video nổi lên" (@($st.pip) -contains $tv.id)
  Shot "kiem-28e-video-noi.jpg"
  Cmd ('{"cmd":"close","tab":' + $tv.id + '}'); Start-Sleep 1
}

# KIỂM-26: bật đăng nhập riêng cho không gian mới rồi mở trang bằng chuột và bàn phím thật (hồ sơ mới tạo trên đĩa,
# Chromium tạo chậm một nhịp: trước bản sửa, tab quay mãi không có trang).
function ItemsOf($st) { $l = @(); foreach ($it in $st.space.items) { if ($it.kind -eq "tab") { $l += $it.tab } else { foreach ($t in $it.tabs) { $l += $t } } }; $l }
function OwnTab($like) { ItemsOf (Probe) | Where-Object { $_.url -like $like } | Select-Object -First 1 }
function WaitTitle($like, $secs) { for ($i = 0; $i -lt $secs; $i++) { Start-Sleep 1; $t = OwnTab $like; if ($t.title -like "*cookie:*") { return $t } }; return (OwnTab $like) }
$spB = $null
if (-not $p.HasExited) {
  Cmd '{"cmd":"space_add","name":"Thử riêng 2","icon":"","color":"green"}'; Start-Sleep 1.5
  $spB = (Probe).test.active_space
  Cmd ('{"cmd":"space_profile","space":' + $spB + ',"own":true}'); Start-Sleep 1
  Front
  $null = ClickSel 'button.new-tab[data-act="new"]'; Start-Sleep 1.2
  [System.Windows.Forms.SendKeys]::SendWait("$base/cookie.html{ENTER}")
  $tb = WaitTitle "*cookie.html" 15
  "KIỂM-26 không gian $spB vừa bật đăng nhập riêng, mở bằng chuột và bàn phím: tiêu đề '$($tb.title)', đang tải $($tb.loading) (đúng là cookie:trong)"
  Expect "26 mở trang ngay sau khi bật đăng nhập riêng" ($tb.title -like "*cookie:trong")
  Shot "kiem-26-dang-nhap-rieng-moi-bat.jpg"
  # Đặt cookie riêng của không gian này để lúc mở lại xem còn giữ không.
  Cmd ('{"cmd":"go","text":"' + $base + '/cookie.html?set=b"}'); Start-Sleep 3
  Cmd ('{"cmd":"go","text":"' + $base + '/cookie.html"}')
  $tb = WaitTitle "*cookie.html" 8
  "KIỂM-26 cookie riêng sau khi đặt: '$($tb.title)' (đúng là cookie:dw=b)"
  Expect "26 cookie riêng đặt được" ($tb.title -like "*cookie:dw=b")
  $tabB = $tb.id
  "KIỂM-26 tab trong không gian: $((ItemsOf (Probe) | ForEach-Object { "$($_.id) $($_.url)" }) -join ' | ')"
}
# KIỂM-27: tắt hẳn rồi mở lại Deskway, bấm chuột vào không gian có đăng nhập riêng và vào tab của nó.
if (-not $p.HasExited -and $spB) {
  Start-Sleep 4
  $sj = Get-Content (Join-Path $env:DESKWAY_PROFILE "session.json") -Raw -Encoding utf8 -ErrorAction SilentlyContinue | ConvertFrom-Json
  "KIỂM-27 phiên đã lưu trước khi tắt: tab $tabB = $(if ($sj -and $tabB) { $sj.tabs."$tabB".url } else { 'không có' })"
  # Thoát như người dùng (lệnh Thoát Deskway), để Chromium ghi cookie ra đĩa; chỉ ép tắt nếu quá 25 giây.
  Cmd '{"cmd":"quit"}'
  $gone = $p.WaitForExit(25000)
  "KIỂM-27 thoát Deskway: tự thoát $gone"
  # Thoát mà còn nhiều trang mở: không tiến trình nào được tắt ngang (lỗi Rust lúc dọn bộ nhớ riêng của luồng).
  $errq = @(Get-Content (Join-Path $out "stderr.txt") -ErrorAction SilentlyContinue)
  $atq = @($errq | Select-String "panicked" | ForEach-Object { $_.LineNumber })
  foreach ($l in $atq | Select-Object -First 1) { $errq[($l - 2)..([math]::Min($errq.Count - 1, $l + 45))] | ForEach-Object { "  | $_" } }
  Expect "KIỂM-27 thoát Deskway không có tiến trình tắt ngang ($($atq.Count) lần)" ($atq.Count -eq 0)
  if (-not $gone) { Stop-Process -Id $p.Id -ErrorAction SilentlyContinue; Start-Sleep 3 }
  Get-Process deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
  Remove-Item (Join-Path $out "cmds.jsonl") -ErrorAction SilentlyContinue
  $p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr-mo-lai.txt")
  Start-Sleep 20; $p.Refresh(); $h = $p.MainWindowHandle
  "KIỂM-27 mở lại Deskway: cửa sổ $h, đang chạy $(-not $p.HasExited)"
  Front
  $null = ClickSel ('#spaces [data-space="' + $spB + '"]'); Start-Sleep 2; Alive "bấm không gian có đăng nhập riêng sau khi mở lại"
  $st = Probe; $tc = ItemsOf $st | Where-Object { "$($_.id)" -eq "$tabB" } | Select-Object -First 1
  "KIỂM-27 không gian đang xem $($st.space.id) (cần $spB), tab $($tc.id) (cần $tabB); các tab: $((ItemsOf $st | ForEach-Object { "$($_.id) $($_.url)" }) -join ' | ')"
  if ($tc) {
    $others = @(TabsOf $st | Where-Object { $_.id -ne $tc.id })
    if ($others.Count -gt 0 -and "$($st.active)" -eq "$($tc.id)") { $null = ClickSel ('.tab[data-tab="' + $others[0].id + '"]'); Start-Sleep 1 }
    $null = ClickSel ('.tab[data-tab="' + $tc.id + '"]'); Start-Sleep 1; Alive "bấm tab ở không gian có đăng nhập riêng sau khi mở lại"
    for ($i = 0; $i -lt 15; $i++) { Start-Sleep 1; $tc = ItemsOf (Probe) | Where-Object { "$($_.id)" -eq "$tabB" } | Select-Object -First 1; if ($tc.title -like "*cookie:*") { break } }
  }
  "KIỂM-27 sau khi mở lại: tiêu đề '$($tc.title)', đang tải $($tc.loading) (đúng là cookie:dw=b)"
  "KIỂM-27 nhật ký: $((Select-String -Path (Join-Path $out 'stderr-mo-lai.txt') -Pattern 'deskway-space' -ErrorAction SilentlyContinue | Select-Object -Last 4 | ForEach-Object { $_.Line }) -join ' / ')"
  Expect "27 sau khi mở lại, tab ở không gian đăng nhập riêng có trang và còn cookie riêng" ($tc.title -like "*cookie:dw=b")
  Shot "kiem-27-mo-lai-dang-nhap-rieng.jpg"
}

# KIỂM-29: chỉ xoá cookie đúng hồ sơ của tab đã xác nhận, rồi xoá toàn bộ dữ liệu ở lần mở lại.
# Tất cả cookie/tệp ở đây thuộc hồ sơ CI tạm và trang HTTP loopback, không phải hồ sơ người dùng.
function CookieTitle($want) {
  $actual = ""
  for ($i = 0; $i -lt 10; $i++) {
    $state = Probe
    $actual = (TabsOf $state | Where-Object { "$($_.id)" -eq "$($state.active)" } | Select-Object -First 1).title
    $actual = CookieFixtureTitle $actual
    if ($actual -ceq $want) { break }
    Start-Sleep 1
  }
  if ($actual -cne $want) { Write-Host "  Cookie title: '$actual', expected '$want'" }
  return $actual
}
function CookieClearCmd($state, $prof) {
  Cmd (@{cmd="site_clear_cookies";tab=$state.active;url=$state.activeUrl;profile=$prof} | ConvertTo-Json -Compress)
}
$cookieUrl = "$base/cookie.html"
if (-not $p.HasExited -and $spB -and $tabB) {
  # Đặt hai cookie khác nhau, cùng địa chỉ, cả hai phải còn trước thao tác xoá.
  Cmd ('{"cmd":"space_switch","space":' + $sp0 + '}')
  Cmd ('{"cmd":"new","url":"' + $cookieUrl + '?set=main"}'); Start-Sleep 2
  Cmd ('{"cmd":"go","text":"' + $cookieUrl + '"}')
  Expect "29a cookie chung đã đặt" ((CookieTitle "cookie:dw=main") -ceq "cookie:dw=main")
  $tabMain = (Probe).active
  Cmd ('{"cmd":"space_switch","space":' + $spB + '}')
  Cmd ('{"cmd":"activate","tab":' + $tabB + '}')
  Cmd ('{"cmd":"go","text":"' + $cookieUrl + '?set=own"}'); Start-Sleep 2
  Cmd ('{"cmd":"go","text":"' + $cookieUrl + '"}')
  Expect "29a cookie riêng đã đặt" ((CookieTitle "cookie:dw=own") -ceq "cookie:dw=own")
  $ownState = Probe
  CookieClearCmd $ownState "" # Dấu xác nhận cũ từ hồ sơ chung: không được xoá.
  Cmd '{"cmd":"reload"}'
  Expect "29b bỏ lệnh xoá tới muộn khác hồ sơ" ((CookieTitle "cookie:dw=own") -ceq "cookie:dw=own")
  CookieClearCmd (Probe) $ownState.activeProfile
  Cmd '{"cmd":"reload"}'
  Expect "29c xoá cookie đúng hồ sơ riêng" ((CookieTitle "cookie:trong") -ceq "cookie:trong")
  Cmd ('{"cmd":"space_switch","space":' + $sp0 + '}')
  Cmd ('{"cmd":"activate","tab":' + $tabMain + '}')
  Cmd '{"cmd":"reload"}'
  Expect "29c hồ sơ chung không bị đăng xuất" ((CookieTitle "cookie:dw=main") -ceq "cookie:dw=main")

  # Không gian riêng tư: cookie ở RAM cũng xoá đúng context, không đụng hồ sơ chung.
  Cmd '{"cmd":"space_private"}'
  $spPrivate = (Probe).space.id
  Cmd ('{"cmd":"new","url":"' + $cookieUrl + '?set=private"}'); Start-Sleep 2
  Cmd ('{"cmd":"go","text":"' + $cookieUrl + '"}')
  Expect "29d cookie riêng tư đã đặt" ((CookieTitle "cookie:dw=private") -ceq "cookie:dw=private")
  CookieClearCmd (Probe) "private"
  Cmd '{"cmd":"reload"}'
  Expect "29d xoá cookie trong ngữ cảnh riêng tư" ((CookieTitle "cookie:trong") -ceq "cookie:trong")
  Cmd ('{"cmd":"space_remove","space":' + $spPrivate + '}')
  Cmd ('{"cmd":"space_switch","space":' + $sp0 + '}')
  Cmd ('{"cmd":"activate","tab":' + $tabMain + '}')
  Cmd '{"cmd":"reload"}'
  Expect "29d cookie chung vẫn còn" ((CookieTitle "cookie:dw=main") -ceq "cookie:dw=main")

  # Ghim dùng chung thật sự dùng context chung, kể cả đang ở không gian đăng nhập riêng.
  Cmd ('{"cmd":"share","tab":' + $tabMain + ',"on":true}')
  Cmd ('{"cmd":"space_switch","space":' + $spB + '}')
  Cmd ('{"cmd":"activate","tab":' + $tabB + '}')
  Cmd ('{"cmd":"go","text":"' + $cookieUrl + '?set=own2"}'); Start-Sleep 2
  Cmd ('{"cmd":"go","text":"' + $cookieUrl + '"}')
  Expect "29e cookie riêng đã đặt lại" ((CookieTitle "cookie:dw=own2") -ceq "cookie:dw=own2")
  Cmd ('{"cmd":"activate","tab":' + $tabMain + '}')
  Cmd '{"cmd":"reload"}'
  Expect "29e tab ghim dùng chung thấy cookie chung" ((CookieTitle "cookie:dw=main") -ceq "cookie:dw=main")
  $sharedState = Probe
  Expect "29e tab ghim ở không gian riêng vẫn báo hồ sơ chung" ($sharedState.activeProfile -eq "")
  CookieClearCmd $sharedState ""
  Cmd '{"cmd":"reload"}'
  Expect "29e xoá cookie của tab ghim dùng chung" ((CookieTitle "cookie:trong") -ceq "cookie:trong")
  Cmd ('{"cmd":"activate","tab":' + $tabB + '}')
  Cmd '{"cmd":"reload"}'
  Expect "29e đăng nhập riêng không bị xoá" ((CookieTitle "cookie:dw=own2") -ceq "cookie:dw=own2")
  # Tạo lại cookie chung để kiểm thật cả hai hồ sơ khi xoá tất cả.
  Cmd ('{"cmd":"activate","tab":' + $tabMain + '}')
  Cmd ('{"cmd":"go","text":"' + $cookieUrl + '?set=main2"}'); Start-Sleep 2
  Cmd ('{"cmd":"go","text":"' + $cookieUrl + '"}')
  Expect "29f cookie chung đã đặt lại" ((CookieTitle "cookie:dw=main2") -ceq "cookie:dw=main2")
  Cmd ('{"cmd":"activate","tab":' + $tabB + '}')
  Cmd 'page:localStorage.setItem("dwClearFixture","own-data");document.title="storage:"+localStorage.getItem("dwClearFixture")'
  Expect "29f dữ liệu trang riêng đã đặt" ((CookieTitle "storage:own-data") -ceq "storage:own-data")

  # Hồ sơ trên đĩa không mở trong lượt này; dùng tệp mô phỏng ở đúng đường dẫn CEF.
  $dummy = Join-Path $env:DESKWAY_PROFILE 'User Data\Space-cookie-fixture'
  foreach ($file in @('Network\Cookies','Network\Cookies-wal','Cache\fixture','Local Storage\fixture','Login Data','History','Preferences')) {
    $fp = Join-Path $dummy $file
    New-Item -ItemType Directory -Force (Split-Path $fp) | Out-Null
    Set-Content -LiteralPath $fp -Value 'fixture' -Encoding utf8
  }
  Cmd '{"cmd":"clear_data","history":false,"cookies":true,"cache":true,"site_data":true}'
  $markers = @("clear-cookies","clear-cache","clear-site-data")
  $pendingMarkers = @($markers | Where-Object { Test-Path (Join-Path $env:DESKWAY_PROFILE $_) })
  Expect "29f ba dấu chờ được ghi, chưa xoá khi đang chạy" ($pendingMarkers.Count -eq 3 -and (Test-Path (Join-Path $dummy 'Network\Cookies')))
  Cmd '{"cmd":"quit"}'
  $gone = $p.WaitForExit(25000)
  Expect "29f thoát trước khi xoá dữ liệu" $gone
  if (-not $gone) { Stop-Process -Id $p.Id -ErrorAction SilentlyContinue; Start-Sleep 3 }
  Get-Process deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
  Remove-Item (Join-Path $out "cmds.jsonl") -ErrorAction SilentlyContinue
  $p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr-sau-xoa.txt")
  Start-Sleep 20; $p.Refresh(); $h = $p.MainWindowHandle
  $remaining = @($markers | Where-Object { Test-Path (Join-Path $env:DESKWAY_PROFILE $_) })
  $remainingData = @(@('Network\Cookies','Network\Cookies-wal','Cache','Local Storage') | Where-Object { Test-Path (Join-Path $dummy $_) })
  $kept = @(@('Login Data','History','Preferences') | Where-Object { Test-Path (Join-Path $dummy $_) })
  Expect "29g mở lại xoá đúng dữ liệu của hồ sơ chưa mở" ($remaining.Count -eq 0 -and $remainingData.Count -eq 0 -and $kept.Count -eq 3)
  Front
  Cmd ('{"cmd":"space_switch","space":' + $spB + '}')
  Cmd ('{"cmd":"activate","tab":' + $tabB + '}')
  Cmd ('{"cmd":"go","text":"' + $cookieUrl + '"}')
  Expect "29g cookie thật của hồ sơ riêng không còn" ((CookieTitle "cookie:trong") -ceq "cookie:trong")
  Cmd 'page:document.title="storage:"+localStorage.getItem("dwClearFixture")'
  Expect "29g localStorage thật của hồ sơ riêng không còn" ((CookieTitle "storage:null") -ceq "storage:null")
  Cmd ('{"cmd":"activate","tab":' + $tabMain + '}')
  Cmd ('{"cmd":"go","text":"' + $cookieUrl + '"}')
  Expect "29g cookie thật của hồ sơ chung không còn" ((CookieTitle "cookie:trong") -ceq "cookie:trong")
}

# KIỂM-30: hai bảng nổi, dùng dữ liệu tiện ích giả trong hồ sơ CI; không gọi mở tiện ích thật.
if (-not $p.HasExited) {
  Cmd 'ui:send({cmd:"test_note",key:"siteKinds",value:JSON.stringify([siteConnection("deskway://settings",false).kind,siteConnection("chrome://extensions",false).kind,siteConnection("file:///C:/temp/test.txt",false).kind,siteConnection("https://example.org",false).kind,siteConnection("http://example.org",false).kind,siteConnection("https://example.org",true).kind])})'
  $kinds = (Probe).test_notes.siteKinds | ConvertFrom-Json
  Expect "30a phân loại nội bộ, tệp, HTTPS, HTTP, cảnh báo" (($kinds -join ",") -eq "local,local,local,secure,warning,warning")
  Cmd 'ui:(()=>{const old=extList;try{extList=[{id:"a".repeat(32),name:"Long <name>",enabled:true,pinned:true,popup:"index.html"},{id:"b".repeat(32),name:"b".repeat(32),enabled:false,pinned:false}];const el=document.createElement("div");el.innerHTML=extMenuHtml();send({cmd:"test_note",key:"extPanel",value:JSON.stringify({rows:el.querySelectorAll(".exrow").length,active:el.querySelector(".expin").getAttribute("aria-pressed"),escaped:el.textContent.includes("Long <name>")&&!el.querySelector("name"),unknown:!el.textContent.includes("b".repeat(32)),disabled:!!el.querySelector(".exrow.off [data-m^=extpage]"),manage:!!el.querySelector("[data-m=extmanage]"),store:!!el.querySelector("[data-m=webstore]")})})}finally{extList=old}})()'
  $ep = (Probe).test_notes.extPanel | ConvertFrom-Json
  Expect "30b menu tiện ích có trạng thái, tên an toàn, ghim, quản lý và cửa hàng" ($ep.rows -eq 2 -and $ep.active -eq "true" -and $ep.escaped -and $ep.unknown -and $ep.disabled -and $ep.manage -and $ep.store)
  Cmd '{"cmd":"open_settings"}'; Start-Sleep 2
  Cmd 'ui:(()=>{closeSiteInfo();renderSiteInfo();const el=$("#siteinfo");send({cmd:"test_note",key:"internalPanel",value:JSON.stringify({local:!!el.querySelector(".popup-mark.local"),noWeb:!el.querySelector("[data-si=cookies], [data-si=adblock], [data-si=boost]"),close:!!el.querySelector("[data-si=close]")})});closeSiteInfo()})()'
  $si = (Probe).test_notes.internalPanel | ConvertFrom-Json
  Expect "30c bảng Cài đặt không cảnh báo HTTP, không có công cụ trang web" ($si.local -and $si.noWeb -and $si.close)
}

"KIỂM-CHUỘT tổng: $dead lần tắt ngang"
"KIỂM tổng: $($script:sai) phép thử SAI (bài sẽ hỏng ở cuối win-ui.ps1 nếu khác 0)"
if ($dead -gt 0 -or $p.HasExited) { Write-Host "::error::Deskway tắt ngang khi bấm chuột thật (KIỂM-21/22)"; exit 1 }
