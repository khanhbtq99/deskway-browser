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
$env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_WAIT = "900"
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

# Mặt bàn: ghé từng tab một lúc để có ảnh, rồi mở mặt bàn.
foreach ($t in TabsOf $st) { if (-not $t.sleeping) { Cmd ('{"cmd":"activate","tab":' + $t.id + '}'); Start-Sleep 3 } }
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
Cmd '{"cmd":"settings","patch":{"compact":false}}'; Start-Sleep 2
$st = Probe; "RAM theo tab: $($st.mem_entries) tab, tổng $($st.mem_total) MB"
Stop-Process -Id $p.Id -ErrorAction SilentlyContinue; Start-Sleep 2
Get-Process deskway -ErrorAction SilentlyContinue | Stop-Process -Force
"--- nhật ký"; Get-Content (Join-Path $out "stderr.txt") -Tail 15 | Where-Object { $_ -notmatch "WARNING" }
