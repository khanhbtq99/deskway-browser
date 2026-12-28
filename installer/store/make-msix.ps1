# Dựng gói Microsoft Store (.msix) từ thư mục Deskway đã đóng gói (dist/Deskway). Không đụng tới bộ cài và zip thường.
# Để nộp lên Store: truyền đúng Name, Publisher, PublisherName ở Partner Center > Product identity, không cần ký
# (Microsoft ký lại). Để cài thử trên máy: thêm -TestCert, script tự tạo chứng chỉ dùng một lần và ký.
param(
  [Parameter(Mandatory)] [string]$Dir,
  [Parameter(Mandatory)] [string]$Version,
  [Parameter(Mandatory)] [string]$Out,
  [string]$Name = "Deskway.StoreTest",
  [string]$Publisher = "CN=Deskway Store Test",
  [string]$PublisherName = "Deskway (thử)",
  [string]$TestCert = ""
)
$ErrorActionPreference = "Stop"
$here = $PSScriptRoot
# 0.2.140 -> 1.2.140.0: Store không nhận số đầu là 0 và giữ số cuối cho mình. Cộng 1 vào số đầu thì thứ tự bản vẫn đúng
# khi Deskway lên 1.x (thành 2.x.x.0).
$v = $Version.Split('.'); if ($v.Count -ne 3) { throw "Phiên bản phải có 3 phần: $Version" }
$pkgVer = "$([int]$v[0] + 1).$([int]$v[1]).$([int]$v[2]).0"

$bin = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\makeappx.exe" | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $bin) { throw "Không thấy makeappx.exe (Windows SDK)" }
$sdk = $bin.DirectoryName

$work = Join-Path ([IO.Path]::GetTempPath()) "deskway-msix-$PID"
Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
$root = Join-Path $work "root"; New-Item -ItemType Directory -Force $root | Out-Null
Copy-Item (Join-Path $Dir "*") $root -Recurse
# Store tự cập nhật: không mang theo chương trình cập nhật và file ký của kênh riêng.
foreach ($x in "deskway-update.exe", "manifest.json", "manifest.json.sig", ".update", "deskway-version.txt", "deskway-build.json") {
  Remove-Item -Recurse -Force (Join-Path $root $x) -ErrorAction SilentlyContinue
}
# Deskway.dll cần VCRUNTIME140.dll. Máy mới cài Windows chưa chắc có, thiếu là Deskway không mở được: mang theo bản của Microsoft.
if (-not (Test-Path (Join-Path $root "vcruntime140.dll"))) {
  $crt = Get-ChildItem "$env:ProgramFiles\Microsoft Visual Studio\*\*\VC\Redist\MSVC\*\x64\Microsoft.VC14*.CRT\vcruntime140.dll" -ErrorAction SilentlyContinue | Sort-Object { [version]$_.VersionInfo.FileVersionRaw } | Select-Object -Last 1
  if (-not $crt) { throw "Không thấy vcruntime140.dll của Visual Studio" }
  Copy-Item $crt.FullName $root
}
Copy-Item (Join-Path $here "Assets") $root -Recurse
$esc = { param($s) [Security.SecurityElement]::Escape($s) }
$m = [IO.File]::ReadAllText((Join-Path $here "AppxManifest.xml"))
$m = $m.Replace("@NAME@", (& $esc $Name)).Replace("@PUBLISHER@", (& $esc $Publisher)).Replace("@PUBLISHER_NAME@", (& $esc $PublisherName)).Replace("@VERSION@", $pkgVer)
[IO.File]::WriteAllText((Join-Path $root "AppxManifest.xml"), $m)

# resources.pri: để Windows chọn đúng cỡ biểu tượng, và biểu tượng không nền ở thanh tác vụ. Chỉ quét thư mục Assets.
$pri = Join-Path $work "pri"; New-Item -ItemType Directory $pri | Out-Null
Copy-Item (Join-Path $root "Assets") $pri -Recurse; Copy-Item (Join-Path $root "AppxManifest.xml") $pri
$cf = Join-Path $work "priconfig.xml"
& "$sdk\makepri.exe" createconfig /cf $cf /dq vi-VN /pv 10.0.0 /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw "makepri createconfig lỗi" }
$c = [xml](Get-Content -Raw $cf); $p = $c.resources.packaging; if ($p) { [void]$c.resources.RemoveChild($p) }; $c.Save($cf)
& "$sdk\makepri.exe" new /pr $pri /cf $cf /mn (Join-Path $pri "AppxManifest.xml") /of (Join-Path $root "resources.pri") /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw "makepri new lỗi" }

New-Item -ItemType Directory -Force (Split-Path -Parent $Out) | Out-Null
$log = & "$sdk\makeappx.exe" pack /d $root /p $Out /o 2>&1
if ($LASTEXITCODE -ne 0) { $log | Select-Object -Last 25; throw "makeappx lỗi" }

if ($TestCert) {
  $cert = New-SelfSignedCertificate -Type Custom -Subject $Publisher -KeyUsage DigitalSignature -FriendlyName "Deskway Store Test" -CertStoreLocation "Cert:\CurrentUser\My" -NotAfter (Get-Date).AddDays(2) -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")
  Export-Certificate -Cert $cert -FilePath $TestCert | Out-Null
  & "$sdk\signtool.exe" sign /fd SHA256 /sha1 $cert.Thumbprint $Out | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "signtool lỗi" }
  Remove-Item "Cert:\CurrentUser\My\$($cert.Thumbprint)"
}
Remove-Item -Recurse -Force $work
"Gói Store: $Out ($pkgVer, {0:N0} MB)" -f ((Get-Item $Out).Length / 1MB)
