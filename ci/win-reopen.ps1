# Đóng rồi mở lại Deskway nhiều lần như người dùng: nút X, Alt+F4, mục Thoát Deskway; mở lại ngay và sau
# vài giây; có tab đang tải, cửa sổ thứ hai, cửa sổ bị ẩn. Lỗi cần bắt: còn tiến trình mà không lên cửa sổ.
param([string]$Dir, [int]$Rounds = 12)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class RW {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern int GetWindowTextLength(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, UIntPtr e);
  public struct RECT { public int L, T, R, B; }
}
"@
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "reopen-profile"
Remove-Item Env:DESKWAY_SELFTEST, Env:DESKWAY_SELFTEST_URLS, Env:DESKWAY_SELFTEST_WAIT, Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue
function DwPids { @(Get-Process -Name Deskway -ErrorAction SilentlyContinue | ForEach-Object Id) }
function MainWins {
  $ids = DwPids; $found = New-Object System.Collections.ArrayList
  [RW]::EnumWindows({ param($h, $l) $p = 0; [RW]::GetWindowThreadProcessId($h, [ref]$p) | Out-Null
    if ($ids -contains $p -and [RW]::IsWindowVisible($h)) { $r = New-Object RW+RECT; [RW]::GetWindowRect($h, [ref]$r) | Out-Null; if (($r.R - $r.L) -gt 400) { [void]$found.Add($h) } }; $true }, [IntPtr]::Zero) | Out-Null
  ,$found
}
function WaitWindow($sec) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt $sec) { $w = MainWins; if ($w.Count -gt 0) { return @($t.Elapsed.TotalSeconds, $w[0]) }; Start-Sleep -Milliseconds 300 }; return @(-1, [IntPtr]::Zero) }
function WaitGone($sec) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt $sec) { if ((DwPids).Count -eq 0) { return $t.Elapsed.TotalSeconds }; Start-Sleep -Milliseconds 300 }; return -1 }
function Keys($k) { [System.Windows.Forms.SendKeys]::SendWait($k) }

$fail = 0; $slowExit = 0; $times = @()
for ($i = 1; $i -le $Rounds; $i++) {
  if ((DwPids).Count -eq 0 -or (MainWins).Count -eq 0) { Start-Process -FilePath $exe | Out-Null }
  $w = WaitWindow 25
  if ($w[0] -lt 0) { $fail++; "REOPEN vòng $($i): KHÔNG LÊN CỬA SỔ, tiến trình: $((DwPids).Count)"; Get-Process -Name Deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2; continue }
  $h = $w[1]; $times += [math]::Round($w[0], 1)
  [RW]::SetForegroundWindow($h) | Out-Null; Start-Sleep 2
  # Làm vài việc trước khi đóng: mở tab, mở cửa sổ thứ hai, hoặc để trang đang tải.
  switch ($i % 4) {
    1 { Keys "^t"; Start-Sleep 0.8; Keys "https://vnexpress.net/{ENTER}"; Start-Sleep 1 }
    2 { Keys "^n"; Start-Sleep 3; [RW]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5 }
    3 { Keys "^t"; Start-Sleep 0.8; Keys "https://www.youtube.com/{ENTER}"; Start-Sleep 6 }
    0 { Start-Sleep 1 }
  }
  $how = switch ($i % 3) { 1 { "nút X (WM_CLOSE)" } 2 { "Alt+F4" } 0 { "Thoát Deskway" } }
  [RW]::SetForegroundWindow($h) | Out-Null; Start-Sleep 0.5
  if ($i % 3 -eq 1) { [RW]::PostMessage($h, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }
  elseif ($i % 3 -eq 2) { Keys "%{F4}" }
  else { Keys "^l"; Start-Sleep 1; Keys "thoat deskway"; Start-Sleep 1.2; Keys "{ENTER}" }
  # Mở lại ngay (vòng chẵn) hoặc đợi tắt hẳn rồi mở (vòng lẻ).
  if ($i % 2 -eq 0) {
    Start-Sleep 0.4
    Start-Process -FilePath $exe | Out-Null
    $w2 = WaitWindow 25
    if ($w2[0] -lt 0) { $fail++; "REOPEN vòng $i ($how, mở lại ngay): KHÔNG LÊN CỬA SỔ, tiến trình: $((DwPids).Count)" }
    else { "REOPEN vòng $i ($how, mở lại ngay): có cửa sổ sau $([math]::Round($w2[0],1)) s" }
    $hh = $w2[1]; if ($hh -ne [IntPtr]::Zero) { [RW]::PostMessage($hh, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }
    # Còn cửa sổ thứ hai: đóng nốt
    Start-Sleep 1; foreach ($x in (MainWins)) { [RW]::PostMessage($x, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }
  }
  $g = WaitGone 30
  if ($g -lt 0) {
    # Còn cửa sổ thứ hai sau khi đóng cửa sổ chính bằng Alt+F4: đóng nốt rồi đợi.
    foreach ($x in (MainWins)) { [RW]::PostMessage($x, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }
    $g = WaitGone 20
  }
  if ($g -lt 0) { $slowExit++; "REOPEN vòng $i ($how): sau 50 s vẫn còn $((DwPids).Count) tiến trình, cửa sổ hiện: $((MainWins).Count)" }
  else { "REOPEN vòng $i ($how): tắt hẳn sau $([math]::Round($g,1)) s" }
}
# Cửa sổ bị ẩn (như nằm ngoài màn hình): mở lại phải đưa nó lên.
Start-Process -FilePath $exe | Out-Null; $w = WaitWindow 25
if ($w[0] -ge 0) {
  [RW]::ShowWindow($w[1], 0) | Out-Null; Start-Sleep 1
  Start-Process -FilePath $exe | Out-Null; Start-Sleep 4
  "REOPEN cửa sổ bị ẩn rồi mở lại: hiện lại = $((MainWins).Count -gt 0)"
  if ((MainWins).Count -eq 0) { $fail++ }
  foreach ($x in (MainWins)) { [RW]::PostMessage($x, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }
  [void](WaitGone 30)
}
Get-Process -Name Deskway -ErrorAction SilentlyContinue | Stop-Process -Force
$log = Join-Path $env:DESKWAY_PROFILE "deskway-instance.log"
if (Test-Path $log) { "Nhật ký dọn tiến trình cũ:"; Get-Content $log | Select-Object -Last 10 }
"REOPEN tổng: $Rounds vòng, $fail lần không lên cửa sổ, $slowExit lần tắt không hẳn; thời gian lên cửa sổ: $($times -join ', ') s"
if ($fail -gt 0) { "::error::Deskway không lên cửa sổ khi mở lại ($fail lần)"; exit 1 }
