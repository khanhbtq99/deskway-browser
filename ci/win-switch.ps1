# Công tắc trong trang Cài đặt bấm bằng chuột thật nhiều lần, trong lúc một trang khác liên tục bị chặn quảng cáo
# (số "đã chặn" trong Cài đặt đổi liên tục). Đếm số lần bấm không ăn.
param([string]$Dir = "dist/Deskway", [int]$Rounds = 12)
$ErrorActionPreference = "Continue"
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class S {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, int d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
"@
[S]::SetProcessDPIAware() | Out-Null
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$www = (Resolve-Path ci/test-pages).Path
$server = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList @("-m", "http.server", "8793", "--bind", "127.0.0.1", "--directory", $www)
$out = Join-Path $env:RUNNER_TEMP "switch"; New-Item -ItemType Directory -Force $out | Out-Null
Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "switch-profile"
$env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_WAIT = "1500"; $env:DESKWAY_SELFTEST_URLS = "http://127.0.0.1:8793/quang-cao.html"
function Cmd($line) { Add-Content -Path (Join-Path $out "cmds.jsonl") -Value $line -Encoding utf8; Start-Sleep -Milliseconds 300 }
function Probe {
  $f = Join-Path $out "state.json"; Remove-Item $f -ErrorAction SilentlyContinue; Cmd "probe"
  for ($i = 0; $i -lt 40 -and -not (Test-Path $f); $i++) { Start-Sleep -Milliseconds 100 }
  Start-Sleep -Milliseconds 100; Get-Content $f -Raw -Encoding utf8 -ErrorAction SilentlyContinue | ConvertFrom-Json
}
# Để đọc được ngăn xếp nếu có lỗi lúc thoát: bật in ngăn xếp và đặt tệp pdb (chỉ có ở máy thử) cạnh Deskway.
$env:RUST_BACKTRACE = "1"
if (Test-Path "dist/pdb") { Copy-Item "dist/pdb/*.pdb" (Split-Path $exe) -Force -ErrorAction SilentlyContinue }
$p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr.txt"); Start-Sleep 20
$p.Refresh(); [S]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
$miss = @{}; $tries = @{}
foreach ($look in "frost", "calm") {
  Cmd ('{"cmd":"settings","patch":{"look":"' + $look + '"}}'); Start-Sleep 1
  Cmd '{"cmd":"go","text":"deskway://settings"}'; Start-Sleep 3
  $b0 = (Probe).adblock.total
  foreach ($r in 1..$Rounds) {
    foreach ($k in "adblock", "search_suggestions") {
      $key = "$look $k"; $tries[$key] = 1 + [int]$tries[$key]
      $v0 = (Probe).settings.$k
      # Đo lại tới 3 lần: đo trúng lúc mục đang dựng lại thì chỗ ra 0 (lỗi của bài đo, đếm riêng).
      $a = $null
      foreach ($m in 1..3) {
        Cmd 'ui:send({cmd:"test_note",key:"sw",value:""})'
        Cmd ('page:(()=>{const e=document.querySelector(''[data-sw="' + $k + '"]'');if(!e){send({cmd:"test_note",key:"sw",value:"none"});return}e.scrollIntoView({block:"center",behavior:"instant"});setTimeout(()=>{const r=e.getBoundingClientRect();send({cmd:"test_note",key:"sw",value:JSON.stringify([r.x,r.y,r.width,r.height])})},400)})()'); Start-Sleep 1
        $st = Probe; $a = $st.test_notes.sw | ConvertFrom-Json; $av = $st.active_view
        if ($a -and $a[2] -gt 0) { break }
        $remeasure = 1 + [int]$remeasure
      }
      if (-not $a -or $a[2] -eq 0) { $miss[$key] = 1 + [int]$miss[$key]; "SWITCH $key lượt ${r}: ba lần đo đều ra 0"; continue }
      [S]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
      [S]::SetCursorPos([int]($av[0] + $a[0] + $a[2] / 2), [int]($av[1] + $a[1] + $a[3] / 2)) | Out-Null; Start-Sleep -Milliseconds 150
      [S]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 120; [S]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 1
      $v1 = (Probe).settings.$k
      if ([bool]$v0 -eq [bool]$v1) { $miss[$key] = 1 + [int]$miss[$key]; "SWITCH $key lượt ${r}: bấm không ăn" }
      Cmd ('{"cmd":"settings","patch":{"' + $k + '":' + $(if ($v0) { "true" } else { "false" }) + '}}'); Start-Sleep 1.5
    }
  }
  "SWITCH ${look}: số đã chặn tăng từ $b0 lên $((Probe).adblock.total) trong lúc thử"
}
"SWITCH số lần phải đo lại (đo trúng lúc mục dựng lại): $([int]$remeasure)"
$bad = 0
foreach ($key in $tries.Keys | Sort-Object) { "SWITCH tổng $key`: sai $([int]$miss[$key]) / $($tries[$key])"; $bad += [int]$miss[$key] }
# Thoát như người dùng (Thoát Deskway), rồi xem có tiến trình nào tắt ngang không.
Cmd '{"cmd":"quit"}'
for ($i = 0; $i -lt 30 -and @(Get-Process Deskway -ErrorAction SilentlyContinue).Count -gt 0; $i++) { Start-Sleep 1 }
$err = Get-Content (Join-Path $out "stderr.txt") -ErrorAction SilentlyContinue
$at = @($err | Select-String "panicked" | ForEach-Object { $_.LineNumber })
"SWITCH lúc thoát: $($at.Count) lần tắt ngang"
foreach ($l in $at | Select-Object -First 2) { $err[($l - 2)..([math]::Min($err.Count - 1, $l + 45))] | ForEach-Object { "  | $_" } }
if ($at.Count -gt 0) { $bad++ }
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force
Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
if ($bad -gt 0) { exit 1 }
exit 0
