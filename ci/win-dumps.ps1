# Ghi file dump khi Deskway lỗi (Windows Error Reporting, LocalDumps) và in ngăn xếp lúc lỗi bằng cdb.
$global:DwDumps = Join-Path $env:RUNNER_TEMP "dumps"
function Enable-DwDumps {
  New-Item -ItemType Directory -Force $global:DwDumps | Out-Null
  $k = "HKLM:\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\Deskway.exe"
  New-Item -Force $k | Out-Null
  New-ItemProperty -Force -Path $k -Name DumpFolder -PropertyType ExpandString -Value $global:DwDumps | Out-Null
  New-ItemProperty -Force -Path $k -Name DumpType -PropertyType DWord -Value 1 | Out-Null
  New-ItemProperty -Force -Path $k -Name DumpCount -PropertyType DWord -Value 10 | Out-Null
}
function Show-DwCrash($label) {
  Start-Sleep 5
  $dmp = Get-ChildItem $global:DwDumps -Filter "*.dmp" -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 1
  if (-not $dmp) { "  ($label) Không có file dump"; return }
  $cdb = "C:\Program Files (x86)\Windows Kits\10\Debuggers\x64\cdb.exe"
  if (-not (Test-Path $cdb)) { "  ($label) Có dump $($dmp.Name) nhưng không có cdb"; return }
  $rel = (Resolve-Path "target/release" -ErrorAction SilentlyContinue).Path
  $sym = "srv*$env:RUNNER_TEMP\sym*https://msdl.microsoft.com/download/symbols;$rel"
  "  --- ($label) Ngăn xếp lúc lỗi, $($dmp.Name):"
  & $cdb -z $dmp.FullName -y $sym -c ".lastevent; .ecxr; kn 40; q" 2>&1 |
    Where-Object { $_ -match "^\s*[0-9a-f]{2} [0-9a-f`]+ |Last event|ExceptionAddress|ExceptionCode|Access violation|Attempt to" } |
    Select-Object -First 50 | ForEach-Object { "  $_" }
  Move-Item $dmp.FullName "$($dmp.FullName).done" -Force -ErrorAction SilentlyContinue
}
