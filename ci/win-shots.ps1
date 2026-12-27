# Ảnh giới thiệu Deskway trên Windows thật (chỉ chạy ở nhánh shots): trang thật, cửa sổ phóng to.
param([string]$Dir)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms, UIAutomationClient, UIAutomationTypes
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool r);
  public struct RECT { public int L, T, R, B; }
}
"@
[W]::SetProcessDPIAware() | Out-Null
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$out = Join-Path $env:RUNNER_TEMP "win-shots"; New-Item -ItemType Directory -Force $out | Out-Null
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "shots-profile"
$env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_WAIT = "5400"
$env:DESKWAY_SELFTEST_URLS = "https://vnexpress.net/ https://www.youtube.com/ https://vi.wikipedia.org/wiki/H%C3%A0_N%E1%BB%99i https://github.com/"
Remove-Item Env:DESKWAY_SELFTEST_QUICK, Env:DESKWAY_SELFTEST_MODE, Env:DESKWAY_SELFTEST_NOEXIT, Env:DESKWAY_SELFTEST_LONG, Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue
$p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr.txt")
Start-Sleep 25
$p.Refresh(); $h = $p.MainWindowHandle
[W]::ShowWindow($h, 3) | Out-Null; [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 3

function Cmd($line) { Add-Content -Path (Join-Path $out "cmds.jsonl") -Value $line -Encoding utf8; Start-Sleep -Milliseconds 900 }
function Probe { Remove-Item (Join-Path $out "state.json") -ErrorAction SilentlyContinue; Cmd "probe"; Start-Sleep 1; Get-Content (Join-Path $out "state.json") -Raw -Encoding utf8 | ConvertFrom-Json }
function TabsOf($st) { $l = @(); foreach ($t in $st.space.pinned) { $l += $t }; foreach ($it in $st.space.items) { if ($it.kind -eq "tab") { $l += $it.tab } else { foreach ($t in $it.tabs) { $l += $t } } }; $l }
function TabId($st, $like) { (TabsOf $st | Where-Object { $_.url -like $like } | Select-Object -First 1).id }
function Shot($name, [switch]$full) {
  "  (${name}: Deskway đang chạy: $(-not $p.HasExited))"
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
  if ($full) { $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds }
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $codec = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
  $ep = New-Object System.Drawing.Imaging.EncoderParameters 1
  $ep.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality), 85L
  $f = Join-Path $out $name; $bmp.Save($f, $codec, $ep); $g.Dispose(); $bmp.Dispose()
  "BEGIN-IMAGE $name"; [Convert]::ToBase64String([IO.File]::ReadAllBytes($f)); "END-IMAGE"
}
function Click($x, $y, $right) {
  [W]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 150
  if ($right) { [W]::mouse_event(0x0008, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(0x0010, 0, 0, 0, [UIntPtr]::Zero) }
  else { [W]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero) }
}
function Away { [W]::SetCursorPos(900, 700) | Out-Null }

$st = Probe
$theme0 = $st.settings.theme
$vn = TabId $st "*vnexpress*"; $yt = TabId $st "*youtube*"; $wk = TabId $st "*wikipedia*"; $gh = TabId $st "*github*"
"Tab: vnexpress $vn, youtube $yt, wikipedia $wk, github $gh; giao diện $theme0"

# Dựng cảnh giống bản vẽ: ô ghim ở trên, đảo tab có đảo con, một tab ngủ, vài tab đã để yên.
Cmd '{"cmd":"settings","patch":{"theme":"light","panels":[{"name":"Zalo","url":"https://chat.zalo.me/"},{"name":"Messenger","url":"https://www.messenger.com/"}]}}'; Start-Sleep 2
Cmd ('{"cmd":"pin","tab":' + $gh + ',"on":true}'); Start-Sleep 1
Cmd ('{"cmd":"group","tabs":[' + $wk + ',' + $yt + '],"name":"Tìm hiểu Hà Nội"}'); Start-Sleep 1
$st = Probe; $isl = ($st.space.items | Where-Object { $_.kind -eq "island" } | Select-Object -First 1).id
Cmd ('{"cmd":"island_child","island":' + $isl + '}'); Start-Sleep 2
Cmd ('{"cmd":"go","text":"https://vi.wikipedia.org/wiki/V%E1%BB%8Bnh_H%E1%BA%A1_Long"}'); Start-Sleep 4
Cmd ('{"cmd":"new","url":"https://github.com/khanhbtq99/deskway-browser"}'); Start-Sleep 4
Cmd ('{"cmd":"activate","tab":' + $vn + '}'); Start-Sleep 2
Cmd ('{"cmd":"sleep","tab":' + $yt + '}'); Start-Sleep 1
$st = Probe
foreach ($t in TabsOf $st) {
  if ($t.url -like "*wiki/H*") { Cmd ("age " + $t.id + " 20") }
  if ($t.url -like "*deskway-browser*") { Cmd ("age " + $t.id + " 8") }
}
Start-Sleep 8; Away
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 1
Shot "1-dang-duyet-sang.jpg"
"GÓC-BO $(Get-Content (Join-Path $out corners.txt) -ErrorAction SilentlyContinue)"

# Mặt bàn: ghé từng tab một lúc để có ảnh, rồi mở mặt bàn.
foreach ($t in TabsOf $st) { if (-not $t.sleeping) { Cmd ('{"cmd":"activate","tab":' + $t.id + '}'); Start-Sleep 5 } }
Cmd ('{"cmd":"activate","tab":' + $vn + '}'); Start-Sleep 3
Cmd 'ui:__dw.toggleDesk()'; Start-Sleep 4
$st = Probe; "Mặt bàn mở: $($st.desk), ảnh tab trên đĩa: $($st.thumb_files)"
Shot "2a-mat-ban-sang.jpg"
Cmd '{"cmd":"settings","patch":{"theme":"dark"}}'; Start-Sleep 3
Shot "2b-mat-ban-toi.jpg"
Cmd '{"cmd":"settings","patch":{"theme":"light"}}'; Start-Sleep 2
$wkid = (TabsOf $st | Where-Object { $_.url -like "*wiki/H*" } | Select-Object -First 1).id
Cmd ('ui:closeDesk(' + $wkid + ')'); Start-Sleep 0.15
Shot "2c-to-lon-thanh-trang.jpg"
Start-Sleep 3
$st = Probe; "Sau khi bấm tờ: mặt bàn $($st.desk), tab đang mở $($st.active) (đúng là $wkid)"
Cmd ('{"cmd":"activate","tab":' + $vn + '}'); Start-Sleep 2
Cmd 'ui:document.getElementById("mem").click()'; Start-Sleep 2
Shot "2-bang-ram.jpg"
Cmd 'ui:document.getElementById("mempop")&&document.getElementById("mempop").remove()'; Start-Sleep 1

Cmd '{"cmd":"settings","patch":{"theme":"dark"}}'; Start-Sleep 4
Shot "3-dang-duyet-toi.jpg"
Cmd '{"cmd":"settings","patch":{"theme":"light"}}'; Start-Sleep 2

Cmd '{"cmd":"new"}'; Start-Sleep 4
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
Shot "4-tab-moi.jpg"

Cmd '{"cmd":"open_settings"}'; Start-Sleep 4
Shot "5-cai-dat-sang.jpg"

# Thanh lệnh nổi: khung vừa khít gợi ý.
Cmd ('{"cmd":"activate","tab":' + $vn + '}'); Start-Sleep 1
Cmd '{"cmd":"settings","patch":{"compact":true}}'; Start-Sleep 3; Away
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("thoi tiet ha noi"); Start-Sleep 3
Shot "6-thanh-lenh-noi.jpg"
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
# Thanh lệnh nổi trên trang trắng (Cài đặt) với địa chỉ nội bộ, rồi giao diện tối.
Cmd '{"cmd":"open_settings"}'; Start-Sleep 3; Away
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1.5
Shot "6b-thanh-lenh-noi-cai-dat.jpg"
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
Cmd '{"cmd":"settings","patch":{"theme":"dark"}}'; Start-Sleep 2
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("github"); Start-Sleep 2.5
Shot "6c-thanh-lenh-noi-toi.jpg"
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
Cmd ('{"cmd":"activate","tab":' + $vn + '}'); Start-Sleep 1
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("thoi tiet"); Start-Sleep 2.5
Shot "6d-thanh-lenh-noi-toi-trang-nhieu-hinh.jpg"
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
Cmd '{"cmd":"settings","patch":{"theme":"light"}}'; Start-Sleep 2
Cmd '{"cmd":"settings","patch":{"compact":false}}'; Start-Sleep 2
# Boost nổi ra ngoài thanh bên.
Cmd ('{"cmd":"activate","tab":' + $vn + '}'); Start-Sleep 2; Away
Cmd 'ui:openBoost(S.activeUrl)'; Start-Sleep 2
$st = Probe; "Cửa sổ con: $(($st.pops | ForEach-Object { $_.name + '=' + $_.visible }) -join ', ')"
Shot "7-boost-noi.jpg"
Cmd 'ui:closeBoost()'; Start-Sleep 1
# Thanh tiện ích: một tiện ích tắt, một bật chưa ghim, một bật và ghim; chỉ tiện ích ghim hiện trên thanh.
$extJs = 'ui:if(!window.__dwExtReal){window.__dwExtReal=__dw.extensions;__dw.extensions=()=>{}};__dwExtReal([{id:"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",name:"Khoá mật khẩu",enabled:false,pinned:true,icon:""},{id:"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",name:"Google Drive",enabled:true,pinned:false,icon:""},{id:"cccccccccccccccccccccccccccccccc",name:"uBlock Origin Lite",enabled:true,pinned:true,icon:""}]);renderExts()'
Cmd $extJs; Start-Sleep 1
Cmd 'ui:$("[data-ext-manage]").click()'; Start-Sleep 2
Shot "7b-tien-ich-menu.jpg"
Cmd 'ui:menu.hidden=true'; Start-Sleep 1

# Khung xem nhanh với nút mới.
Cmd ('{"cmd":"glance","url":"https://vi.wikipedia.org/wiki/H%E1%BB%93_G%C6%B0%C6%A1m"}'); Start-Sleep 4
Shot "8-xem-nhanh-sang.jpg"
# Rê chuột lên nút giữa (mở thành tab) để thấy trạng thái rê.
$st = Probe
if ($st.peek_bar) { $r = New-Object W+RECT; [W]::GetWindowRect($h, [ref]$r) | Out-Null; [W]::SetCursorPos(($r.L + $st.peek_bar[0] + 18), ($r.T + $st.peek_bar[1] + 54)) | Out-Null; Start-Sleep 1; Shot "8c-xem-nhanh-re-chuot.jpg"; Away }
Cmd '{"cmd":"peek_close"}'; Start-Sleep 1
Cmd '{"cmd":"settings","patch":{"theme":"dark"}}'; Start-Sleep 2
Cmd ('{"cmd":"glance","url":"https://vi.wikipedia.org/wiki/H%E1%BB%93_G%C6%B0%C6%A1m"}'); Start-Sleep 4
Shot "8b-xem-nhanh-toi.jpg"
Cmd '{"cmd":"peek_close"}'; Start-Sleep 1
Cmd '{"cmd":"settings","patch":{"theme":"light"}}'; Start-Sleep 1

# Mọi không gian.
Cmd '{"cmd":"space_add","name":"Công việc","icon":"work","color":"blue"}'; Start-Sleep 1
$st = Probe; $sp2 = @($st.spaces | Where-Object { $_.name -eq "Công việc" } | Select-Object -First 1).id
Cmd '{"cmd":"new","url":"https://github.com/zen-browser/desktop"}'; Start-Sleep 5
Cmd '{"cmd":"new","url":"https://www.timeanddate.com/weather/vietnam/hanoi"}'; Start-Sleep 6
Cmd '{"cmd":"space_add","name":"Riêng tư","icon":"private","color":"violet"}'; Start-Sleep 1
$st = Probe; $sp0 = @($st.spaces | Select-Object -First 1).id
Cmd ('{"cmd":"space_switch","space":' + $sp0 + '}'); Start-Sleep 2
Cmd 'ui:openOverview()'; Start-Sleep 5
Shot "9-moi-khong-gian-sang.jpg"
Cmd '{"cmd":"settings","patch":{"theme":"dark"}}'; Start-Sleep 3
Shot "9b-moi-khong-gian-toi.jpg"
Cmd '{"cmd":"settings","patch":{"theme":"light"}}'; Start-Sleep 1
Cmd 'ui:closeDesk()'; Start-Sleep 2

# Thanh địa chỉ đặt trên trang.
Cmd ('{"cmd":"activate","tab":' + $vn + '}'); Start-Sleep 1
Cmd '{"cmd":"settings","patch":{"bar_top":true}}'; Start-Sleep 4; Away
$st = Probe; "Thanh trên: mép trang $($st.top_inset); cửa sổ con: $(($st.pops | ForEach-Object { $_.name + '=' + $_.visible + ' ' + ($_.rect -join 'x') }) -join ', ')"
Shot "10a-thanh-tren-sang.jpg"
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("face"); Start-Sleep 3
Shot "10b-thanh-tren-goi-y.jpg"
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
# Bấm chuột thật vào ô địa chỉ trên trang rồi gõ.
$st = Probe; $tp = $st.pops | Where-Object { $_.name -eq "dw-top" }
if ($tp) {
  $r = New-Object W+RECT
  [W]::GetWindowRect($h, [ref]$r) | Out-Null
  Click ($r.L + $tp.rect[0] + 260) ($r.T + 22) $false; Start-Sleep 1
  [System.Windows.Forms.SendKeys]::SendWait("github"); Start-Sleep 3
  Shot "10b2-thanh-tren-bam-go.jpg"
  Cmd 'ui:send({cmd:"test_note",key:"bar",value:JSON.stringify({mode:barMode,float:!!topFloatOn.on,has:document.hasFocus(),errs:__dwErrs})})'
  "Thanh trên khi bấm và gõ: $((Probe).test_notes.bar)"
  "Nhật ký lúc đó: $((Select-String -Path (Join-Path $out 'stderr.txt') -Pattern 'deskway-peek|deskway-pop|deskway-cmd\] \{.cmd.:.(pop|top_drag|peek)' | Select-Object -Last 12 | ForEach-Object { $_.Line.Substring(0, [Math]::Min(160, $_.Line.Length)) }) -join ' / ')"
  [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
}
Cmd 'ui:openBoost(S.activeUrl)'; Start-Sleep 2
Shot "10c-thanh-tren-boost.jpg"
Cmd 'ui:closeBoost()'; Start-Sleep 1
Cmd $extJs; Start-Sleep 1
Cmd 'ui:$("[data-ext-manage]").click()'; Start-Sleep 2
Shot "10c2-thanh-tren-tien-ich.jpg"
Cmd 'ui:menu.hidden=true'; Start-Sleep 1
Cmd 'ui:closeBoost()'; Start-Sleep 1
Cmd '{"cmd":"settings","patch":{"theme":"dark"}}'; Start-Sleep 3
Shot "10d-thanh-tren-toi.jpg"
Cmd ('{"cmd":"new","url":"https://www.youtube.com/results?search_query=h%C3%A0+n%E1%BB%99i"}'); Start-Sleep 5
Shot "10e-thanh-tren-toi-youtube.jpg"
Cmd '{"cmd":"settings","patch":{"theme":"light","bar_top":false}}'; Start-Sleep 3
$st = Probe; "Về thanh bên: mép trang $($st.top_inset)"

# Tab mới: gõ địa chỉ vào ô giữa trang.
Cmd '{"cmd":"new"}'; Start-Sleep 3
[W]::GetWindowRect($h, [ref]$r) | Out-Null
[W]::SetCursorPos(($r.L + 272 + [int](($r.R - $r.L - 280) / 2)), ($r.T + 8 + 268)) | Out-Null; Start-Sleep 0.2
[W]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 0.5
[System.Windows.Forms.SendKeys]::SendWait("github.com/khanhbtq99"); Start-Sleep 0.5
Shot "11a-tab-moi-go-dia-chi.jpg"
[System.Windows.Forms.SendKeys]::SendWait("{ENTER}"); Start-Sleep 5
$st = Probe; "Tab mới gõ github.com/khanhbtq99: trang đang mở $($st.activeUrl)"

# Thanh bên hẹp nhất: đủ ba nút cửa sổ.
Cmd '{"cmd":"settings","patch":{"sidebar_width":200}}'; Start-Sleep 2
Shot "12-thanh-ben-hep.jpg"
Cmd '{"cmd":"settings","patch":{"sidebar_width":264}}'; Start-Sleep 1

# Menu chuột phải trên tab, sáng và tối.
$ctx = 'ui:(()=>{const t=document.querySelectorAll(".tab")[2];const r=t.getBoundingClientRect();t.dispatchEvent(new MouseEvent("contextmenu",{bubbles:true,cancelable:true,clientX:r.left+40,clientY:r.top+10}))})()'
Cmd $ctx; Start-Sleep 2
Shot "13-menu-chuot-phai-sang.jpg"
Cmd 'ui:menu.hidden=true'; Start-Sleep 1
Cmd '{"cmd":"settings","patch":{"theme":"dark"}}'; Start-Sleep 2
Cmd $ctx; Start-Sleep 2
Shot "13b-menu-chuot-phai-toi.jpg"
Cmd 'ui:menu.hidden=true'; Start-Sleep 1
# Cài đặt ở giao diện tối.
Cmd '{"cmd":"open_settings"}'; Start-Sleep 3
Shot "5b-cai-dat-toi.jpg"
# Bảng tải về (dữ liệu mẫu).
Cmd 'ui:S.downloads=[{id:1,name:"Deskway-Setup.exe",state:"running",received:52428800,total:142606336,speed:4194304,percent:37,path:""},{id:2,name:"bao-cao-thang-12.pdf",state:"done",received:1048576,total:1048576,path:"C:\\Users\\x\\Downloads\\bao-cao-thang-12.pdf"},{id:3,name:"anh-ha-noi.zip",state:"failed",received:0,total:30000000,path:""}];panelMode="downloads";$("#panel").hidden=false;renderDownloads()'; Start-Sleep 2
Shot "14-tai-ve-toi.jpg"
Cmd '{"cmd":"settings","patch":{"theme":"light"}}'; Start-Sleep 2
Cmd 'ui:renderDownloads()'; Start-Sleep 1
Shot "14b-tai-ve-sang.jpg"
Cmd 'ui:$("#panel").hidden=true'; Start-Sleep 1

$st = Probe; "RAM theo tab: $($st.mem_entries) tab, tổng $($st.mem_total) MB"
Stop-Process -Id $p.Id -ErrorAction SilentlyContinue; Start-Sleep 2
Get-Process deskway -ErrorAction SilentlyContinue | Stop-Process -Force
"--- nhật ký"; Get-Content (Join-Path $out "stderr.txt") -Tail 15 | Where-Object { $_ -notmatch "WARNING" }
