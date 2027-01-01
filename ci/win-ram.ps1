# Đo RAM thật trên máy Windows của GitHub Actions, như ci/ram-matrix.sh trên Linux.
# RAM = tổng "Working Set - Private" của các tiến trình Deskway, cộng phần tiến trình
# Memory Compression của Windows tăng thêm (trang bị đẩy ra vẫn nằm trong RAM ở dạng nén).
# -Looks frost,calm,glass: thay vào đó so RAM giữa các theme, cùng một bộ trang trên máy (ít nhiễu) rồi với trang thật.
# -Exe: chạy thẳng file này (bài thử gói Store).
param([string]$Dir, [string[]]$Looks = @(), [string]$Exe = "")
$ErrorActionPreference = "Continue"
$exe = if ($Exe) { $Exe } else { Join-Path (Resolve-Path $Dir).Path "Deskway.exe" }
$urls = "https://vnexpress.net/ https://dantri.com.vn/ https://www.youtube.com/ https://vi.wikipedia.org/wiki/Vi%E1%BB%87t_Nam https://github.com/"
# Đã đo các bộ cờ Chromium học từ Ardia (bỏ dịch vụ nền, PartitionAlloc giữ ít bộ nhớ trống,
# bỏ tiến trình render dự phòng) ở 0.1.27–0.1.30: không giảm RAM ngoài sai số, nên không bật.

function PrivMB {
  $s = (Get-Counter '\Process(deskway*)\Working Set - Private' -ErrorAction SilentlyContinue).CounterSamples
  [pscustomobject]@{ mb = [math]::Round((($s | Measure-Object CookedValue -Sum).Sum) / 1MB); n = @($s).Count }
}
# RAM chia theo loại tiến trình (trình duyệt, trang, GPU, tiện ích...), MB.
function SplitMB {
  $ids = @{}; foreach ($c in (Get-Counter '\Process(deskway*)\ID Process' -ErrorAction SilentlyContinue).CounterSamples) { $ids[$c.InstanceName] = [int]$c.CookedValue }
  $cmd = @{}; foreach ($w in Get-CimInstance Win32_Process -Filter "Name='Deskway.exe'" -ErrorAction SilentlyContinue) { $cmd[[int]$w.ProcessId] = $w.CommandLine }
  $g = @{}
  foreach ($c in (Get-Counter '\Process(deskway*)\Working Set - Private' -ErrorAction SilentlyContinue).CounterSamples) {
    $line = $cmd[$ids[$c.InstanceName]]
    $t = if ($line -match '--type=(\S+)') { $Matches[1] } else { "browser" }
    if ($line -match '--utility-sub-type=(\S+)') { $t += ":" + ($Matches[1] -replace '^.*\.', '') }
    $g[$t] = [double]$g[$t] + $c.CookedValue
  }
  ($g.GetEnumerator() | Sort-Object Value -Descending | ForEach-Object { "$($_.Key) $([math]::Round($_.Value / 1MB))" }) -join ", "
}
function CompMB {
  $p = Get-Process -Name "Memory Compression" -ErrorAction SilentlyContinue
  if ($p) { [math]::Round($p.WorkingSet64 / 1MB) } else { 0 }
}

function Run($name, $mode, $flags, $extra, $keep, $look = "") {
  # Một Deskway còn sót từ bước trước sẽ giữ khoá một phiên và làm lần đo này hỏng.
  Get-Process deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
  $out = Join-Path $env:RUNNER_TEMP "wm-$name"; Remove-Item -Recurse -Force $out -ErrorAction SilentlyContinue; New-Item -ItemType Directory $out | Out-Null
  # $keep: dùng lại một hồ sơ đã dùng (đã tải danh sách chặn, có lịch sử, cookie), như máy người dùng thật.
  $env:DESKWAY_PROFILE = if ($keep) { Join-Path $env:RUNNER_TEMP "wp-$keep" } else { Join-Path $env:RUNNER_TEMP "wp-$name" }
  if (-not $keep) { Remove-Item -Recurse -Force $env:DESKWAY_PROFILE -ErrorAction SilentlyContinue }
  if ($look) { New-Item -ItemType Directory -Force $env:DESKWAY_PROFILE | Out-Null; [IO.File]::WriteAllText((Join-Path $env:DESKWAY_PROFILE "settings.json"), ('{"look":"' + $look + '"}')) }
  $env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_QUICK = "1"; $env:DESKWAY_SELFTEST_MODE = $mode
  $env:DESKWAY_SELFTEST_URLS = $urls; $env:DESKWAY_SELFTEST_WAIT = "40"
  # Gán chuỗi rỗng cho biến môi trường không chắc xoá được biến trên mọi bản PowerShell: xoá hẳn.
  if ($flags) { $env:DESKWAY_CHROMIUM_FLAGS = "$flags" } else { Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue }
  if ($extra) { $env:DESKWAY_COLD_NOTRIM = $extra } else { Remove-Item Env:DESKWAY_COLD_NOTRIM -ErrorAction SilentlyContinue }
  $p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr.txt")
  for ($i = 0; $i -lt 150 -and -not (Test-Path "$out/phase1.json"); $i++) { Start-Sleep 1 }
  Start-Sleep 3
  $a = PrivMB; $ca = CompMB; $sa = SplitMB
  for ($i = 0; $i -lt 40 -and -not (Test-Path "$out/phase15.json"); $i++) { Start-Sleep 1 }
  $b = PrivMB; $cb = CompMB; $sb = SplitMB
  $p | Wait-Process -Timeout 60 -ErrorAction SilentlyContinue
  Get-Process deskway -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep 3
  $cd = [math]::Max(0, $cb - $ca)
  $resume = if (Test-Path "$out/resume.json") { Get-Content "$out/resume.json" } else { "-" }
  "MATRIX-WIN $name | 6 tab mở: $($a.mb) MB ($($a.n) tiến trình) | sau khi ẩn 5 tab: $($b.mb) MB + nén $cd MB = $($b.mb + $cd) MB ($($b.n) tiến trình) | mở lại: $resume"
  "  chia theo tiến trình, 6 tab mở: $sa"
  "  chia theo tiến trình, sau khi ẩn: $sb"
  if (-not (Test-Path "$out/phase1.json")) {
    "  (không chạy tới phase1, mã thoát: $($p.ExitCode))"; Get-Content (Join-Path $out "stderr.txt") -Tail 40
    Get-ChildItem $env:DESKWAY_PROFILE -Recurse -Filter "*.dmp" -ErrorAction SilentlyContinue | Select-Object -First 3 | ForEach-Object { "  dump: $($_.FullName)" }
    Show-DwCrash $name
  }
  Get-ChildItem $out -Filter "trim-*.txt" | ForEach-Object { "  trim $($_.BaseName): $(Get-Content $_.FullName)" }
  Select-String -Path (Join-Path $out "stderr.txt") -Pattern "deskway-cold" | Where-Object { $_.Line -notmatch "lệnh 1[12] được" } | Select-Object -First 8 | ForEach-Object { "  $($_.Line)" }
}

. (Join-Path $PSScriptRoot "win-dumps.ps1")
Enable-DwDumps

if ($Looks.Count) {
  $server = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList @("-m", "http.server", "8793", "--bind", "127.0.0.1", "--directory", (Resolve-Path ci/test-pages).Path)
  $real = $urls
  $urls = (1..5 | ForEach-Object { "http://127.0.0.1:8793/chu.html?$_" }) -join " "
  foreach ($i in 1..2) { foreach ($l in $Looks) { Run "trang-may-$l-$i" "sleep" "" "" "" $l } }
  $urls = $real
  foreach ($l in $Looks) { Run "trang-that-$l" "sleep" "" "" "" $l }
  # Hồ sơ đã dùng (danh sách chặn, lịch sử, cookie): con số gần máy người dùng nhất. Cùng một hồ sơ cho mọi theme, xen kẽ.
  Run "dung-khoi" "cold" "" "" "dung" $Looks[0]
  foreach ($i in 1..3) { foreach ($l in $Looks) { Run "dung-$l-$i" "cold" "" "" "dung" $l } }
  Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
  exit 0
}
Run "ngu" "sleep" "" ""
Run "lanh" "cold" "" ""

# Hồ sơ mới và hồ sơ đã dùng, xen kẽ (lần đầu với hồ sơ đã dùng chỉ để tải danh sách chặn, tạo lịch sử và cookie, không tính).
Run "dung-khoi" "cold" "" "" "dung"
Run "dung-1" "cold" "" "" "dung"
Run "moi-1" "cold" "" ""
Run "dung-2" "cold" "" "" "dung"
Run "moi-2" "cold" "" ""
Run "dung-3" "cold" "" "" "dung"
Get-ChildItem (Join-Path $env:RUNNER_TEMP "wp-dung") -Recurse -File -ErrorAction SilentlyContinue | Sort-Object Length -Descending | Select-Object -First 12 | ForEach-Object { "  hồ sơ đã dùng: $($_.FullName.Substring($env:RUNNER_TEMP.Length)) $([math]::Round($_.Length / 1MB, 1)) MB" }

