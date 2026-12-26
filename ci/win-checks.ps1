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


# ---------------- Bấm chuột thật vào các nút Khánh dùng hằng ngày ----------------
# Lấy chỗ của một phần tử trong thanh bên (thanh bên tự báo qua test_note), rồi bấm chuột thật vào giữa nó.
function SelRect($sel) {
  $js = 'ui:(()=>{const e=document.querySelector(' + (ConvertTo-Json $sel -Compress) + ');const r=e&&e.getClientRects().length?e.getBoundingClientRect():null;send({cmd:"test_note",key:"rect",value:r?JSON.stringify([r.x,r.y,r.width,r.height]):"none"})})()'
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
      Click ($r.L + $bx + 20) ($r.T + $by + 20 + $btn * 46)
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
# Đóng bằng bấm ra vùng tối, và bằng Ctrl+O.
if (-not $p.HasExited) {
  Cmd ('{"cmd":"glance","url":"' + $base + '/links.html"}'); Start-Sleep 3
  # Bấm vào phần trang bị phủ tối (góc dưới trái của trang, ngoài khung), không phải thanh bên.
  $av = (Probe).active_view
  if ($av) { Click ([int]$av[0] + 30) ([int]($av[1] + $av[3] - 30)) } else { [W]::GetWindowRect($h, [ref]$r) | Out-Null; Click ($r.R - 60) ($r.B - 30) }
  Start-Sleep 2; Alive "bấm vùng tối"
  "KIỂM-21b bấm vùng tối quanh khung: khung còn mở = $((Probe).peek_open)"
  Cmd ('{"cmd":"glance","url":"' + $base + '/links.html"}'); Start-Sleep 3
  [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.3
  [System.Windows.Forms.SendKeys]::SendWait("^o"); Start-Sleep 2.5; Alive "Ctrl+O"
  $st = Probe; "KIỂM-21c Ctrl+O: khung còn mở = $($st.peek_open)"
  if (-not $st.peek_open) { Cmd ('{"cmd":"close","tab":' + $st.active + '}'); Start-Sleep 1 }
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
    $null = ClickSel ('#spaces [data-space="' + $sp0 + '"]'); Start-Sleep 1.5
  }
  $null = ClickSel '.island-head'; Start-Sleep 1; Alive "bấm đầu đảo"
  $null = ClickSel '.island-head'; Start-Sleep 1
  "KIỂM-22b bấm đầu đảo hai lần: Deskway chạy $(-not $p.HasExited)"
  $dr = SelRect '#app [data-act="desk"]'; "  (nút mặt bàn ở $($dr -join ','))"
  $null = ClickSel '#app [data-act="desk"]'; Start-Sleep 3; Alive "nút mặt bàn"
  Shot "kiem-22c-nut-mat-ban.jpg"
  $st = Probe; "KIỂM-22c nút mặt bàn: mở = $($st.desk)"
  $sheet = SelRect '.dgrid .dsheet[data-desk-tab]'
  if ($sheet) {
    $want = $null
    Cmd 'ui:send({cmd:"test_note",key:"sheet",value:String(document.querySelector(".dgrid .dsheet[data-desk-tab]").dataset.deskTab)})'; Start-Sleep 0.4
    $want = (Probe).test_notes.sheet
    $null = ClickSel '.dgrid .dsheet[data-desk-tab]'; Start-Sleep 2.5; Alive "bấm tờ trên mặt bàn"
    $st = Probe; "KIỂM-22d bấm tờ: mặt bàn mở = $($st.desk), tab đang xem $($st.active) (đúng là $want)"
  }
  if ((Probe).desk) { Cmd 'ui:__dw.toggleDesk()'; Start-Sleep 1 }
  $null = ClickSel '#mem'; Start-Sleep 1.5; Alive "bấm dải RAM"
  $n0 = @(TabsOf (Probe) | Where-Object { $_.sleeping }).Count
  $null = ClickSel '#mempop [data-sleep]'; Start-Sleep 2; Alive "nút cho ngủ trong bảng RAM"
  $n1 = @(TabsOf (Probe) | Where-Object { $_.sleeping }).Count
  "KIỂM-22e bảng RAM, nút cho ngủ: tab ngủ $n0 -> $n1"
  [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 0.5
  $wt = TabsOf (Probe) | Where-Object { -not $_.sleeping -and $_.url -like "http*" } | Select-Object -First 1
  $tsel = if ($wt) { '.tab[data-tab="' + $wt.id + '"]' } else { '.tab[data-tab]:not(.sleeping)' }
  $null = ClickSel $tsel $true; Start-Sleep 1; Alive "chuột phải trên tab"
  $m = SelRect '#menu:not([hidden])'
  "KIỂM-22f chuột phải trên tab: có menu = $([bool]$m)"
  $null = ClickSel '#menu [data-m^="boost:"]'; Start-Sleep 3; Alive "mục Boost trong menu"
  $b = SelRect '#boost'
  $cp = (Probe).pops | Where-Object { $_.name -eq "dw-card" }
  "KIỂM-22g Boost từ menu chuột phải: bảng hiện = $([bool]$b -or [bool]$cp.visible) (trong thanh bên $([bool]$b), nổi bên ngoài $([bool]$cp.visible))"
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
  } else { "KIỂM-24 không mở được bảng Boost nổi (hiện $($cp.visible), nút $dn)"; Cmd 'ui:closeBoost&&closeBoost()' }
  Alive "bấm trong bảng nổi"
}

# KIỂM-23: thanh địa chỉ đổi chỗ ngay, không mở lại; bấm chuột thật vào ô địa chỉ trên trang rồi gõ.
if (-not $p.HasExited) {
  Cmd '{"cmd":"settings","patch":{"bar_top":true}}'; Start-Sleep 4
  $st = Probe; $top = $st.pops | Where-Object { $_.name -eq "dw-top" }
  "KIỂM-23 thanh trên: có = $([bool]$top), hiện = $($top.visible), mép trang $($st.top_inset)"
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
    } else { "KIỂM-23 không thấy nút Lùi ở thanh trên" }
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
if ($p.HasExited -and $dead -eq 0) { $dead++; Show-DwCrash "KIỂM-20" }
}
"KIỂM-CHUỘT tổng: $dead lần tắt ngang"
if ($dead -gt 0 -or $p.HasExited) { Write-Host "::error::Deskway tắt ngang khi bấm chuột thật (KIỂM-21/22)"; exit 1 }
