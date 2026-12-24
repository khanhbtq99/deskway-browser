# Đo RAM thật trên máy Windows của GitHub Actions, như ci/ram-matrix.sh trên Linux.
# RAM = tổng "Working Set - Private" của các tiến trình Deskway, cộng phần tiến trình
# Memory Compression của Windows tăng thêm (trang bị đẩy ra vẫn nằm trong RAM ở dạng nén).
param([string]$Dir)
$ErrorActionPreference = "Continue"
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$urls = "https://vnexpress.net/ https://dantri.com.vn/ https://www.youtube.com/ https://vi.wikipedia.org/wiki/Vi%E1%BB%87t_Nam https://github.com/"
# Đã đo các bộ cờ Chromium học từ Ardia (bỏ dịch vụ nền, PartitionAlloc giữ ít bộ nhớ trống,
# bỏ tiến trình render dự phòng) ở 0.1.27–0.1.30: không giảm RAM ngoài sai số, nên không bật.

function PrivMB {
  $s = (Get-Counter '\Process(deskway*)\Working Set - Private' -ErrorAction SilentlyContinue).CounterSamples
  [pscustomobject]@{ mb = [math]::Round((($s | Measure-Object CookedValue -Sum).Sum) / 1MB); n = @($s).Count }
}
function CompMB {
  $p = Get-Process -Name "Memory Compression" -ErrorAction SilentlyContinue
  if ($p) { [math]::Round($p.WorkingSet64 / 1MB) } else { 0 }
}

function Run($name, $mode, $flags, $extra) {
  # Một Deskway còn sót từ bước trước sẽ giữ khoá một phiên và làm lần đo này hỏng.
  Get-Process deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
  $out = Join-Path $env:RUNNER_TEMP "wm-$name"; Remove-Item -Recurse -Force $out -ErrorAction SilentlyContinue; New-Item -ItemType Directory $out | Out-Null
  $env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "wp-$name"
  $env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_QUICK = "1"; $env:DESKWAY_SELFTEST_MODE = $mode
  $env:DESKWAY_SELFTEST_URLS = $urls; $env:DESKWAY_SELFTEST_WAIT = "40"
  # Gán chuỗi rỗng cho biến môi trường không chắc xoá được biến trên mọi bản PowerShell: xoá hẳn.
  if ($flags) { $env:DESKWAY_CHROMIUM_FLAGS = "$flags" } else { Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue }
  if ($extra) { $env:DESKWAY_COLD_NOTRIM = $extra } else { Remove-Item Env:DESKWAY_COLD_NOTRIM -ErrorAction SilentlyContinue }
  $p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr.txt")
  for ($i = 0; $i -lt 150 -and -not (Test-Path "$out/phase1.json"); $i++) { Start-Sleep 1 }
  Start-Sleep 3
  $a = PrivMB; $ca = CompMB
  for ($i = 0; $i -lt 40 -and -not (Test-Path "$out/phase15.json"); $i++) { Start-Sleep 1 }
  $b = PrivMB; $cb = CompMB
  $p | Wait-Process -Timeout 60 -ErrorAction SilentlyContinue
  Get-Process deskway -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep 3
  $cd = [math]::Max(0, $cb - $ca)
  $resume = if (Test-Path "$out/resume.json") { Get-Content "$out/resume.json" } else { "-" }
  "MATRIX-WIN $name | 6 tab mở: $($a.mb) MB ($($a.n) tiến trình) | sau khi ẩn 5 tab: $($b.mb) MB + nén $cd MB = $($b.mb + $cd) MB ($($b.n) tiến trình) | mở lại: $resume"
  if (-not (Test-Path "$out/phase1.json")) {
    "  (không chạy tới phase1, mã thoát: $($p.ExitCode))"; Get-Content (Join-Path $out "stderr.txt") -Tail 40
    Get-ChildItem $env:DESKWAY_PROFILE -Recurse -Filter "*.dmp" -ErrorAction SilentlyContinue | Select-Object -First 3 | ForEach-Object { "  dump: $($_.FullName)" }
    "  --- Lỗi trong Event Log (module, vị trí):"
    Get-WinEvent -FilterHashtable @{ LogName = "Application"; Id = 1000 } -MaxEvents 2 -ErrorAction SilentlyContinue | ForEach-Object { "  " + (($_.Message -split "`n" | Select-Object -First 12) -join " | ") }
    $dmp = Get-ChildItem (Join-Path $env:RUNNER_TEMP "dumps") -Filter "Deskway*.dmp" -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 1
    $cdb = "C:\Program Files (x86)\Windows Kits\10\Debuggers\x64\cdb.exe"
    if ($dmp -and (Test-Path $cdb)) {
      "  --- Ngăn xếp lúc lỗi ($($dmp.Name)):"
      & $cdb -z $dmp.FullName -c ".ecxr; kn 30; q" 2>&1 | Select-String -Pattern "^\s*[0-9a-f]{2} |ExceptionAddress|ExceptionCode|Attempt to" | Select-Object -First 40 | ForEach-Object { "  $($_.Line)" }
    } elseif ($dmp) { "  Có file dump nhưng không có cdb" } else { "  Không có file dump" }
  }
  Get-ChildItem $out -Filter "trim-*.txt" | ForEach-Object { "  trim $($_.BaseName): $(Get-Content $_.FullName)" }
  Select-String -Path (Join-Path $out "stderr.txt") -Pattern "deskway-cold" | Where-Object { $_.Line -notmatch "lệnh 1[12] được" } | Select-Object -First 8 | ForEach-Object { "  $($_.Line)" }
}

# Ghi file dump khi Deskway lỗi (Windows Error Reporting, LocalDumps) để xem lỗi nằm ở đâu.
$dumps = Join-Path $env:RUNNER_TEMP "dumps"; New-Item -ItemType Directory -Force $dumps | Out-Null
$k = "HKLM:\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\Deskway.exe"
New-Item -Force $k | Out-Null
New-ItemProperty -Force -Path $k -Name DumpFolder -PropertyType ExpandString -Value $dumps | Out-Null
New-ItemProperty -Force -Path $k -Name DumpType -PropertyType DWord -Value 1 | Out-Null
New-ItemProperty -Force -Path $k -Name DumpCount -PropertyType DWord -Value 5 | Out-Null

Run "ngu" "sleep" "" ""
Run "lanh" "cold" "" ""
# Chạy lại mỗi kiểu một lần nữa để bắt lỗi thoát giữa chừng (từng gặp 0xC0000005 khi đang tải).
Run "ngu-2" "sleep" "" ""
Run "lanh-2" "cold" "" ""
Run "ngu-3" "sleep" "" ""
Run "lanh-3" "cold" "" ""
