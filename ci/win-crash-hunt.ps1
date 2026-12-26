# Săn lỗi tắt ngang: mở Deskway tải 5 trang lớn nhiều lần (chỉ ở nhánh thử, không chạy khi phát hành).
param([string]$Dir, [int]$Times = 10)
$ErrorActionPreference = "Continue"
. (Join-Path $PSScriptRoot "win-dumps.ps1")
Enable-DwDumps
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$urls = "https://vnexpress.net/ https://dantri.com.vn/ https://www.youtube.com/ https://vi.wikipedia.org/wiki/Vi%E1%BB%87t_Nam https://github.com/"
$crashes = 0
# Ký hiệu libcef tải trước (lâu), để lúc lỗi in được tên hàm.
$t0 = Get-Date; $cs = @(Get-DwCefSymbols) | Select-Object -Last 1; "Ký hiệu libcef: $cs ($([int]((Get-Date) - $t0).TotalSeconds) giây)"

# Cửa sổ Cửa hàng Chrome để mở lâu (giống người dùng xem cửa hàng): trước đây chỉ mở 12 giây rồi thoát.
for ($n = 1; $n -le 3; $n++) {
  Get-Process deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
  $out = Join-Path $env:RUNNER_TEMP "store-$n"; New-Item -ItemType Directory -Force $out | Out-Null
  $env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "store-p$n"
  $env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_MODE = "sleep"; $env:DESKWAY_SELFTEST_NOEXIT = "1"; $env:DESKWAY_SELFTEST_LONG = "1"
  Remove-Item Env:DESKWAY_SELFTEST_QUICK -ErrorAction SilentlyContinue
  $env:DESKWAY_SELFTEST_URLS = if ($n -eq 1) { "https://example.com/" } else { $urls }; $env:DESKWAY_SELFTEST_WAIT = "15"
  $p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr.txt")
  $p | Wait-Process -Timeout 110 -ErrorAction SilentlyContinue
  if ($p.HasExited -and $p.ExitCode -ne 0) {
    $crashes++
    "Cửa hàng lần ${n}: Deskway thoát với mã $($p.ExitCode)"
    Get-Content (Join-Path $out "stderr.txt") -Tail 12 | ForEach-Object { "    $_" }
    Show-DwCrash "cửa hàng $n"
  } elseif ($p.HasExited) { "Cửa hàng lần ${n}: thoát bình thường (mã 0)" } else { "Cửa hàng lần ${n}: vẫn chạy sau 110 giây"; Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
  Select-String -Path (Join-Path $out "stderr.txt") -Pattern "deskway-win" | ForEach-Object { "    $($_.Line)" }
}
Remove-Item Env:DESKWAY_SELFTEST_NOEXIT, Env:DESKWAY_SELFTEST_LONG -ErrorAction SilentlyContinue

for ($n = 1; $n -le $Times; $n++) {
  Get-Process deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
  $mode = if ($n % 2) { "sleep" } else { "cold" }
  $out = Join-Path $env:RUNNER_TEMP "hunt-$n"; New-Item -ItemType Directory -Force $out | Out-Null
  $env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "hunt-p$n"
  $env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_QUICK = "1"; $env:DESKWAY_SELFTEST_MODE = $mode
  $env:DESKWAY_SELFTEST_URLS = $urls; $env:DESKWAY_SELFTEST_WAIT = "20"
  $p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr.txt")
  $p | Wait-Process -Timeout 120 -ErrorAction SilentlyContinue
  if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; "Lần $n ($mode): chạy quá giờ, đã dừng"; continue }
  $code = $p.ExitCode
  if ($code -ne 0) {
    $crashes++
    "Lần $n ($mode): Deskway thoát với mã $code"
    Get-Content (Join-Path $out "stderr.txt") -Tail 15 | ForEach-Object { "    $_" }
    Get-Content (Join-Path $env:DESKWAY_PROFILE "deskway.log") -Tail 15 -ErrorAction SilentlyContinue | ForEach-Object { "    log: $_" }
    Show-DwCrash "lần $n"
  } else { "Lần $n ($mode): ổn" }
}
"SĂN LỖI: $crashes lần lỗi trên $Times lần mở"
