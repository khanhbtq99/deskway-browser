# Dựng lại Deskway với phiên bản 0.0.1 và nguồn cập nhật thử (máy chủ trên chính máy thử), cho bài tự cập nhật 2 đến 5.
# Chỉ lấy Deskway.dll và deskway-update.exe; phần còn lại dùng chung với bản mới.
param([Parameter(Mandatory)][string]$Out, [string]$FeedUrl = "http://127.0.0.1:8765")
$ErrorActionPreference = "Stop"
$keep = @{}; foreach ($v in "DESKWAY_BUILD_VERSION", "DESKWAY_UPDATE_URL", "DESKWAY_UPDATE_PUBKEY", "DESKWAY_UPDATE_PUBKEY_SPARE") { $keep[$v] = [Environment]::GetEnvironmentVariable($v) }
$env:DESKWAY_BUILD_VERSION = "0.0.1"; $env:DESKWAY_UPDATE_URL = $FeedUrl; $env:DESKWAY_UPDATE_PUBKEY = $env:PUBKEY; $env:DESKWAY_UPDATE_PUBKEY_SPARE = $env:PUBKEY_SPARE
try {
  $ErrorActionPreference = "Continue"; cargo build --release --locked; $code = $LASTEXITCODE; $ErrorActionPreference = "Stop"
  if ($code -ne 0) { throw "Không dựng được bản 0.0.1" }
} finally { foreach ($v in $keep.Keys) { [Environment]::SetEnvironmentVariable($v, $keep[$v]) } }
New-Item -ItemType Directory -Force $Out | Out-Null
if (Test-Path target/release/deskway_core.dll) { Copy-Item -Force target/release/deskway_core.dll "$Out/Deskway.dll" }
Copy-Item -Force target/release/deskway-update.exe "$Out/deskway-update.exe"
