# Săn lỗi tắt ngang: mở Deskway tải 5 trang lớn nhiều lần (chỉ ở nhánh thử, không chạy khi phát hành).
param([string]$Dir, [int]$Times = 10)
$ErrorActionPreference = "Continue"
. (Join-Path $PSScriptRoot "win-dumps.ps1")
Enable-DwDumps
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$urls = "https://vnexpress.net/ https://dantri.com.vn/ https://www.youtube.com/ https://vi.wikipedia.org/wiki/Vi%E1%BB%87t_Nam https://github.com/"
$crashes = 0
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
