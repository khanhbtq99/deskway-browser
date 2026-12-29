# Dò lỗi cuộn bằng bàn di chuột (chỉ để xem): liệt kê cửa sổ con của Deskway sau mỗi lần đổi tab.
# Cuộn bằng bàn di chuột chính xác đi qua cửa sổ con của trang (Chrome_RenderWidgetHostHWND):
# Windows gửi cử chỉ cho cửa sổ nằm dưới con trỏ, nên cửa sổ đó phải hiện, đúng chỗ, đúng cỡ của trang đang xem.
param([string]$Dir = "dist/Deskway")
$ErrorActionPreference = "Continue"
Add-Type @"
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class H {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr p, EnumProc f, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetParent(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(POINT p);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  public struct RECT { public int L, T, R, B; }
  public struct POINT { public int X, Y; }
  public static List<IntPtr> Kids(IntPtr p) { var l = new List<IntPtr>(); EnumChildWindows(p, (h, x) => { l.Add(h); return true; }, IntPtr.Zero); return l; }
  public static string Cls(IntPtr h) { var s = new StringBuilder(256); GetClassName(h, s, 256); return s.ToString(); }
}
"@
[H]::SetProcessDPIAware() | Out-Null
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$out = Join-Path $env:RUNNER_TEMP "hwnd"; New-Item -ItemType Directory -Force $out | Out-Null
Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "hwnd-profile"
$env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_WAIT = "2000"
$env:DESKWAY_SELFTEST_URLS = "https://vi.wikipedia.org/wiki/Vi%E1%BB%87t_Nam https://github.com/ https://dantri.com.vn/"
$p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr.txt")
function Cmd($line) { Add-Content -Path (Join-Path $out "cmds.jsonl") -Value $line -Encoding utf8; Start-Sleep -Milliseconds 300 }
function Probe {
  $f = Join-Path $out "state.json"; Remove-Item $f -ErrorAction SilentlyContinue; Cmd "probe"
  for ($i = 0; $i -lt 40 -and -not (Test-Path $f); $i++) { Start-Sleep -Milliseconds 100 }
  Start-Sleep -Milliseconds 100; Get-Content $f -Raw -Encoding utf8 -ErrorAction SilentlyContinue | ConvertFrom-Json
}
function Tabs($st) { $a = @(); foreach ($it in $st.space.items) { if ($it.kind -eq "tab") { $a += $it.tab } else { $a += $it.tabs } }; $a }
function Dump($label) {
  $p.Refresh(); $top = $p.MainWindowHandle
  $st = Probe; $av = $st.active_view
  $r = New-Object H+RECT; [H]::GetWindowRect($top, [ref]$r) | Out-Null
  Write-Host "CỬA-SỔ $label | cửa sổ chính $($r.L),$($r.T),$($r.R),$($r.B) | trang đang xem (màn hình) $($av -join ',') | tab $($st.active)"
  foreach ($k in [H]::Kids($top)) {
    $c = [H]::Cls($k); $kr = New-Object H+RECT; [H]::GetWindowRect($k, [ref]$kr) | Out-Null
    Write-Host ("  con {0} {1} hiện={2} {3},{4},{5},{6} ({7}x{8})" -f $k, $c, [H]::IsWindowVisible($k), $kr.L, $kr.T, $kr.R, $kr.B, ($kr.R - $kr.L), ($kr.B - $kr.T))
  }
  if ($av) {
    $pt = New-Object H+POINT; $pt.X = [int]($av[0] + $av[2] / 2); $pt.Y = [int]($av[1] + $av[3] / 2)
    $w = [H]::WindowFromPoint($pt)
    Write-Host "  cửa sổ dưới tâm trang ($($pt.X),$($pt.Y)): $w $([H]::Cls($w))"
  }
}
Start-Sleep 25
$p.Refresh(); [H]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
$tabs = @(Tabs (Probe) | Where-Object { $_.url -like "http*" } | ForEach-Object { $_.id })
Dump "lúc đầu"
foreach ($t in $tabs) { Cmd ('{"cmd":"activate","tab":' + $t + '}'); Start-Sleep 3; Dump "mở tab $t" }
Cmd ('{"cmd":"activate","tab":' + $tabs[0] + '}'); Start-Sleep 1
Cmd ('{"cmd":"sleep","tab":' + $tabs[1] + '}'); Start-Sleep 2
Cmd ('{"cmd":"activate","tab":' + $tabs[1] + '}'); Start-Sleep 5; Dump "tab ngủ vừa dậy $($tabs[1])"
Cmd ('{"cmd":"split","tab":' + $tabs[2] + '}'); Start-Sleep 3; Dump "chia đôi"
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force
exit 0
