# Gói Microsoft Store trên Windows thật: cài, mở, duyệt, giữ dữ liệu, nâng bản, không tự cập nhật, gỡ sạch.
# -Quick: chỉ bản kê và cài/gỡ (dùng được với file chạy của một bản đã phát hành, chưa có src/store.rs).
param([string]$Msix, [string]$Msix2 = "", [string]$Cer, [string]$Dir = "", [string]$Name = "Deskway.StoreTest", [switch]$Quick)
$ErrorActionPreference = "Continue"
$script:bad = 0
function Check($what, $ok, $note = "") { if ($ok) { "STORE đạt: $what $note" } else { $script:bad++; "STORE HỎNG: $what $note"; Write-Host "::error::Gói Store: $what $note" } }
function Kill-Dw { Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2 }
function Clear-DwEnv { Get-ChildItem Env: | Where-Object { $_.Name -like "DESKWAY_*" -and $_.Name -ne "DESKWAY_BUILD_VERSION" } | ForEach-Object { Remove-Item "Env:$($_.Name)" } }
# Windows PowerShell 5 có sẵn WinRT; mở địa chỉ hay file bằng đúng gói này như khi nó là trình duyệt mặc định.
function Launch($kind, $target, $family) {
  $s = @'
param($kind, $target, $family)
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$as = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq "AsTask" -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
function Await($op, $t) { $k = $as.MakeGenericMethod($t).Invoke($null, @($op)); [void]$k.Wait(20000); $k.Result }
[void][Windows.System.Launcher, Windows.System, ContentType = WindowsRuntime]
[void][Windows.Storage.StorageFile, Windows.Storage, ContentType = WindowsRuntime]
$o = New-Object Windows.System.LauncherOptions
$o.TargetApplicationPackageFamilyName = $family
if ($kind -eq "uri") { Await ([Windows.System.Launcher]::LaunchUriAsync([Uri]$target, $o)) ([bool]) }
else { $f = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($target)) ([Windows.Storage.StorageFile]); Await ([Windows.System.Launcher]::LaunchFileAsync($f, $o)) ([bool]) }
'@
  $p = Join-Path $env:RUNNER_TEMP "dw-launch.ps1"; [IO.File]::WriteAllText($p, $s, (New-Object Text.UTF8Encoding $true))
  powershell.exe -NoProfile -ExecutionPolicy Bypass -File $p $kind $target $family 2>&1 | Select-Object -Last 2
}

# Bản thường đang có dữ liệu trên cùng máy: gói Store không được đụng vào.
$old = Join-Path $env:LOCALAPPDATA "Deskway"; New-Item -ItemType Directory -Force $old | Out-Null
$mark = Join-Path $old "session.json"; Set-Content $mark '{"ban-thuong":1}'; $markHash = (Get-FileHash $mark).Hash
$oldBefore = @(Get-ChildItem $old -Recurse -File).Count

Import-Certificate -FilePath $Cer -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null
$t = [Diagnostics.Stopwatch]::StartNew()
Add-AppxPackage -Path $Msix -ErrorVariable e -ErrorAction SilentlyContinue
$pkg = Get-AppxPackage -Name $Name
Check "cài được gói" ($null -ne $pkg) "$($pkg.PackageFullName), $([math]::Round($t.Elapsed.TotalSeconds)) s $e"
if (-not $pkg) { "STORE tổng: $script:bad lỗi"; exit 1 }
$fam = $pkg.PackageFamilyName; $ver1 = $pkg.Version
$alias = Join-Path $env:LOCALAPPDATA "Microsoft\WindowsApps\deskway.exe"
$data = Join-Path $env:LOCALAPPDATA "Packages\$fam"; $prof = Join-Path $data "LocalState\Deskway"
Check "có tên gọi deskway.exe" (Test-Path $alias)
Check "gói không mang chương trình cập nhật" (-not (Test-Path (Join-Path $pkg.InstallLocation "deskway-update.exe")))
$start = Get-StartApps | Where-Object { $_.AppID -eq "$fam!Deskway" }
Check "có trong menu Start" ($null -ne $start) "$($start.Name)"
$cap = "HKCU:\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages\$($pkg.PackageFullName)\Deskway\Capabilities"
$urls = Get-ItemProperty "$cap\URLAssociations" -ErrorAction SilentlyContinue; $files = Get-ItemProperty "$cap\FileAssociations" -ErrorAction SilentlyContinue
Check "Windows nhận Deskway mở được http và https" ($urls.http -and $urls.https) "http=$($urls.http) https=$($urls.https)"
Check "Windows nhận Deskway mở được .html, .pdf" ($files.'.html' -and $files.'.pdf') ".html=$($files.'.html')"

if (-not $Quick) {
  Clear-DwEnv; Kill-Dw
  $out = Join-Path $env:RUNNER_TEMP "store-out"; New-Item -ItemType Directory -Force $out | Out-Null
  $info = Join-Path $out "info.json"
  Start-Process -FilePath $alias -ArgumentList "--store-info", $info, "startup" -Wait
  $i = if (Test-Path $info) { Get-Content -Raw $info | ConvertFrom-Json }
  "STORE thông tin: $($i | ConvertTo-Json -Compress)"
  Check "Deskway biết mình ở trong gói" ($i.family -eq $fam)
  Check "dữ liệu nằm trong thư mục riêng của gói" ($i.profile -eq $prof) $i.profile
  Check "bật và tắt mở cùng Windows" ("$($i.startup)" -eq "ok ok") "$($i.startup)"
  Check "chưa tự nhận là trình duyệt mặc định" ($i.is_default -eq $false)

  # Duyệt trang thật, ở hồ sơ thật của gói.
  function Browse($label, $urls) {
    $d = Join-Path $out $label; New-Item -ItemType Directory -Force $d | Out-Null
    $env:DESKWAY_SELFTEST = $d; $env:DESKWAY_SELFTEST_QUICK = "1"; $env:DESKWAY_SELFTEST_WAIT = "20"; $env:DESKWAY_SELFTEST_URLS = $urls
    Start-Process -FilePath $alias | Out-Null
    for ($k = 0; $k -lt 60 -and -not (Test-Path "$d/phase1.json"); $k++) { Start-Sleep 1 }
    for ($k = 0; $k -lt 45 -and (Get-Process Deskway -ErrorAction SilentlyContinue); $k++) { Start-Sleep 1 }
    Clear-DwEnv; Kill-Dw
    if (Test-Path "$d/phase1.json") { Get-Content -Raw "$d/phase1.json" | ConvertFrom-Json }
  }
  $r = Browse "lan1" "https://vi.wikipedia.org/wiki/Hu%E1%BA%BF https://github.com/"
  $tabs = @($r.tabs | ForEach-Object { "$($_.title) <$($_.url)>" }); "STORE tab lần 1: $($tabs -join ' | ')"
  Check "mở và duyệt được trang thật" (@($r.tabs | Where-Object { $_.url -match "wikipedia" -and $_.title -match "Huế" }).Count -eq 1)
  Check "tạo dữ liệu trong thư mục của gói" ((Test-Path "$prof\session.json") -and (Test-Path "$prof\User Data"))
  $lost = Join-Path $data "LocalCache\Local\Deskway"
  Check "không có dữ liệu rơi vào chỗ Windows chuyển hướng" (-not (Test-Path $lost))
  $r = Browse "lan2" ""
  Check "mở lại vẫn còn tab" (@($r.tabs | Where-Object { $_.url -match "wikipedia" }).Count -eq 1)

  # Nhân Chromium tự nối tới đâu khi chỉ mở một trang trống trơn (để đối chiếu với chính sách riêng tư). Hồ sơ mới.
  # Yêu cầu do mã Rust gửi (danh sách chặn, trang lừa đảo) không đi qua nhân nên không có ở đây.
  $net = Join-Path $out "net.json"
  $env:DESKWAY_PROFILE = Join-Path $out "ho-so-mang"; $env:DESKWAY_CHROMIUM_FLAGS = "--log-net-log=$net"
  $env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_QUICK = "1"; $env:DESKWAY_SELFTEST_WAIT = "60"; $env:DESKWAY_SELFTEST_URLS = "https://example.com/"
  Start-Process -FilePath $alias | Out-Null
  for ($k = 0; $k -lt 110 -and ($k -lt 10 -or (Get-Process Deskway -ErrorAction SilentlyContinue)); $k++) { Start-Sleep 1 }
  Clear-DwEnv; Kill-Dw
  if (Test-Path $net) {
    $hosts = [regex]::Matches((Get-Content -Raw $net), '"url":"(https?|wss?)://([^/"\\:]+)') | ForEach-Object { $_.Groups[2].Value } | Group-Object | Sort-Object Name
    "STORE nhân nối tới: $(($hosts | ForEach-Object { "$($_.Name) ($($_.Count))" }) -join ', ')"
    # Đường dẫn cụ thể (bỏ phần sau dấu ?), để biết nhân hỏi gì.
    [regex]::Matches((Get-Content -Raw $net), '"url":"((?:https?|wss?)://[^"?]+)') | ForEach-Object { $_.Groups[1].Value } | Where-Object { $_ -notmatch "example\.com" } | Sort-Object -Unique | ForEach-Object { "STORE   $_" }
  } else { "STORE không có nhật ký mạng" }

  # Liên kết và file từ ứng dụng khác, cả khi Deskway chưa mở và đang mở.
  $l1 = Launch "uri" "https://example.com/?dw-lien-ket-1" $fam; Start-Sleep 15
  $l2 = Launch "uri" "https://example.com/?dw-lien-ket-2" $fam; Start-Sleep 6
  $html = Join-Path $env:RUNNER_TEMP "dw thu mo file.html"; Set-Content $html "<title>dw-file</title>dw"
  $l3 = Launch "file" $html $fam; Start-Sleep 6
  "STORE mở từ ứng dụng khác: $l1, $l2, $l3; tiến trình Deskway: $(@(Get-Process Deskway -ErrorAction SilentlyContinue).Count)"
  $w = Get-Process Deskway -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
  $crt = @($w.Modules | Where-Object { $_.ModuleName -eq "vcruntime140.dll" } | ForEach-Object FileName)
  Check "dùng vcruntime140.dll đi kèm gói, không nhờ máy có sẵn" ($crt.Count -gt 0 -and $crt[0] -like "$($pkg.InstallLocation)*") "$crt"
  if ($w) { [void]$w.CloseMainWindow() }
  for ($k = 0; $k -lt 25 -and (Get-Process Deskway -ErrorAction SilentlyContinue); $k++) { Start-Sleep 1 }
  $n = @(Get-Process Deskway -ErrorAction SilentlyContinue).Count; Kill-Dw
  Check "đóng cửa sổ thì tắt hẳn" ($n -eq 0) "còn $n tiến trình"
  $s = Get-Content -Raw "$prof\session.json"
  Check "mở liên kết khi Deskway chưa chạy" ($s -match "dw-lien-ket-1")
  Check "mở liên kết khi Deskway đang chạy" ($s -match "dw-lien-ket-2")
  Check "mở file .html" ($s -match "dw%20thu%20mo%20file|dw thu mo file")

  # Sandbox của Chromium phải còn trong gói (chạy ở tiến trình riêng vì bài đó tự thoát).
  pwsh -NoProfile -File (Join-Path $PSScriptRoot "win-sandbox.ps1") -Exe $alias | Where-Object { $_ -match "SANDBOX (browser|renderer|gpu|tổng)" }
  Check "tiến trình trang web chạy trong sandbox" ($LASTEXITCODE -eq 0); Clear-DwEnv; Kill-Dw

  # Tự cập nhật: bản dựng này mang số 0.1.x nên kênh cập nhật thường luôn có bản mới hơn. Trong gói phải bỏ qua.
  function UpdateCheck($exe) {
    $d = Join-Path $out ("cap-nhat-" + [guid]::NewGuid().ToString("N").Substring(0, 6)); New-Item -ItemType Directory $d | Out-Null
    $env:DESKWAY_UPDATE_SELFTEST = $d; $env:DESKWAY_PROFILE = Join-Path $d "ho-so"
    Start-Process -FilePath $exe | Out-Null
    for ($k = 0; $k -lt 60 -and -not (Get-ChildItem $d -Filter "check-*.json"); $k++) { Start-Sleep 1; if ($exe -ne $alias -and (Get-ChildItem (Join-Path (Split-Path $exe) ".update\staging") -Recurse -File -ErrorAction SilentlyContinue)) { break } }
    $f = Get-ChildItem $d -Filter "check-*.json" | Select-Object -First 1
    Start-Sleep 2; Clear-DwEnv; Kill-Dw
    if ($f) { Get-Content -Raw $f.FullName } else { "chưa xong (đang tải)" }
  }
  $u = UpdateCheck $alias
  Check "gói Store không tự cập nhật" ($u -match '"latest"') $u
  if ($Dir) {
    $copy = Join-Path $env:RUNNER_TEMP "ban-thuong"; Copy-Item $Dir $copy -Recurse
    $u = UpdateCheck (Join-Path $copy "Deskway.exe")
    Check "đối chứng: cùng file chạy ngoài gói thì vẫn tìm bản mới" ($u -notmatch '"latest"|"off"') $u
    Remove-Item -Recurse -Force $copy
  }

  if ($Msix2) {
    Add-AppxPackage -Path $Msix2 -ErrorVariable e -ErrorAction SilentlyContinue
    $pkg = Get-AppxPackage -Name $Name
    Check "Store nâng bản" ([version]$pkg.Version -gt [version]$ver1) "$ver1 -> $($pkg.Version) $e"
    $r = Browse "lan3" ""
    Check "nâng bản xong vẫn còn tab" (@($r.tabs | Where-Object { $_.url -match "wikipedia" }).Count -eq 1)
  }
  $log = Join-Path $prof "deskway.log"; if (Test-Path $log) { "--- deskway.log"; Get-Content $log -Tail 12 }
}

Kill-Dw
Remove-AppxPackage -Package $pkg.PackageFullName -ErrorVariable e -ErrorAction SilentlyContinue; Start-Sleep 5
Check "gỡ được" ($null -eq (Get-AppxPackage -Name $Name)) "$e"
Check "gỡ xong không còn tên gọi, dữ liệu của gói" (-not (Test-Path $alias) -and -not (Test-Path $prof))
$reg = @("HKCU:\Software\Clients\StartMenuInternet\Deskway", "HKCU:\Software\Classes\DeskwayURL", "HKCU:\Software\Classes\DeskwayHTML") | Where-Object { Test-Path $_ }
$lnk = Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Deskway.lnk"
Check "không để lại registry hay lối tắt" (-not $reg -and -not $lnk) "$reg $lnk"
Check "dữ liệu của bản thường còn nguyên" (((Get-FileHash $mark).Hash -eq $markHash) -and (@(Get-ChildItem $old -Recurse -File).Count -eq $oldBefore))
"STORE tổng: $script:bad lỗi"
if ($script:bad -gt 0) { exit 1 }
exit 0
