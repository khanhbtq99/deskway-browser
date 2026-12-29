# Thử giao diện trên Windows thật (máy của GitHub Actions): mở trang Thư viện, bấm phím tắt,
# bấm chuột phải trong trang, kéo mép thanh bên. Mỗi bước chụp màn hình, in ra nhật ký dạng base64.
param([string]$Dir)
. (Join-Path $PSScriptRoot "win-dumps.ps1")
Enable-DwDumps
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool r);
  [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
  public struct RECT { public int L, T, R, B; }
}
"@
[W]::SetProcessDPIAware() | Out-Null
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$out = Join-Path $env:RUNNER_TEMP "win-ui"; New-Item -ItemType Directory -Force $out | Out-Null
# Đăng ký trình duyệt với Windows (như bấm "Đặt làm mặc định") và kiểm tra khoá đăng ký, lối tắt menu Start.
# Deskway.exe (bootstrap của CEF) chạy trong thư mục của nó, nên file kết quả nằm cạnh Deskway.exe.
$exeDir = Split-Path -Parent (Resolve-Path $exe).Path
Start-Process -Wait -WorkingDirectory $exeDir -FilePath $exe -ArgumentList "--register-browser"
"Đăng ký: $(Get-Content (Join-Path $exeDir deskway-register.txt) -ErrorAction SilentlyContinue)"; Remove-Item (Join-Path $exeDir deskway-register.txt) -ErrorAction SilentlyContinue
"Khoá RegisteredApplications: $((Get-ItemProperty HKCU:\Software\RegisteredApplications -ErrorAction SilentlyContinue).Deskway)"
"Lệnh mở liên kết: $((Get-ItemProperty 'HKCU:\Software\Classes\DeskwayURL\shell\open\command' -ErrorAction SilentlyContinue).'(default)')"
"Lối tắt menu Start: $(Test-Path (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Deskway.lnk'))"
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "wui-profile"
# Bài tự thử trong Deskway (nhóm tab, chia đôi, mở cửa hàng rồi tự thoát mã 0) chỉ chạy sau DESKWAY_SELFTEST_WAIT giây:
# phải dài hơn cả bước này, nếu không Deskway "tắt" giữa chừng mà không phải lỗi.
$env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_WAIT = "5400"
$env:DESKWAY_SELFTEST_URLS = "deskway://library https://example.com/"
Remove-Item Env:DESKWAY_SELFTEST_QUICK, Env:DESKWAY_SELFTEST_MODE, Env:DESKWAY_COLD_NOTRIM -ErrorAction SilentlyContinue
# Nạp tiện ích thử: tiêu đề tab example.com phải có "[dw-ext]" nếu tiện ích Chrome chạy trong tab.
$extDir = (Resolve-Path ci/test-extension).Path
$env:DESKWAY_CHROMIUM_FLAGS = "--load-extension=$extDir --disable-features=DisableLoadExtensionCommandLineSwitch"
# Nếu có tiến trình tắt ngang (lỗi Rust), in ngăn xếp: bật in ngăn xếp và đặt tệp pdb (chỉ ở máy thử) cạnh Deskway.
$env:RUST_BACKTRACE = "1"
if (Test-Path "dist/pdb") { Copy-Item "dist/pdb/*.pdb" (Split-Path $exe) -Force -ErrorAction SilentlyContinue }
$p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr.txt")
Start-Sleep 20
$p.Refresh()
$h = $p.MainWindowHandle
"Cửa sổ: $h"
[W]::SetForegroundWindow($h) | Out-Null
$r = New-Object W+RECT; [W]::GetWindowRect($h, [ref]$r) | Out-Null
"Khung cửa sổ: $($r.L),$($r.T) - $($r.R),$($r.B)"

function Shot($name) {
  "  (${name}: Deskway đang chạy: $(-not $p.HasExited))"
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $codec = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
  $ep = New-Object System.Drawing.Imaging.EncoderParameters 1
  $ep.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality), 70L
  $f = Join-Path $out $name; $bmp.Save($f, $codec, $ep); $g.Dispose(); $bmp.Dispose()
  "BEGIN-IMAGE $name"; [Convert]::ToBase64String([IO.File]::ReadAllBytes($f)); "END-IMAGE"
}
function Click($x, $y, $right) {
  [W]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 150
  if ($right) { [W]::mouse_event(0x0008, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(0x0010, 0, 0, 0, [UIntPtr]::Zero) }
  else { [W]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero) }
}

Shot "win-1-mo.jpg"
# Trang Thư viện bằng phím tắt.
[System.Windows.Forms.SendKeys]::SendWait("^h"); Start-Sleep 3
Shot "win-2-lich-su.jpg"
# Mở tab example.com rồi bấm chuột phải giữa trang.
[System.Windows.Forms.SendKeys]::SendWait("^3"); Start-Sleep 3
$cx = [int](($r.L + 264 + $r.R) / 2); $cy = [int](($r.T + $r.B) / 2)
Click $cx $cy $true; Start-Sleep 2
Shot "win-3-chuot-phai.jpg"
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
# Ctrl+D thêm dấu trang, rồi xem danh sách dấu trang.
[System.Windows.Forms.SendKeys]::SendWait("^d"); Start-Sleep 1
Shot "win-4-them-dau-trang.jpg"
[System.Windows.Forms.SendKeys]::SendWait("^+o"); Start-Sleep 3
Shot "win-5-dau-trang.jpg"
# Kéo mép phải thanh bên (mặc định rộng 264 px) thêm 120 px.
$x0 = $r.L + 263; $y0 = $r.T + 400
[W]::SetCursorPos($x0, $y0) | Out-Null; Start-Sleep -Milliseconds 300
[W]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
for ($i = 1; $i -le 12; $i++) { [W]::SetCursorPos($x0 + 10 * $i, $y0) | Out-Null; Start-Sleep -Milliseconds 40 }
[W]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 2
Shot "win-6-keo-thanh-ben.jpg"
# Kéo hàng trên cùng của thanh bên để di chuyển cửa sổ (thanh bên giờ là lớp nổi, phải còn kéo được).
"Cửa sổ đang phóng to: $([W]::IsZoomed($h))"
if ([W]::IsZoomed($h)) { [W]::ShowWindow($h, 9) | Out-Null; Start-Sleep 1 }
[W]::MoveWindow($h, 0, 0, 1000, 700, $true) | Out-Null; Start-Sleep 2
[W]::GetWindowRect($h, [ref]$r) | Out-Null
$x0 = $r.L + 150; $y0 = $r.T + 16
[W]::SetCursorPos($x0, $y0) | Out-Null; Start-Sleep -Milliseconds 300
[W]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
for ($i = 1; $i -le 10; $i++) { [W]::SetCursorPos($x0 + 6 * $i, $y0 + 4 * $i) | Out-Null; Start-Sleep -Milliseconds 40 }
[W]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 1
$r2 = New-Object W+RECT; [W]::GetWindowRect($h, [ref]$r2) | Out-Null
"Kéo cửa sổ: từ $($r.L),$($r.T) tới $($r2.L),$($r2.T) (cần dịch khoảng 60,40)"
$r = $r2
# Thu gọn kiểu Zen: Ctrl+Shift+S, thanh bên ẩn; rê chuột ra mép trái, thanh bên hiện đè lên trang.
[W]::SetCursorPos($r.L + 600, $r.T + 300) | Out-Null
[System.Windows.Forms.SendKeys]::SendWait("^+s"); Start-Sleep 2
Shot "win-7-thu-gon.jpg"
# Mép ngoài 4-5 px là viền kéo đổi cỡ cửa sổ của Windows; khe thanh bên nằm ngay trong đó.
[W]::SetCursorPos($r.L + 10, $r.T + 300) | Out-Null; Start-Sleep -Milliseconds 200; [W]::SetCursorPos($r.L + 11, $r.T + 301) | Out-Null; Start-Sleep 2
Shot "win-8-re-chuot-mep-trai.jpg"
[W]::SetCursorPos($r.L + 700, $r.T + 300) | Out-Null; Start-Sleep 2
Shot "win-9-roi-chuot.jpg"
[System.Windows.Forms.SendKeys]::SendWait("^+s"); Start-Sleep 1
# Xem nhanh kiểu Glance: Shift+bấm một liên kết, khung nổi có nền mờ và cột nút; Ctrl+O mở thành tab.
[System.Windows.Forms.SendKeys]::SendWait("^t"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("data:text/html,<a href=https://example.org/ style=display:block;height:100vh;font-size:48px>Glance</a>{ENTER}"); Start-Sleep 3
$gx = [int](($r.L + 300 + $r.R) / 2); $gy = [int](($r.T + $r.B) / 2)
[W]::SetCursorPos($gx, $gy) | Out-Null; Start-Sleep -Milliseconds 200
[W]::keybd_event(0x10, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 100
[W]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 100; [W]::keybd_event(0x10, 0, 2, [UIntPtr]::Zero); Start-Sleep 4
Shot "win-11-xem-nhanh.jpg"
# Bấm ra ngoài khung (góc trên trái của trang) để đóng, rồi mở lại để thử Ctrl+O.
Click ($r.L + 420) ($r.T + 30) $false; Start-Sleep 2
Shot "win-11b-bam-ra-ngoai.jpg"
[W]::SetCursorPos($gx, $gy) | Out-Null; Start-Sleep -Milliseconds 200
[W]::keybd_event(0x10, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 100
[W]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 100; [W]::keybd_event(0x10, 0, 2, [UIntPtr]::Zero); Start-Sleep 4
[System.Windows.Forms.SendKeys]::SendWait("^o"); Start-Sleep 3
Shot "win-12-xem-nhanh-thanh-tab.jpg"
# Không gian: Ctrl+Alt+→ sang không gian kế (nền nhuộm màu không gian), Alt+1 về lại.
[System.Windows.Forms.SendKeys]::SendWait("^%{RIGHT}"); Start-Sleep 2
Shot "win-13-khong-gian-ke.jpg"
[System.Windows.Forms.SendKeys]::SendWait("%1"); Start-Sleep 2
Shot "win-14-alt-1.jpg"
# Trang thử trên máy: hỏi lưu mật khẩu, video nổi, chụp màn hình, Lùi để đóng tab.
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
function FindEl($names, $secs) {
  $root = [System.Windows.Automation.AutomationElement]::RootElement
  for ($i = 0; $i -lt $secs; $i++) {
    foreach ($n in $names) {
      $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $n
      $e = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $c)
      if ($e) { return $e }
    }
    Start-Sleep 1
  }
  return $null
}
function PressEl($e) {
  try { $e.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke() }
  catch { $b = $e.Current.BoundingRectangle; Click ([int]($b.X + $b.Width / 2)) ([int]($b.Y + $b.Height / 2)) $false }
}
$ciroot = (Resolve-Path (Join-Path $PSScriptRoot ".")).Path
$web = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList @("-m", "http.server", "8770", "--bind", "127.0.0.1", "--directory", $ciroot)
Start-Sleep 2
[W]::SetForegroundWindow($h) | Out-Null
[System.Windows.Forms.SendKeys]::SendWait("^t"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("http://127.0.0.1:8770/login-site/save.html{ENTER}"); Start-Sleep 7
Shot "win-15-hoi-luu-mat-khau.jpg"
$save = FindEl @("Lưu") 5
if ($save) { PressEl $save; Start-Sleep 2; "Bấm Lưu mật khẩu: xong" } else { "Không thấy nút Lưu mật khẩu" }
"Kho mật khẩu đã có file: $(Test-Path (Join-Path $env:DESKWAY_PROFILE 'passwords.bin'))"
Set-Clipboard -Value "trong"
[System.Windows.Forms.SendKeys]::SendWait("^%+c"); Start-Sleep 1
"Chép Markdown: $(Get-Clipboard)"
[System.Windows.Forms.SendKeys]::SendWait("^t"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("http://127.0.0.1:8770/test-pages/pip.html{ENTER}"); Start-Sleep 5
# Chuột phải giữa trang, chọn Chụp màn hình trang.
Click ($r.L + 700) ($r.T + 500) $true; Start-Sleep 2
$shotItem = FindEl @("Chụp màn hình trang") 4
if ($shotItem) { PressEl $shotItem; Start-Sleep 3 } else { [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); "Không thấy mục Chụp màn hình trang" }
$dl = [Environment]::GetFolderPath("UserProfile") + "\Downloads"
"Ảnh chụp trong Tải xuống: $((Get-ChildItem $dl -Filter 'Ảnh chụp*' -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Name) $($_.Length) byte" }) -join ', ')"
# Rời tab đang phát video (sang tab đầu): video phải nổi lên.
[System.Windows.Forms.SendKeys]::SendWait("^1"); Start-Sleep 4
Shot "win-16-video-noi.jpg"
# Quay lại tab video (tab cuối), bấm liên kết mở tab mới, rồi Alt+← phải đóng tab đó.
[System.Windows.Forms.SendKeys]::SendWait("^9"); Start-Sleep 3
$lk = FindEl @("Mở tab mới từ liên kết") 4
if ($lk) { PressEl $lk } else { Click ($r.L + 620) ($r.T + 345) $false }
Start-Sleep 4
Shot "win-17a-tab-moi-tu-lien-ket.jpg"
[System.Windows.Forms.SendKeys]::SendWait("%{LEFT}"); Start-Sleep 2
Shot "win-17-lui-dong-tab.jpg"
"Nhật ký video nổi, Lùi: $((Select-String -Path (Join-Path $out "stderr.txt") -Pattern "deskway-pip|deskway-back|deskway-shot|deskway-loginsave" | ForEach-Object { $_.Line }) -join ' / ')"
# Không gian riêng tư và bảng lệnh.
[System.Windows.Forms.SendKeys]::SendWait("^+n"); Start-Sleep 3
Shot "win-18-rieng-tu.jpg"
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("chup"); Start-Sleep 2
Shot "win-19-bang-lenh.jpg"
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("%1"); Start-Sleep 1
# Chế độ đọc từ bảng lệnh (gõ không dấu).
[System.Windows.Forms.SendKeys]::SendWait("^t"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("http://127.0.0.1:8770/test-pages/article.html{ENTER}"); Start-Sleep 4
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("che do doc"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("{DOWN}{ENTER}"); Start-Sleep 2
Shot "win-20-che-do-doc.jpg"
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
# Máy tính trong thanh lệnh: Enter chép kết quả.
Set-Clipboard -Value "trong"
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("(2{+}3)*4"); Start-Sleep 1
Shot "win-21-may-tinh.jpg"
[System.Windows.Forms.SendKeys]::SendWait("{ENTER}"); Start-Sleep 1
"Máy tính chép: $(Get-Clipboard)"
# Trang đăng ký: Deskway gợi ý mật khẩu mạnh, bấm Dùng rồi Đăng ký là tự lưu.
[System.Windows.Forms.SendKeys]::SendWait("^t"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("http://127.0.0.1:8770/login-site/signup.html{ENTER}"); Start-Sleep 6
Shot "win-22-goi-y-mat-khau.jpg"
$use = FindEl @("Dùng") 5
if ($use) { PressEl $use; Start-Sleep 2; "Bấm Dùng mật khẩu mạnh: xong" } else { "Không thấy nút Dùng mật khẩu mạnh" }
$vaultBefore = (Get-Item (Join-Path $env:DESKWAY_PROFILE 'passwords.bin') -ErrorAction SilentlyContinue).LastWriteTime
# Bấm vào trang, Tab tới ô tên, Enter để gửi biểu mẫu đăng ký.
Click ($r.L + 700) ($r.T + 500) $false; Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("{TAB}"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("{ENTER}"); Start-Sleep 3
Shot "win-23-da-luu-mat-khau-manh.jpg"
$vaultAfter = (Get-Item (Join-Path $env:DESKWAY_PROFILE 'passwords.bin') -ErrorAction SilentlyContinue).LastWriteTime
"Kho mật khẩu ghi lại sau đăng ký: $($vaultAfter -gt $vaultBefore)"
"Nhật ký mật khẩu mạnh: $((Select-String -Path (Join-Path $out "stderr.txt") -Pattern "deskway-newpw" | ForEach-Object { $_.Line }) -join ' / ')"
# Chia màn hình như Zen: lưới 4 ô, chồng theo hàng, rồi thôi chia.
[System.Windows.Forms.SendKeys]::SendWait("^%g"); Start-Sleep 4
Shot "win-24-chia-luoi.jpg"
"Nhật ký lưới: $((Select-String -Path (Join-Path $out "stderr.txt") -Pattern "deskway-grid" | ForEach-Object { $_.Line }) -join ' / ')"
[System.Windows.Forms.SendKeys]::SendWait("^%h"); Start-Sleep 3
Shot "win-25-chia-hang.jpg"
[System.Windows.Forms.SendKeys]::SendWait("^%u"); Start-Sleep 2
# Ghim tab đang xem ở mọi không gian (bảng lệnh), sang không gian 2 vẫn thấy ô đó.
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("ghim tab o moi"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("{DOWN}{ENTER}"); Start-Sleep 2
[System.Windows.Forms.SendKeys]::SendWait("%2"); Start-Sleep 3
Shot "win-26-ghim-moi-khong-gian.jpg"
# Tìm nhanh bằng @: gõ @y thì hiện YouTube trong gợi ý.
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("@y"); Start-Sleep 1
Shot "win-27-tim-nhanh-a-cong.jpg"
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
# Thanh bên sang phải rồi về trái (bảng lệnh).
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("thanh ben ben phai"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("{DOWN}{ENTER}"); Start-Sleep 3
Shot "win-28-thanh-ben-phai.jpg"
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("thanh ben ben phai"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("{DOWN}{ENTER}"); Start-Sleep 3
Shot "win-29-thanh-ben-trai.jpg"
# Tách tab đang xem ra cửa sổ riêng, rồi đóng cửa sổ đó (Alt+F4): tab phải về lại cửa sổ chính.
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("tach cua so"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("{DOWN}{ENTER}"); Start-Sleep 4
Shot "win-30-cua-so-rieng.jpg"
$pc = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ProcessIdProperty), $p.Id
$wins = [System.Windows.Automation.AutomationElement]::RootElement.FindAll([System.Windows.Automation.TreeScope]::Children, $pc)
$other = $wins | Where-Object { $_.Current.NativeWindowHandle -ne [int64]$h -and $_.Current.Name -like "*Deskway" } | Select-Object -First 1
"Tên các cửa sổ: $(($wins | ForEach-Object { $_.Current.Name }) -join ' | ')"
"Số cửa sổ của Deskway: $($wins.Count)"
if ($other) {
  "Đóng cửa sổ: $($other.Current.Name)"
  try { $other.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).Close() }
  catch { [W]::SetForegroundWindow([IntPtr]$other.Current.NativeWindowHandle) | Out-Null; Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("%{F4}") }
  Start-Sleep 3
} else { "Không thấy cửa sổ riêng" }
Shot "win-31-ve-cua-so-chinh.jpg"
"Deskway còn chạy sau khi đóng cửa sổ riêng: $(-not $p.HasExited)"
"Nhật ký cửa sổ riêng: $((Select-String -Path (Join-Path $out "stderr.txt") -Pattern "deskway-detach" | ForEach-Object { $_.Line }) -join ' / ')"
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 1
# Thanh bên chỉ còn biểu tượng, rồi về đầy đủ.
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("thanh ben bieu tuong"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("{DOWN}{ENTER}"); Start-Sleep 3
Click ($r.L + 700) ($r.T + 400) $false; Start-Sleep 2
Shot "win-32-chi-bieu-tuong.jpg"
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("thanh ben bieu tuong"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("{DOWN}{ENTER}"); Start-Sleep 3
# Boost: mở bảng chỉnh cho trang đang xem (trang bài viết thử).
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("http://127.0.0.1:8770/test-pages/article.html{ENTER}"); Start-Sleep 4
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("boost trang"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("{DOWN}{ENTER}"); Start-Sleep 2
Shot "win-33-boost.jpg"
Click ($r.L + 46) ($r.T + 440) $false; Start-Sleep 1
# Khoá không gian bằng Windows Hello: máy thử không có Hello thì phải báo rõ.
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("khoa khong gian windows hello"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("{DOWN}{ENTER}"); Start-Sleep 3
Shot "win-37-khoa-hello.jpg"
# Thư mục sống: tạo từ nguồn tin RSS thử.
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("thu muc song rss"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("{DOWN}{ENTER}"); Start-Sleep 2
[System.Windows.Forms.SendKeys]::SendWait("^a"); Start-Sleep 0.3
[System.Windows.Forms.SendKeys]::SendWait("http://127.0.0.1:8770/test-pages/feed.xml{ENTER}"); Start-Sleep 5
Shot "win-35-thu-muc-song.jpg"
"Nhật ký thư mục sống: $((Select-String -Path (Join-Path $out "stderr.txt") -Pattern "deskway-feed" | ForEach-Object { $_.Line }) -join ' / ')"
# Xem trước tab ghim: mở ô ghim đầu tiên, sang tab khác, rồi rê chuột lên ô ghim.
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 1
[W]::GetWindowRect($h, [ref]$r) | Out-Null
Click ($r.L + 36) ($r.T + 115) $false; Start-Sleep 5
[System.Windows.Forms.SendKeys]::SendWait("^{TAB}"); Start-Sleep 2
[W]::SetCursorPos(($r.L + 30), ($r.T + 210)) | Out-Null; Start-Sleep 0.5
[W]::SetCursorPos(($r.L + 36), ($r.T + 115)) | Out-Null; Start-Sleep 2
Shot "win-38-xem-truoc-ghim.jpg"
"Nhật ký xem trước ghim: $((Select-String -Path (Join-Path $out "stderr.txt") -Pattern "deskway-thumb" | ForEach-Object { $_.Line }) -join ' / ')"
[W]::SetCursorPos(($r.L + 700), ($r.T + 400)) | Out-Null; Start-Sleep 1
# Kéo cửa sổ từ dải hở phía trên trang: bấm đúp ở đó thì phóng to / thu lại.
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 1
[W]::GetWindowRect($h, [ref]$r) | Out-Null
$z0 = [W]::IsZoomed($h)
$ty = [Math]::Max($r.T, 0) + 3
Click ([Math]::Max($r.L, 0) + 600) $ty $false; Start-Sleep -Milliseconds 80; Click ([Math]::Max($r.L, 0) + 600) $ty $false; Start-Sleep 2
"Bấm đúp dải trên trang: phóng to trước $z0, sau $([W]::IsZoomed($h))"
if ([W]::IsZoomed($h) -ne $z0) { [W]::ShowWindow($h, $(if ($z0) { 3 } else { 9 })) | Out-Null; Start-Sleep 1 }
[W]::GetWindowRect($h, [ref]$r) | Out-Null
# Cửa sổ nhỏ cho liên kết từ ứng dụng khác (Little Zen): bật, mở Deskway lần nữa với một địa chỉ.
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("cua so nho little"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("{DOWN}{ENTER}"); Start-Sleep 2
Start-Process -FilePath $exe -ArgumentList "http://127.0.0.1:8770/test-pages/pip.html"; Start-Sleep 5
$wins = [System.Windows.Automation.AutomationElement]::RootElement.FindAll([System.Windows.Automation.TreeScope]::Children, $pc)
"Cửa sổ sau khi mở liên kết từ ngoài: $(($wins | ForEach-Object { $_.Current.Name }) -join ' | ')"
Shot "win-34-cua-so-nho.jpg"
$small = $wins | Where-Object { $_.Current.NativeWindowHandle -ne [int64]$h -and $_.Current.Name -like "*Deskway" } | Select-Object -First 1
if ($small) { try { $small.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).Close() } catch { "Không đóng được cửa sổ nhỏ" }; Start-Sleep 3 }
"Nhật ký cửa sổ nhỏ: $((Select-String -Path (Join-Path $out "stderr.txt") -Pattern "deskway-detach" | ForEach-Object { $_.Line }) -join ' / ')"
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("cua so nho little"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("{DOWN}{ENTER}"); Start-Sleep 2
# Kiểm tra tự động các tính năng chưa thử (file lệnh của chế độ chạy thử).
. (Join-Path $PSScriptRoot "win-checks.ps1")
# Chia sẻ trang bằng bảng Chia sẻ của Windows.
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("http://127.0.0.1:8770/test-pages/article.html{ENTER}"); Start-Sleep 3
[System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("chia se trang"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("{DOWN}{ENTER}"); Start-Sleep 4
Shot "win-36-chia-se.jpg"
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 1
Stop-Process -Id $web.Id -Force -ErrorAction SilentlyContinue

"--- Nhật ký Deskway (cuối)"; Get-Content (Join-Path $out "stderr.txt") -Tail 25 | Where-Object { $_ -notmatch "WARNING" }
"--- deskway.log (cuối)"; Get-Content (Join-Path $env:DESKWAY_PROFILE "deskway.log") -Tail 30 -ErrorAction SilentlyContinue | Where-Object { $_ -notmatch "account_consistency|discovery_network|sqlite_persistent|StackChildLayer" }
"--- Lỗi ứng dụng trong Event Log"; Get-WinEvent -FilterHashtable @{ LogName = "Application"; Id = 1000, 1001, 1026 } -MaxEvents 4 -ErrorAction SilentlyContinue | ForEach-Object { ($_.Message -split "`n" | Select-Object -First 6) -join " | " }
# Mở trang cửa hàng từ thanh lệnh (trước đây làm Deskway sập trên Windows).
[W]::SetForegroundWindow($h) | Out-Null
[System.Windows.Forms.SendKeys]::SendWait("^t"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("https://chromewebstore.google.com/detail/eimadpbcbfnmbkopoojfekhnkhdbieeh{ENTER}"); Start-Sleep 10
Shot "win-10-cua-hang-tu-thanh-lenh.jpg"
if ($p.HasExited) {
  "Deskway thoát khi mở cửa hàng, mã $($p.ExitCode)"
  Show-DwCrash "cửa hàng"
  Get-Content (Join-Path $out "stderr.txt") -Tail 15 | Where-Object { $_ -notmatch "WARNING" }
  Get-WinEvent -FilterHashtable @{ LogName = "Application"; Id = 1000, 1001 } -MaxEvents 3 -ErrorAction SilentlyContinue | ForEach-Object { ($_.Message -split "`n" | Select-Object -First 8) -join " | " }
}
"Nhật ký đổi độ rộng: $((Select-String -Path (Join-Path $out "stderr.txt") -Pattern "deskway-resize" | Select-Object -Last 6 | ForEach-Object { $_.Line }) -join ', ')"
$set = Join-Path $env:DESKWAY_PROFILE "settings.json"
Stop-Process -Id $p.Id -ErrorAction SilentlyContinue; Start-Sleep 3
Get-Process deskway -ErrorAction SilentlyContinue | Stop-Process -Force
if (Test-Path $set) { "Độ rộng thanh bên đã lưu: $((Get-Content $set | ConvertFrom-Json).sidebar_width)" }
$sess = Join-Path $env:DESKWAY_PROFILE "session.json"
if (Test-Path $sess) { "Tiêu đề các tab: $(((Get-Content $sess -Raw | ConvertFrom-Json).tabs.PSObject.Properties.Value | ForEach-Object { $_.title }) -join ' | ')" }
if (Test-Path $sess) { "Dấu trang đã lưu: $(((Get-Content $sess -Raw | ConvertFrom-Json).bookmarks | ForEach-Object { $_.url }) -join ', ')" }


# Ảnh giới thiệu (để so với Zen): giao diện sáng, 5 trang thật, đảo tab và chia đôi màn hình do tự kiểm tra tạo.
$show = Join-Path $env:RUNNER_TEMP "wui-show"; New-Item -ItemType Directory -Force $show | Out-Null
'{"theme":"light"}' | Out-File -Encoding ascii (Join-Path $show "settings.json")
$env:DESKWAY_PROFILE = $show; $env:DESKWAY_SELFTEST_WAIT = "25"; $env:DESKWAY_SELFTEST_NOEXIT = "1"
$env:DESKWAY_SELFTEST_URLS = "https://vnexpress.net/ https://github.com/ https://www.youtube.com/ https://vi.wikipedia.org/wiki/Vi%E1%BB%87t_Nam https://dantri.com.vn/"
Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue
$p = Start-Process -PassThru -FilePath $exe
Start-Sleep 22
"Tiến trình ảnh giới thiệu: $($p.Id) đã thoát: $($p.HasExited) mã $($p.ExitCode)"
Shot "show-1-binh-thuong.jpg"
Start-Sleep 20
[W]::SetForegroundWindow($p.MainWindowHandle) | Out-Null; [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 2
Shot "show-2-dao-tab-chia-doi.jpg"
# Tự kiểm tra mở Cửa hàng Chrome bằng cửa sổ kiểu Chrome khoảng 55 giây sau khi mở (và thoát sau 12 giây nữa,
# nên tắt chế độ tự thoát bằng cách đọc nhanh).
Start-Sleep 14
Shot "show-3-cua-so-chrome.jpg"
# Cài thử tiện ích từ cửa hàng (trang uBlock Origin Lite tự kiểm tra vừa mở) bằng UI Automation.
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
function FindButton($names, $secs) {
  $root = [System.Windows.Automation.AutomationElement]::RootElement
  for ($i = 0; $i -lt $secs; $i++) {
    foreach ($n in $names) {
      $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $n
      $e = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $c)
      if ($e) { return $e }
    }
    Start-Sleep 1
  }
  return $null
}
function Press($e) {
  try { $e.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke() }
  catch { $b = $e.Current.BoundingRectangle; Click ([int]($b.X + $b.Width / 2)) ([int]($b.Y + $b.Height / 2)) $false }
}
$no = FindButton @("Không dùng Chrome", "No thanks") 5
if ($no) { Press $no; Start-Sleep 1 }
$add = FindButton @("Thêm vào Chrome", "Add to Chrome") 20
if ($add) {
  "Tìm thấy nút: $($add.Current.Name), bật: $($add.Current.IsEnabled)"
  Press $add; Start-Sleep 4
  Shot "show-4-hoi-cai.jpg"
  $ok = FindButton @("Thêm tiện ích", "Add extension") 15
  if ($ok) { "Tìm thấy nút: $($ok.Current.Name)"; Press $ok; Start-Sleep 10 } else { "Không thấy hộp hỏi cài tiện ích" }
  Shot "show-5-da-cai.jpg"
} else { "Không thấy nút Thêm vào Chrome" }
"Tiện ích từ cửa hàng đã cài: $(Test-Path (Join-Path $show 'User Data\Default\Extensions\ddkjiahejlhfcafbddmgiahcphecmpfh'))"
# Như người dùng thật (không nạp tiện ích bằng dòng lệnh): mở cửa hàng từ thanh lệnh của cửa sổ Deskway.
[W]::SetForegroundWindow($p.MainWindowHandle) | Out-Null; Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("^t"); Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("https://chromewebstore.google.com/detail/ddkjiahejlhfcafbddmgiahcphecmpfh{ENTER}"); Start-Sleep 10
Shot "show-6-cua-hang-tu-thanh-lenh.jpg"
if ($p.HasExited) {
  "Deskway (không nạp tiện ích dòng lệnh) thoát khi mở cửa hàng từ thanh lệnh, mã $($p.ExitCode)"
  Show-DwCrash "cửa hàng 2"
  Get-WinEvent -FilterHashtable @{ LogName = "Application"; Id = 1000 } -MaxEvents 1 -ErrorAction SilentlyContinue | ForEach-Object { ($_.Message -split "`n" | Select-Object -First 9) -join " | " }
} else { "Mở cửa hàng từ thanh lệnh: Deskway vẫn chạy" }
Stop-Process -Id $p.Id -ErrorAction SilentlyContinue; Start-Sleep 2
Get-Process deskway -ErrorAction SilentlyContinue | Stop-Process -Force
# Thanh tiện ích: đọc trạng thái thật Chromium ghi cho tiện ích vừa cài (Chromium tự ghim), rồi bản sao hồ sơ
# đánh dấu tắt và ghim để chắc thanh chỉ hiện tiện ích đang bật và được ghim.
$defp = Join-Path $show "User Data\Default"
$ub = "ddkjiahejlhfcafbddmgiahcphecmpfh"
if (Test-Path (Join-Path $defp "Extensions\$ub")) {
  $o1 = Join-Path $env:RUNNER_TEMP "ext-list-1.json"
  Start-Process -Wait -NoNewWindow -FilePath $exe -ArgumentList @("--ext-list", "`"$defp`"", "`"$o1`"")
  "EXT-THẬT (vừa cài): $(Get-Content $o1 -Raw -ErrorAction SilentlyContinue)"
  foreach ($f in "Secure Preferences", "Preferences") {
    $j = Get-Content (Join-Path $defp $f) -Raw -ErrorAction SilentlyContinue | ConvertFrom-Json -ErrorAction SilentlyContinue
    $e = $j.extensions.settings.$ub
    if ($e) { "EXT-PREFS $f : state=$($e.state) disable_reasons=$($e.disable_reasons | ConvertTo-Json -Compress) location=$($e.location)" }
    if ($j.extensions.pinned_extensions) { "EXT-PREFS $f : pinned=$($j.extensions.pinned_extensions -join ',')" }
  }
  $cp = Join-Path $env:RUNNER_TEMP "ext-copy"
  foreach ($case in "tat", "bat-khong-ghim", "bat-ghim") {
    python (Join-Path $PSScriptRoot "ext-state-copy.py") $defp $cp $ub $case | Out-Null
    $o2 = Join-Path $env:RUNNER_TEMP "ext-list-2.json"; Remove-Item $o2 -ErrorAction SilentlyContinue
    Start-Process -Wait -NoNewWindow -FilePath $exe -ArgumentList @("--ext-list", "`"$cp`"", "`"$o2`"")
    $l = Get-Content $o2 -Raw -ErrorAction SilentlyContinue | ConvertFrom-Json
    "EXT-BẢN-SAO $case : bật=$($l[0].enabled) ghim=$($l[0].pinned) -> hiện trên thanh: $($l[0].enabled -and $l[0].pinned)"
  }
}
"--- deskway.log ảnh giới thiệu"; Get-Content (Join-Path $show "deskway.log") -Tail 20 -ErrorAction SilentlyContinue | Where-Object { $_ -notmatch "account_consistency|discovery_network|sqlite_persistent|StackChildLayer" }
# Phép thử có kết quả mong đợi trong win-checks.ps1: SAI nào cũng làm bài hỏng (trước đây chỉ in ra).
if ($script:sai -gt 0) { Write-Host "::error::Giao diện trên Windows: $($script:sai) phép thử SAI (xem các dòng KIỂM-SAI)"; exit 1 }
