# Chạy một nhóm bài thử Windows trên bản đã dựng ở job windows (tải về dist/). Mỗi nhóm chạy trên một máy riêng, song song.
# Nhóm chặn phát hành: update115, update140, update163, update201, update220, ui, reopen, tabclick. Các nhóm khác chỉ để xem, hỏng không chặn.
param([Parameter(Mandatory)][string]$Group, [string]$Dir = "dist/Deskway")
$ErrorActionPreference = "Stop"
# Lượt dò lỗi (DESKWAY_SOFT_FAIL=1, chỉ khi bấm chạy tay và chọn "soft"): nhóm hỏng ghi vào bản tóm tắt, không làm lượt hỏng.
$soft = $env:DESKWAY_SOFT_FAIL -eq "1"
$global:LASTEXITCODE = 0
$code = 0
try {
switch ($Group) {
  "update115" { ./ci/win-update.ps1 -OldTag v0.2.115 -OldSha B121BB25D211923C2BA055C6029846BF3A4AA77191209A75D5828C4BE8579CDA -OldZipSha 3070804FD8FDC47A08BA6156D9EB4425113106550FEE366F254E8EC3D1692A58 }
  "update140" { ./ci/win-update.ps1 -OldOnly -OldTag v0.2.140 -OldSha 3CAD300B16467C1483E1DB297F92231D4559F1BA0D2EF2EAC38A37FB663CDB67 -OldZipSha A1B9A083D62F00933D9B85F6FB14F1FBDE8C4BAEAD0FBC0C0BFFFB821C4AE4F4 }
  "update163" { ./ci/win-update.ps1 -OldOnly -OldTag v0.2.163 -OldSha 7262652B8025110C6A92C63EFBC94D88DAE8EC57CC33E3AC6E708ACF02508AFB -OldZipSha D46633A81B772F00CEDB3ED94DE03A61C76BF61B1513CBCD350230E4A3A49167 }
  "update201" { ./ci/win-update.ps1 -OldOnly -OldTag v0.2.201 -OldSha E2E79B8F231B240853EA4E533CE8C42808A184993549783AD14581231997EAD8 -OldZipSha 883A41EF4E25A2E24D0A364F586F948D93A240AC53517202B053536D92826E08 }
  "update220" { ./ci/win-update.ps1 -OldOnly -OldTag v0.2.220 -OldSha 174AD241E8D769506D73B9CD5F47D3D9D549E8FB50E08679CB9EFB90A51F8171 -OldZipSha 7D481960126C39513492CB43993D3B438256465BC2DCF34BFCBC52251D008F79 }
  "ui"        { ./ci/win-ui.ps1 -Dir $Dir }
  "reopen"    { ./ci/win-reopen.ps1 -Dir $Dir }
  "mp4"       { ./ci/win-mp4.ps1 -Dir $Dir }
  "ram"       { ./ci/win-ram.ps1 -Dir $Dir }
  "crash"     { ./ci/win-crash-hunt.ps1 -Dir $Dir -Times 20 }
  "bar"       { ./ci/win-bar.ps1 -Dir $Dir }
  "safety"    { ./ci/win-safety.ps1 -Dir $Dir }
  "r2merge"   { ./ci/win-r2-merge.ps1 -Dir $Dir }
  "r2ui"      { ./ci/win-r2-ui.ps1 -Dir $Dir }
  "pdf"       { ./ci/win-pdf-zoom.ps1 -Dir $Dir }
  "news"      { ./ci/win-news.ps1 -Dir $Dir }
  "extapi"    { ./ci/win-ext-api.ps1 -Dir $Dir }
  "theme"     { ./ci/win-glass.ps1 -Dir $Dir; ./ci/win-theme.ps1 -Dir $Dir }
  "themeram"  { ./ci/win-ram.ps1 -Dir $Dir -Looks frost,calm,glass }
  "shots"     { ./ci/win-shots.ps1 -Dir $Dir }
  "english"   { ./ci/win-english.ps1 -Dir $Dir }
  "kiem3"     { ./ci/win-kiem3.ps1 -Dir $Dir }
  "dot6"      { ./ci/win-dot6.ps1 -Dir $Dir }
  "dot7"      { ./ci/win-dot7.ps1 -Dir $Dir }
  "dot8"      { ./ci/win-dot8.ps1 -Dir $Dir }
  "dot9"      { ./ci/win-dot9.ps1 -Dir $Dir }
  "dot10"     { ./ci/win-dot10.ps1 -Dir $Dir }
  "trace220"  { ./ci/win-trace220.ps1 -Dir $Dir }
  "switch"    { ./ci/win-switch.ps1 -Dir $Dir }
  "path"      { ./ci/win-path.ps1 -Dir $Dir }
  "tabclick"  { ./ci/win-tabclick.ps1 -Dir $Dir }
  "wake"      { ./ci/win-wake.ps1 -Dir $Dir }
  default     { throw "Không có nhóm bài thử $Group" }
}
$code = $LASTEXITCODE
} catch { Write-Host "Nhóm $Group dừng vì lỗi: $_"; $code = 1 }
if ($code) {
  if ($soft) {
    Write-Host "::warning::Nhóm $Group HỎNG (mã $code). Lượt dò lỗi nên không tính là hỏng; xem nhật ký của bước này."
    if ($env:GITHUB_STEP_SUMMARY) { "### Nhóm ${Group}: HỎNG (mã $code), lượt dò lỗi" | Out-File -Append -Encoding utf8 $env:GITHUB_STEP_SUMMARY }
    exit 0
  }
  exit $code
}
