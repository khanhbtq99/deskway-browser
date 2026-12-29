# Một cú bấm chuột thật vào tab đang ngủ phải mở luôn tab đó (0.2.163 trở về trước: rê chuột làm tab dậy sẵn,
# thanh bên vẽ lại đúng lúc nhấn chuột, cú bấm rơi mất nên phải bấm lần hai). Mỗi dòng "BẤM-TAB ... đạt/SAI" là một lần thử.
param([string]$Dir = "dist/Deskway")
. (Join-Path $PSScriptRoot "win-dumps.ps1"); Enable-DwDumps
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
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  public struct RECT { public int L, T, R, B; }
}
"@
[W]::SetProcessDPIAware() | Out-Null
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$out = Join-Path $env:RUNNER_TEMP "tabclick"; New-Item -ItemType Directory -Force $out | Out-Null
Remove-Item Env:DESKWAY_CHROMIUM_FLAGS, Env:DESKWAY_SELFTEST_QUICK, Env:DESKWAY_SELFTEST_MODE -ErrorAction SilentlyContinue
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "tabclick-profile"
$env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_WAIT = "2000"
$env:DESKWAY_SELFTEST_URLS = "https://vnexpress.net/ https://dantri.com.vn/ https://vi.wikipedia.org/wiki/Vi%E1%BB%87t_Nam https://github.com/"
$p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr.txt")
function Cmd($line) { Add-Content -Path (Join-Path $out "cmds.jsonl") -Value $line -Encoding utf8; Start-Sleep -Milliseconds 300 }
function Probe {
  $f = Join-Path $out "state.json"; Remove-Item $f -ErrorAction SilentlyContinue; Cmd "probe"
  for ($i = 0; $i -lt 40 -and -not (Test-Path $f); $i++) { Start-Sleep -Milliseconds 100 }
  Start-Sleep -Milliseconds 100; Get-Content $f -Raw -Encoding utf8 -ErrorAction SilentlyContinue | ConvertFrom-Json
}
function Front {
  $dlg = [W]::FindWindow($null, "System Properties"); if ($dlg -ne [IntPtr]::Zero) { [W]::PostMessage($dlg, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 0.5 }
  $p.Refresh(); $script:h = $p.MainWindowHandle; [W]::ShowWindow($script:h, 3) | Out-Null; [W]::SetForegroundWindow($script:h) | Out-Null; Start-Sleep -Milliseconds 300
}
function Tabs($st) { $a = @(); foreach ($it in $st.space.items) { if ($it.kind -eq "tab") { $a += $it.tab } else { $a += $it.tabs } }; $a }
function SelRect($sel) {
  Cmd 'ui:send({cmd:"test_note",key:"rect",value:""})'
  Cmd ('ui:(()=>{const e=document.querySelector(' + (ConvertTo-Json $sel -Compress) + ');if(e)e.scrollIntoView({block:"nearest"});const r=e&&e.getClientRects().length?e.getBoundingClientRect():null;send({cmd:"test_note",key:"rect",value:r?JSON.stringify([r.x,r.y,r.width,r.height]):"none"})})()'); Start-Sleep 0.4
  $v = (Probe).test_notes.rect; if (-not $v -or $v -eq "none") { return $null }; return ($v | ConvertFrom-Json)
}
$sai = 0; $dat = 0
Start-Sleep 25; Front
$tabs = @(Tabs (Probe) | Where-Object { $_.url -like "http*" } | ForEach-Object { $_.id })
"BẤM-TAB tab trang thật: $($tabs -join ',')"
$r = New-Object W+RECT
$n = 0
foreach ($wait in 260, 300, 340, 400, 500, 700) {
  foreach ($hold in 100, 200, 300) {
    $n++
    $t = $tabs[$n % $tabs.Count]; $other = $tabs[($n + 1) % $tabs.Count]
    Cmd ('{"cmd":"activate","tab":' + $other + '}'); Start-Sleep 1
    Cmd ('{"cmd":"sleep","tab":' + $t + '}'); Start-Sleep 1.5
    $st = Probe; $row = Tabs $st | Where-Object { $_.id -eq $t }
    if (-not $row.sleeping) { "BẤM-TAB lần $n : tab $t chưa ngủ, bỏ qua"; continue }
    $a = SelRect ('.tab[data-tab="' + $t + '"]')
    if (-not $a) { "BẤM-TAB lần $n : không thấy tab $t"; $sai++; continue }
    Front; [W]::GetWindowRect($h, [ref]$r) | Out-Null
    # Đưa chuột ra giữa trang trước, rồi rê lên tab ngủ, đợi, nhấn, giữ, nhả.
    [W]::SetCursorPos([int](($r.L + $r.R) / 2) + 150, [int](($r.T + $r.B) / 2)) | Out-Null; Start-Sleep -Milliseconds 400
    [W]::SetCursorPos([int]($r.L + $a[0] + $a[2] / 2), [int]($r.T + $a[1] + $a[3] / 2)) | Out-Null
    Start-Sleep -Milliseconds $wait
    [W]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds $hold
    [W]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 1.2
    $act = (Probe).active
    $good = $act -eq $t
    if ($good) { $dat++ } else { $sai++ }
    "BẤM-TAB lần $n (đợi $wait ms, giữ $hold ms) tab $t : $(if ($good) { 'đạt' } else { "SAI (tab đang mở: $act)" })"
  }
}
$p.Refresh()
if ($p.HasExited) { "BẤM-TAB Deskway đã tắt ngang"; Show-DwCrash "bấm tab ngủ" | Out-Host; $sai++ }
"BẤM-TAB tổng: $dat đạt, $sai SAI"
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force
if ($sai) { Write-Host "::error::Bấm một lần vào tab đang ngủ: $sai lần không mở được tab"; exit 1 }
exit 0
