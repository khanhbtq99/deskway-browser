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
Away
Cmd ('{"cmd":"activate","tab":' + $vn + '}'); Start-Sleep 5
Shot "1-trang-chinh.jpg"

# Đảo tab và đảo con.
Cmd ('{"cmd":"group","tabs":[' + $yt + ',' + $wk + '],"name":"Giải trí"}'); Start-Sleep 1
$st = Probe; $isl = @($st.space.items | Where-Object { $_.kind -ne "tab" } | Select-Object -First 1).id
Cmd ('{"cmd":"island_child","island":' + $isl + '}'); Start-Sleep 2
Cmd ('{"cmd":"go","text":"https://vi.wikipedia.org/wiki/V%E1%BB%8Bnh_H%E1%BA%A1_Long"}'); Start-Sleep 2
Cmd ('{"cmd":"activate","tab":' + $wk + '}'); Start-Sleep 5
Shot "2-dao-tab-va-dao-con.jpg"

# Chia màn hình.
Cmd ('{"cmd":"activate","tab":' + $gh + '}'); Start-Sleep 2
Cmd ('{"cmd":"split","tab":' + $vn + '}'); Start-Sleep 6
Shot "3-chia-man-hinh.jpg"
Cmd '{"cmd":"unsplit"}'; Start-Sleep 1

# Xem nhanh liên kết (Shift+bấm).
Cmd ('{"cmd":"activate","tab":' + $vn + '}'); Start-Sleep 2
Cmd '{"cmd":"glance","url":"https://vi.wikipedia.org/wiki/Vi%E1%BB%87t_Nam"}'; Start-Sleep 6
Shot "4-xem-nhanh.jpg"
Cmd '{"cmd":"peek_close"}'; Start-Sleep 1

# Thanh bên thu gọn và thanh lệnh nổi giữa màn hình.
Cmd '{"cmd":"settings","patch":{"compact":true}}'; Start-Sleep 3; Away
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
Shot "5-thanh-ben-thu-gon.jpg"
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("thoi tiet ha noi"); Start-Sleep 3
Shot "6-thanh-lenh-noi.jpg"
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
Cmd '{"cmd":"settings","patch":{"compact":false}}'; Start-Sleep 2

# Giao diện tối.
Cmd ('{"cmd":"activate","tab":' + $yt + '}'); Start-Sleep 2
Cmd '{"cmd":"settings","patch":{"theme":"dark"}}'; Start-Sleep 4
Shot "7-giao-dien-toi.jpg"
Cmd ('{"cmd":"settings","patch":{"theme":"' + $theme0 + '"}}'); Start-Sleep 2

# Hai cửa sổ, mỗi cửa sổ một không gian.
Cmd ('{"cmd":"activate","tab":' + $vn + '}'); Start-Sleep 1
Cmd '{"cmd":"new_window"}'; Start-Sleep 6
$st = Probe; $w2 = @($st.test.win_spaces | ForEach-Object { $_[0] }) + @($st.test.cur_win) | Where-Object { $_ -ne 0 } | Select-Object -First 1
Cmd ('{"cmd":"focus_window","win":' + $w2 + '}'); Start-Sleep 1
Cmd '{"cmd":"go","text":"https://vi.wikipedia.org/wiki/Th%E1%BB%A7_%C4%91%C3%B4"}'; Start-Sleep 5
$hs = @([System.Windows.Automation.AutomationElement]::RootElement.FindAll([System.Windows.Automation.TreeScope]::Children, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ProcessIdProperty, $p.Id))) | ForEach-Object { [IntPtr]$_.Current.NativeWindowHandle })
"Cửa sổ Windows: $($hs.Count)"
[W]::ShowWindow($h, 9) | Out-Null; [W]::MoveWindow($h, 0, 0, 760, 600, $true) | Out-Null
$o = $hs | Where-Object { $_ -ne $h } | Select-Object -First 1
if ($o) { [W]::ShowWindow($o, 9) | Out-Null; [W]::MoveWindow($o, 264, 128, 760, 600, $true) | Out-Null; [W]::SetForegroundWindow($o) | Out-Null }
Start-Sleep 4; Away
Shot "8-hai-cua-so.jpg"
Stop-Process -Id $p.Id -ErrorAction SilentlyContinue; Start-Sleep 2
Get-Process deskway -ErrorAction SilentlyContinue | Stop-Process -Force
"--- nhật ký"; Get-Content (Join-Path $out "stderr.txt") -Tail 15 | Where-Object { $_ -notmatch "WARNING" }
