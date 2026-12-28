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
# Tải ký hiệu gỡ lỗi của libcef (một lần) để ngăn xếp lúc lỗi có tên hàm Chromium.
function Get-DwCefSymbols {
  $dir = Join-Path $env:RUNNER_TEMP "cefsym"
  if (Test-Path (Join-Path $dir "libcef.dll.pdb")) { return $dir }
  try {
    $idx = Invoke-RestMethod "https://cef-builds.spotifycdn.com/index.json" -TimeoutSec 120
    $want = ($idx.windows64.versions | Where-Object { $_.cef_version -like "158.0.7+*" } | Select-Object -First 1)
    $f = $want.files | Where-Object { $_.type -eq "release_symbols" } | Select-Object -First 1
    if (-not $f) { Write-Host "  Không thấy ký hiệu libcef cho 158.0.7"; return $null }
    New-Item -ItemType Directory -Force $dir | Out-Null
    $arc = Join-Path $env:RUNNER_TEMP $f.name
    Write-Host "  Tải ký hiệu libcef: $($f.name) ($([math]::Round($f.size / 1MB)) MB)"
    Invoke-WebRequest "https://cef-builds.spotifycdn.com/$($f.name)" -OutFile $arc -TimeoutSec 900
    tar -xjf $arc -C $dir 2>&1 | Out-Null
    $pdb = Get-ChildItem $dir -Recurse -Filter "libcef.dll.pdb" | Select-Object -First 1
    if ($pdb) { Move-Item $pdb.FullName (Join-Path $dir "libcef.dll.pdb") -Force; Remove-Item $arc -Force; return $dir }
  } catch { Write-Host "  Không tải được ký hiệu libcef: $_" }
  return $null
}

function Show-DwCrash($label) {
  Start-Sleep 5
  $dmp = Get-ChildItem $global:DwDumps -Filter "*.dmp" -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 1
  if (-not $dmp) { "  ($label) Không có file dump"; return }
  $cdb = "C:\Program Files (x86)\Windows Kits\10\Debuggers\x64\cdb.exe"
  if (-not (Test-Path $cdb)) { "  ($label) Có dump $($dmp.Name) nhưng không có cdb"; return }
  $rel = (Resolve-Path "target/release" -ErrorAction SilentlyContinue).Path; if (-not $rel) { $rel = (Resolve-Path "dist/pdb" -ErrorAction SilentlyContinue).Path }
  $cefsym = @(Get-DwCefSymbols) | Where-Object { $_ -and (Test-Path (Join-Path $_ "libcef.dll.pdb")) } | Select-Object -First 1
  $sym = "srv*$env:RUNNER_TEMP\sym*https://msdl.microsoft.com/download/symbols;$rel"
  if ($cefsym) { $sym = "$sym;$cefsym" }
  "  --- ($label) Ngăn xếp lúc lỗi, $($dmp.Name):"
  $exe = (Resolve-Path "dist/Deskway/Deskway.exe" -ErrorAction SilentlyContinue).Path
  $cmds = ".symopt+0x40; .reload /f; lmv m Deskway; .lastevent; .ecxr; kn 40; q"
  $out = & $cdb -z $dmp.FullName -y $sym -i (Split-Path $exe) -c $cmds 2>&1 | ForEach-Object { "$_" }
  $out | Where-Object { $_ -match '^\s*[0-9a-f]{2}\s' -or $_ -match 'Last event|Access violation|Attempt to|^rip=|^\S+!\S+:|Symbol file|pdb symbols|no symbols|deferred' } |
    Select-Object -First 70 | ForEach-Object { "  $_" }
  "  --- Event Log:"
  Get-WinEvent -FilterHashtable @{ LogName = "Application"; Id = 1000 } -MaxEvents 1 -ErrorAction SilentlyContinue |
    ForEach-Object { "  " + (($_.Message -split "`n" | Select-String -Pattern "module name|Fault offset" | ForEach-Object { $_.Line.Trim() }) -join " | ") }
  Move-Item $dmp.FullName "$($dmp.FullName).done" -Force -ErrorAction SilentlyContinue
}
