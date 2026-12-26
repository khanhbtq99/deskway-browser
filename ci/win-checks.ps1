# Kiểm tra tự động trên Windows các tính năng chưa thử bằng tay: điều khiển Deskway qua file lệnh (chỉ khi chạy thử),
# kết hợp bàn phím, chuột thật. Gọi từ win-ui.ps1 khi Deskway đang mở: cần $out, $h, $r, $p, $exe, hàm Click, Shot.
function Cmd($line) { Add-Content -Path (Join-Path $out "cmds.jsonl") -Value $line -Encoding utf8; Start-Sleep -Milliseconds 900 }
function Probe { Remove-Item (Join-Path $out "state.json") -ErrorAction SilentlyContinue; Cmd "probe"; Start-Sleep 1; Get-Content (Join-Path $out "state.json") -Raw -Encoding utf8 | ConvertFrom-Json }
function TabsOf($st) { $l = @(); foreach ($t in $st.space.pinned) { $l += $t }; foreach ($it in $st.space.items) { if ($it.kind -eq "tab") { $l += $it.tab } else { foreach ($t in $it.tabs) { $l += $t } } }; $l }
$base = "http://127.0.0.1:8770/test-pages"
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
Cmd ('{"cmd":"new","url":"' + $base + '/cookie.html"}'); Start-Sleep 4
$st = Probe
$t1 = (TabsOf $st | Where-Object { $_.url -like "*cookie.html" } | Select-Object -First 1).title
"KIỂM-1 đăng nhập riêng: tab ở không gian riêng thấy '$t1' (đúng là cookie:trong); thư mục hồ sơ có trên đĩa: $(Test-Path (Join-Path $env:DESKWAY_PROFILE "User Data\Space-kg$sp1"))"
Cmd ('{"cmd":"space_switch","space":' + $sp0 + '}'); Start-Sleep 1
Cmd ('{"cmd":"go","text":"' + $base + '/cookie.html"}'); Start-Sleep 3
$st = Probe
$t0 = (TabsOf $st | Where-Object { $_.url -like "*cookie.html" } | Select-Object -First 1).title
"KIỂM-1b không gian thường vẫn thấy cookie: '$t0' (đúng là cookie:dw=1)"

# 2. Cho cả không gian ngủ.
Cmd ('{"cmd":"new","url":"' + $base + '/article.html?k=2"}'); Start-Sleep 2
Cmd ('{"cmd":"new","url":"' + $base + '/links.html?k=2"}'); Start-Sleep 2
$st = Probe; $before = $st.test.live.Count
Cmd ('{"cmd":"sleep_space","space":' + $sp0 + ',"others":false}'); Start-Sleep 2
$st = Probe; $after = $st.test.live.Count
"KIỂM-2 cho không gian ngủ: tab đang chạy $before -> $after"

# 3. Ctrl+lăn chuột trên thanh bên đổi không gian.
$st = Probe; $a0 = $st.test.active_space
[W]::SetCursorPos(($r.L + 200), ($r.T + 400)) | Out-Null; Start-Sleep 0.5
[W]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 100
[W]::mouse_event(0x0800, 0, 0, [uint32]4294967176, [UIntPtr]::Zero); Start-Sleep -Milliseconds 300
[W]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero); Start-Sleep 2
$st = Probe
"KIỂM-3 Ctrl+lăn chuột: không gian $a0 -> $($st.test.active_space)"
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
Cmd '{"cmd":"settings","patch":{"keys":{}}}'
Start-Sleep 1
# 7b. Phím mặc định có Ctrl+Alt (chia lưới Ctrl+Alt+G) có ăn không.
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
[System.Windows.Forms.SendKeys]::SendWait("^%g"); Start-Sleep 2
$st = Probe
"KIỂM-7b Ctrl+Alt+G: chia màn hình = '$($st.split -join ',')', kiểu $($st.splitMode)"
Cmd '{"cmd":"unsplit"}'

# 8. Mở cùng Windows.
Cmd '{"cmd":"settings","patch":{"launch_on_login":true}}'; Start-Sleep 1
$run = (Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -ErrorAction SilentlyContinue).PSObject.Properties | Where-Object { $_.Name -like "*Deskway*" } | ForEach-Object { "$($_.Name)=$($_.Value)" }
"KIỂM-8 mở cùng Windows: $run"
Cmd '{"cmd":"settings","patch":{"launch_on_login":false}}'; Start-Sleep 1
$run2 = (Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -ErrorAction SilentlyContinue).PSObject.Properties | Where-Object { $_.Name -like "*Deskway*" }
"KIỂM-8b tắt lại thì gỡ: $(-not $run2)"

# 9. Gợi ý tìm kiếm khi gõ.
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("thoi tiet ha"); Start-Sleep 3
Shot "kiem-9-goi-y-tim-kiem.jpg"
"KIỂM-9 gợi ý tìm kiếm: $((Select-String -Path (Join-Path $out "stderr.txt") -Pattern "deskway-suggest" | Select-Object -Last 3 | ForEach-Object { $_.Line }) -join ' / ')"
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
$l0 = $r.L; $t0 = $r.T
DragFrom ($r.L + 700) ($r.T + 3)
[W]::GetWindowRect($h, [ref]$r) | Out-Null
"KIỂM-12b kéo ở dải trên trang: cửa sổ dời ($($r.L - $l0), $($r.T - $t0))"

# 13. Đảo lồng nhau: tạo đảo con trong một đảo có sẵn, xem đảo con có ghi đảo cha và nằm trong đảo cha.
$st = Probe
$isl = @($st.space.items | Where-Object { $_.kind -ne "tab" })
if ($isl.Count -ge 1) {
  $pid13 = $isl[0].id
  Cmd ('{"cmd":"island_child","island":' + $pid13 + '}'); Start-Sleep 2
  $st = Probe
  $kids = @($st.space.items | Where-Object { $_.kind -ne "tab" -and $_.parent -eq $pid13 })
  "KIỂM-13 đảo con: đảo cha $pid13 có $($kids.Count) đảo con"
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
Shot "kiem-17-hai-cua-so.jpg"
Cmd ('{"cmd":"focus_window","win":' + $w2 + '}'); Start-Sleep 1.5
Cmd ('{"cmd":"new","url":"' + $base + '/links.html?cuaso=2"}'); Start-Sleep 3
$st = Probe; $t2 = $st.active
"KIỂM-17b tab mới ở cửa sổ $w2 : tab $t2, nằm ở cửa sổ $(TabWin $st $t2), đang dùng $($st.test.cur_win)"
Cmd '{"cmd":"focus_window","win":0}'; Start-Sleep 1.5
$st = Probe; "KIỂM-17c về cửa sổ chính: đang dùng $($st.test.cur_win), không gian $($st.test.active_space) (đúng là $mainSpace)"
Shot "kiem-17b-ve-cua-so-chinh.jpg"
Cmd ('{"cmd":"close_window","win":' + $w2 + '}'); Start-Sleep 3
$st = Probe
"KIỂM-17d đóng cửa sổ $w2 : còn $($st.test.windows) cửa sổ, đang dùng $($st.test.cur_win); tab $t2 nằm ở cửa sổ $(TabWin $st $t2); Deskway chạy: $(-not $p.HasExited)"
"KIỂM-17 nhật ký: $((Select-String -Path (Join-Path $out "stderr.txt") -Pattern "deskway-win" | Select-Object -Last 6 | ForEach-Object { $_.Line }) -join ' / ')"
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
[System.Windows.Forms.SendKeys]::SendWait("^n"); Start-Sleep 5
$st = Probe; "KIỂM-17e Ctrl+N: $($st.test.windows) cửa sổ"
$w3 = @($st.test.win_spaces | ForEach-Object { $_[0] }) + @($st.test.cur_win) | Where-Object { $_ -ne 0 } | Select-Object -First 1
if ($w3) { Cmd ('{"cmd":"close_window","win":' + $w3 + '}'); Start-Sleep 3 }
$st = Probe; "KIỂM-17f đóng lại: $($st.test.windows) cửa sổ; Deskway chạy: $(-not $p.HasExited)"
Start-Sleep 3; "KIỂM-17 RAM sau khi đóng: $(DwMem) MB"
Cmd '{"cmd":"focus_window","win":0}'; Start-Sleep 1

# KIỂM-18: tab nóng lạnh. Mỗi tab đang chạy phải báo RAM; bảng RAM mở được.
Start-Sleep 6
$st = Probe
"KIỂM-18 RAM theo tab: $($st.mem_entries) tab báo số, tổng $($st.mem_total) MB (Deskway tổng $(DwMem) MB); nóng lạnh bật: $($st.settings.tab_temps)"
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
Shot "kiem-19-mat-ban.jpg"
Cmd 'ui:__dw.toggleDesk()'; Start-Sleep 2
$st = Probe; "KIỂM-19 đóng mặt bàn: $($st.desk); Deskway chạy: $(-not $p.HasExited)"

# KIỂM-20: trang không bao giờ bị thu nhỏ sau khi Deskway chụp ảnh tab (lỗi 0.2.69: trang kẹt ở nửa cỡ, góc trên trái).
# Trang thử tô kín một màu; góc dưới phải phần trang phải mang màu đó. Bị thu nhỏ thì góc đó trắng.
function PageFull($label) {
  [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.4
  [W]::GetWindowRect($h, [ref]$r) | Out-Null
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $sb = 272; $pw = $r.R - $r.L - $sb - 8; $ph = $r.B - $r.T - 16
  $c = $bmp.GetPixel([math]::Min($b.Width - 1, $r.L + $sb + [int]($pw * 0.9)), [math]::Min($b.Height - 1, $r.T + 8 + [int]($ph * 0.9)))
  $c2 = $bmp.GetPixel([math]::Min($b.Width - 1, $r.L + $sb + [int]($pw * 0.6)), [math]::Min($b.Height - 1, $r.T + 8 + [int]($ph * 0.6)))
  $g.Dispose(); $bmp.Dispose()
  $ok = ($c.R -gt 150 -and $c.G -lt 90 -and $c.B -gt 40 -and $c.B -lt 160) -and ($c2.R -gt 150 -and $c2.G -lt 90)
  "KIỂM-20 $label : góc dưới phải trang $($c.R),$($c.G),$($c.B); giữa $($c2.R),$($c2.G),$($c2.B) -> $(if ($ok) { 'đủ cỡ' } else { 'BỊ THU NHỎ' })"
  return $ok
}
function ActiveId { (Probe).active }
$bad = 0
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
