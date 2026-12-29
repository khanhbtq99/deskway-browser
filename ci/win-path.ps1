# Mở tệp bằng đường dẫn Windows: tham số dòng lệnh lúc Deskway chưa chạy và lúc đang chạy (như "Mở bằng" Deskway).
# Đường dẫn có dấu cách, chữ tiếng Việt và ký tự #, % phải mở đúng file:///, không thành tìm kiếm hay tên miền.
param([string]$Dir = "dist/Deskway")
$ErrorActionPreference = "Continue"
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$out = Join-Path $env:RUNNER_TEMP "path"; New-Item -ItemType Directory -Force $out | Out-Null
$folder = Join-Path $env:RUNNER_TEMP "Thư mục thử #1 (100%)"; New-Item -ItemType Directory -Force $folder | Out-Null
$f1 = Join-Path $folder "trang một.html"; $f2 = Join-Path $folder "trang hai.html"
[IO.File]::WriteAllText($f1, "<!doctype html><title>DW-PATH-ONE</title><p>1", [Text.Encoding]::UTF8)
[IO.File]::WriteAllText($f2, "<!doctype html><title>DW-PATH-TWO</title><p>2", [Text.Encoding]::UTF8)
Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue
Remove-Item Env:DESKWAY_SELFTEST_URLS -ErrorAction SilentlyContinue
$env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "path-profile"
$env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_WAIT = "2000"
function Probe {
  $f = Join-Path $out "state.json"; Remove-Item $f -ErrorAction SilentlyContinue
  Add-Content -Path (Join-Path $out "cmds.jsonl") -Value "probe" -Encoding utf8
  for ($i = 0; $i -lt 40 -and -not (Test-Path $f); $i++) { Start-Sleep -Milliseconds 100 }
  Start-Sleep -Milliseconds 100; Get-Content $f -Raw -Encoding utf8 -ErrorAction SilentlyContinue | ConvertFrom-Json
}
function Tabs($st) { $l = @(); foreach ($t in $st.space.pinned) { $l += $t }; foreach ($it in $st.space.items) { if ($it.kind -eq "tab") { $l += $it.tab } else { foreach ($t in $it.tabs) { $l += $t } } }; $l }
$bad = 0
function Check($what, $title) {
  $st = Probe
  $t = Tabs $st | Where-Object { $_.id -eq $st.active } | Select-Object -First 1
  $ok = $t -and $t.url -like "file:///*" -and $t.title -eq $title
  if (-not $ok) { $script:bad++ }
  Write-Host "PATH $what : $(if ($ok) { 'đạt' } else { 'SAI' }) (tab đang xem: $($t.url) | $($t.title))"
}
$p = Start-Process -PassThru -FilePath $exe -ArgumentList "`"$f1`"" -RedirectStandardError (Join-Path $out "stderr.txt")
Start-Sleep 25
Check "mở tệp lúc Deskway chưa chạy" "DW-PATH-ONE"
Start-Process -FilePath $exe -ArgumentList "`"$f2`""
Start-Sleep 8
Check "mở tệp lúc Deskway đang chạy" "DW-PATH-TWO"
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force
if ($bad -gt 0) { Write-Host "PATH: $bad SAI"; exit 1 }
Write-Host "PATH: đạt hết"
exit 0
