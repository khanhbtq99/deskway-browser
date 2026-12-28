# Tự cập nhật trên Windows thật, với Deskway thật (Chromium thật), như người dùng.
# Hỏng một bài là chặn phát hành, vì mọi máy đã cài đều lấy bản này.
#
#  1. Bản 0.2.115 đang phát hành, để nguyên, tự lên bản mới (bộ cập nhật cũ): cài bằng bộ cài, và giải nén từ
#     file zip vào một thư mục thường có dấu cách và dấu tiếng Việt.
#  2. Bản dựng lại với phiên bản 0.0.1 (bộ cập nhật mới) tự lên bản mới, mạng đứt liên tục.
#  3. Mất điện giữa lúc thay file, rồi Windows chạy lệnh RunOnce.
#  4. File đã tải bị sửa trên đĩa.
#  5. Bản mới không nạp được Deskway.dll, và bản mới tắt ngang lúc mở: quay lại bản cũ.
#
# Cần: dist/Deskway (bản mới, đã đóng gói), dist/Deskway-Setup.exe, DESKWAY_UPDATE_KEY, PUBKEY, PUBKEY_SPARE.
param([string]$Dist = "dist", [string]$OldTag = "v0.2.115", [string]$OldSha = "", [string]$OldZipSha = "", [switch]$OldOnly)
# -OldOnly: chỉ chạy bài 1 (từ bản đã phát hành $OldTag), để thử thêm một bản cũ khác mà không chạy lại bài 2 đến 5.
$ErrorActionPreference = "Stop"
$ver = $env:DESKWAY_BUILD_VERSION
$root = (Resolve-Path $Dist).Path
$work = Join-Path $env:RUNNER_TEMP "dw-upd"; New-Item -ItemType Directory -Force $work | Out-Null
$feedUrl = "http://127.0.0.1:8765"
$app = Join-Path $env:LOCALAPPDATA "Programs\Deskway"
$runOnce = "HKCU:\Software\Microsoft\Windows\CurrentVersion\RunOnce"
$script:srv = $null
$script:failed = 0

function Say($m) { Write-Host "CẬP-NHẬT $m" }
function Stop-Dw { Get-Process Deskway, deskway-update -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 800 }
function Stop-Srv { if ($script:srv) { Stop-Process -Id $script:srv.Id -Force -ErrorAction SilentlyContinue; $script:srv = $null } }
function Start-Srv($dir, [switch]$Cut) {
  Stop-Srv
  $a = @((Join-Path $PSScriptRoot "update-server.py"), $dir, "8765", (Join-Path $work "server.log")); if ($Cut) { $a += "--cut" }
  Remove-Item (Join-Path $work "server.log") -ErrorAction SilentlyContinue
  $script:srv = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList $a
  for ($i = 0; $i -lt 40; $i++) { try { Invoke-WebRequest "$feedUrl/manifest.json" -UseBasicParsing -TimeoutSec 2 | Out-Null; return } catch { Start-Sleep -Milliseconds 250 } }
  throw "Máy chủ thử không chạy"
}
# Ký một thư mục thành nguồn cập nhật ở máy chủ thử. Khoá bí mật chỉ có trong tiến trình ký.
function New-Feed($src, $dst) {
  Remove-Item "$src/manifest.json*" -ErrorAction SilentlyContinue
  $env:DESKWAY_UPDATE_KEY = $key
  try { Start-Process -Wait -NoNewWindow -FilePath (Join-Path $root "Deskway/Deskway.exe") -ArgumentList @("--update-sign", "`"$src`"", $ver, "thu", $feedUrl, "`"$((Resolve-Path installer/removed-files.txt).Path)`"") }
  finally { $env:DESKWAY_UPDATE_KEY = "" }
  if (-not (Test-Path "$src/manifest.json.sig")) { throw "Không ký được nguồn thử" }
  New-Item -ItemType Directory -Force $dst | Out-Null
  Get-ChildItem $src -Recurse -File | ForEach-Object {
    $rel = $_.FullName.Substring($src.Length + 1).Replace('\', '/')
    Copy-Item $_.FullName (Join-Path $dst $rel.Replace('/', '--'))
  }
}
function Copy-Dir($from, $to) { Remove-Item -Recurse -Force $to -ErrorAction SilentlyContinue; robocopy $from $to /E /NFL /NDL /NJH /NJS /NP | Out-Null; $global:LASTEXITCODE = 0 }
function App-Version($dir) {
  $f = Join-Path $dir "deskway-version.txt"; Remove-Item $f -ErrorAction SilentlyContinue
  Start-Process -Wait -WorkingDirectory $dir -FilePath (Join-Path $dir "Deskway.exe") -ArgumentList "--version"
  $v = Get-Content $f -ErrorAction SilentlyContinue
  Remove-Item $f, (Join-Path $dir "deskway-build.json") -ErrorAction SilentlyContinue
  $v
}
# Mã băm mọi file trong thư mục cài (trừ .update và file của trình gỡ cài đặt).
function Snap($dir) {
  $h = @{}
  Get-ChildItem $dir -Recurse -File -Force | Where-Object { $_.FullName -notmatch '\\\.update\\|\\unins\d+\.|\.old-' } | ForEach-Object { $h[$_.FullName.Substring($dir.Length + 1).ToLower()] = (Get-FileHash $_.FullName).Hash }
  $h
}
function Same($a, $b, $what) {
  $d = @(@($a.Keys) + @($b.Keys) | Sort-Object -Unique | Where-Object { $a[$_] -ne $b[$_] })
  if ($d.Count) { throw "$($what): $($d.Count) file khác, ví dụ $(($d | Select-Object -First 5) -join ', ')" }
}
# Mở Deskway như người dùng, ở chế độ thử (tự kiểm tra bản mới, có thì tự bấm Khởi động lại).
function Open-App($dir, $log) {
  New-Item -ItemType Directory -Force $log | Out-Null
  $env:DESKWAY_UPDATE_SELFTEST = $log
  Start-Process -PassThru -WorkingDirectory $dir -FilePath (Join-Path $dir "Deskway.exe") -RedirectStandardError (Join-Path $log "stderr-$(Get-Random).txt")
}
function Wait-File($f, $sec) { for ($i = 0; $i -lt $sec * 2 -and -not (Test-Path $f); $i++) { Start-Sleep -Milliseconds 500 }; Test-Path $f }
function Wait-Idle($sec) { for ($i = 0; $i -lt $sec * 2; $i++) { if (-not (Get-Process Deskway, deskway-update -ErrorAction SilentlyContinue)) { return $true }; Start-Sleep -Milliseconds 500 }; $false }
# Mở bản đã phát hành (không sửa được nữa) và đợi nó tự lên bản mới. Bản đó có lỗi tự tắt lúc mở (thỉnh thoảng);
# nếu nó tắt trước khi kịp kiểm tra bản mới thì mở lại như người dùng, tối đa 3 lần, và ghi rõ là đã phải mở lại.
# Bản mới đã chạy mà không báo gì, hay bản cũ còn sống mà kẹt, thì vẫn là hỏng.
function Update-Released($dir) {
  $oldCheck = Join-Path $script:log "check-$($OldTag.TrimStart('v')).json"
  $newCheck = Join-Path $script:log "check-$ver.json"
  for ($n = 1; $n -le 3; $n++) {
    $p = Open-App $dir $script:log; $null = $p.Handle  # giữ handle để còn đọc được mã thoát
    $t = [Diagnostics.Stopwatch]::StartNew(); $died = $false
    while ($t.Elapsed.TotalSeconds -lt 180) {
      if (Test-Path $newCheck) { if ($n -gt 1) { Say "LƯU Ý: phải mở $OldTag $n lần mới cập nhật được" }; return }
      if ($p.HasExited -and -not (Test-Path $oldCheck)) { $died = $true; break }
      Start-Sleep -Milliseconds 500
    }
    if (-not $died) { break }
    $code = if ($null -eq $p.ExitCode) { "?" } else { "0x{0:X8}" -f $p.ExitCode }
    Say "LƯU Ý: $OldTag tự tắt sau $([int]$t.Elapsed.TotalSeconds) giây (mã $code), trước khi kiểm tra bản mới"
    Get-WinEvent -FilterHashtable @{ LogName = "Application"; Id = 1000 } -MaxEvents 1 -ErrorAction SilentlyContinue | ForEach-Object { Write-Host (($_.Message -split "`n" | Select-Object -First 9) -join " | ") }
    Stop-Dw
  }
  $alive = @(Get-Process Deskway -ErrorAction SilentlyContinue).Count
  $file = "$dir\Deskway.dll"; $same = (Test-Path $file) -and (Get-FileHash $file).Hash -eq $new["deskway.dll"]
  throw "bản mới không tự mở lại sau khi cập nhật (bản cũ đã kiểm tra xong: $(Test-Path $oldCheck); Deskway.dll đã là bản mới: $same; tiến trình Deskway còn sống: $alive)"
}
function Show-Logs($dir, $log) {
  foreach ($f in @(Get-ChildItem $log -File -ErrorAction SilentlyContinue) + @(Get-Item "$dir\.update\update.log", "$dir\.update\journal.json", "$dir\.update\failed.json", "$prof\deskway.log", "$work\server.log" -ErrorAction SilentlyContinue)) { Write-Host "--- $($f.Name)"; Get-Content $f.FullName -Tail 25 | Write-Host }
}
function Case($name, [scriptblock]$body) {
  $t = [Diagnostics.Stopwatch]::StartNew()
  $script:prof = Join-Path $work "prof-$(Get-Random)"; $env:DESKWAY_PROFILE = $script:prof; New-Item -ItemType Directory -Force $script:prof | Out-Null
  $script:log = Join-Path $work "log-$(Get-Random)"; New-Item -ItemType Directory -Force $script:log | Out-Null
  try { & $body; Say "ĐẠT: $name ($([int]$t.Elapsed.TotalSeconds) giây)" }
  catch { $script:failed++; Say "HỎNG: $($name): $_"; Show-Logs $script:dir $script:log }
  finally {
    Stop-Dw
    foreach ($v in "DESKWAY_UPDATE_SELFTEST", "DESKWAY_UPDATE_CUT_AT", "DESKWAY_SELFTEST_CRASH_VERSION") { Remove-Item "Env:$v" -ErrorAction SilentlyContinue }
    if (Get-ItemProperty $runOnce -Name "!DeskwayRecover" -ErrorAction SilentlyContinue) { Remove-ItemProperty $runOnce -Name "!DeskwayRecover" }
  }
}
function Assert($ok, $m) { if (-not $ok) { throw $m } }
# Bản đang cài phải khớp từng file với bản kê đã ký, và không còn lần cập nhật dở.
function Assert-Installed($dir) {
  $o = Join-Path $script:log "verify.json"
  Start-Process -Wait -FilePath "$dir\deskway-update.exe" -ArgumentList "verify", "`"$o`""
  $r = Get-Content $o -Raw; $j = $r | ConvertFrom-Json
  Assert ($j.version -eq $ver -and @($j.bad).Count -eq 0 -and -not $j.pending) "thư mục cài không khớp bản kê: $r"
}

Remove-Item Env:DESKWAY_SELFTEST, Env:DESKWAY_SELFTEST_URLS, Env:DESKWAY_SELFTEST_WAIT, Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue
$key = $env:DESKWAY_UPDATE_KEY; $env:DESKWAY_UPDATE_KEY = ""
if (-not $key) { throw "Không có khoá ký để thử" }

# Nguồn 1: bản mới đúng như sẽ phát hành. Nguồn 2: cũng bản đó nhưng Deskway.dll hỏng (chữ ký vẫn đúng).
$src = Join-Path $work "src"; Copy-Dir (Join-Path $root "Deskway") $src; New-Feed $src (Join-Path $work "feed")
$new = Snap $src; $new.Remove("manifest.json"); $new.Remove("manifest.json.sig")
$srcBad = Join-Path $work "src-bad"; Copy-Dir (Join-Path $root "Deskway") $srcBad
$dll = [IO.File]::ReadAllBytes("$srcBad\Deskway.dll"); [Array]::Clear($dll, 4096, $dll.Length - 4096); [IO.File]::WriteAllBytes("$srcBad\Deskway.dll", $dll)
New-Feed $srcBad (Join-Path $work "feed-bad")

# ---------- 1. Từ bản đang phát hành ----------
$dir = $app
Case "từ $OldTag thật lên $ver" {
  $setup = Join-Path $work "old-setup.exe"
  Invoke-WebRequest "https://github.com/khanhbtq99/deskway-releases/releases/download/$OldTag/Deskway-Setup.exe" -OutFile $setup
  $h = (Get-FileHash $setup).Hash
  Assert (-not $OldSha -or $h -eq $OldSha) "Deskway-Setup.exe $OldTag khác mã băm đã ghim: $h"
  Start-Process -Wait -FilePath $setup -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"
  Say "đã cài: $(App-Version $app), $((Get-ChildItem "$app\locales").Count) file ngôn ngữ"
  # Bản cũ chỉ cho đổi địa chỉ qua settings.json; khoá ký vẫn là khoá thật.
  [IO.File]::WriteAllText("$prof\settings.json", "{`"update_url`":`"$feedUrl`"}")
  Start-Srv (Join-Path $work "feed")
  Update-Released $app
  Assert (Wait-Idle 40) "Deskway không tắt sau bài thử"
  $v = App-Version $app; Assert ($v -eq $ver) "file chạy đang là $v"
  # Lần kiểm tra đầu của bản mới xoá file thừa mà bộ cập nhật cũ không biết xoá.
  Same (Snap $app) $new "sau khi lên từ $OldTag"
  Assert-Installed $app
  $u = Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{8F3C9B2E-6D41-4A57-9E0C-DE5C0A7B2D11}_is1"
  Assert ($u.DisplayVersion -eq $ver) "mục gỡ cài đặt còn báo $($u.DisplayVersion)"
}

# Người dùng giải nén file zip ở chỗ bất kỳ, không qua bộ cài.
$dir = Join-Path $work "Ứng dụng của tôi\Trình duyệt mới\Deskway"
Case "từ $OldTag giải nén từ zip, đường dẫn có dấu cách, lên $ver" {
  $zip = Join-Path $work "old.zip"
  Invoke-WebRequest "https://github.com/khanhbtq99/deskway-releases/releases/download/$OldTag/Deskway-windows-x64.zip" -OutFile $zip
  $h = (Get-FileHash $zip).Hash
  Assert (-not $OldZipSha -or $h -eq $OldZipSha) "file zip $OldTag khác mã băm đã ghim: $h"
  Expand-Archive $zip -DestinationPath (Split-Path $dir) -Force
  Assert (Test-Path "$dir\Deskway.exe") "zip không có Deskway\Deskway.exe"
  Say "đã giải nén: $(App-Version $dir)"
  [IO.File]::WriteAllText("$prof\settings.json", "{`"update_url`":`"$feedUrl`"}")
  Start-Srv (Join-Path $work "feed")
  Update-Released $dir
  Assert (Wait-Idle 40) "Deskway không tắt sau bài thử"
  $v = App-Version $dir; Assert ($v -eq $ver) "file chạy đang là $v"
  Same (Snap $dir) $new "sau khi lên từ zip $OldTag"
  Assert-Installed $dir
}

if ($OldOnly) {
  Stop-Srv; $env:DESKWAY_PROFILE = ""
  if ($script:failed -gt 0) { Write-Host "::error::Tự cập nhật từ $OldTag hỏng $($script:failed) bài thử"; exit 1 }
  Say "mọi bài từ $OldTag đạt"; exit 0
}

# ---------- Bản cũ dùng bộ cập nhật mới: dựng lại với phiên bản 0.0.1 ----------
# Job windows đã dựng sẵn bản 0.0.1 vào dist/base001 (ci/win-build-base.ps1). Không có thì dựng ở đây.
$pre = Join-Path $root "base001"
if (-not (Test-Path "$pre/deskway-update.exe")) {
  ./ci/win-build-base.ps1 -Out $pre -FeedUrl $feedUrl
  if (-not (Test-Path "$pre/deskway-update.exe")) { throw "Không dựng được bản 0.0.1" }
}
$base = Join-Path $work "base"; Copy-Dir (Join-Path $root "Deskway") $base
Remove-Item "$base/manifest.json*" -ErrorAction SilentlyContinue
if (Test-Path "$pre/Deskway.dll") { Copy-Item -Force "$pre/Deskway.dll" "$base/Deskway.dll" }
Copy-Item -Force "$pre/deskway-update.exe" "$base/deskway-update.exe"
Set-Content "$base/locales/am.pak" "file ban cu"      # có trong removed-files.txt: phải bị xoá
Set-Content "$base/cua-toi.txt" "nguoi dung dat vao"  # không có trong bản kê nào: phải còn
$old = Snap $base
$after = $new.Clone(); $after["cua-toi.txt"] = $old["cua-toi.txt"]
# Mọi bài sau cũng chạy trong đường dẫn có dấu cách và dấu tiếng Việt.
$dir = Join-Path $work "Thư mục của tôi\Deskway thử"
function Fresh { Stop-Dw; Copy-Dir $base $dir }

# ---------- 2. Cập nhật thường, mạng đứt liên tục ----------
Case "từ bản có bộ cập nhật mới, mạng đứt giữa chừng" {
  Fresh; Start-Srv (Join-Path $work "feed") -Cut
  Assert ((App-Version $dir) -eq "0.0.1") "bản nền không phải 0.0.1"
  Open-App $dir $log | Out-Null
  Assert (Wait-File "$log\check-$ver.json" 240) "bản mới không tự mở lại"
  Assert (Wait-Idle 40) "Deskway không tắt sau bài thử"
  Same (Snap $dir) $after "sau cập nhật"
  Assert-Installed $dir
  $s = Get-Content (Join-Path $work "server.log"); $resumed = @($s | Where-Object { $_ -match "from=[1-9]" })
  Assert ($resumed.Count -gt 0) "không có lần tải tiếp nào: $($s -join ' | ')"
  Assert (-not (Get-ItemProperty $runOnce -Name "!DeskwayRecover" -ErrorAction SilentlyContinue)) "mục RunOnce chưa được xoá"
  Assert (-not (Test-Path "$dir\.update\backup")) "chưa dọn bản cũ"
  Say "tải tiếp $($resumed.Count) lần"
}

# Bản nền đã tải xong và chờ cài: dùng cho các bài sau, khỏi tải lại. Chạy bản 0.0.1 rồi tắt nó trước khi nó cài.
$ready = Join-Path $work "ready"
Case "tải xong và chờ cài" {
  Fresh; Start-Srv (Join-Path $work "feed")
  # Cắt ngay trước bước đầu tiên: bản mới đã tải đủ mà chưa đụng file nào.
  $env:DESKWAY_UPDATE_CUT_AT = "1"
  Open-App $dir $log | Out-Null
  Assert (Wait-File "$dir\.update\ready.json" 120) "không tải xong"
  Assert (Wait-Idle 60) "Deskway không tắt"
  Assert (-not (Test-Path "$dir\.update\journal.json")) "đã bắt đầu thay file"
  Same (Snap $dir) $old "trước khi cài"
  Copy-Dir $dir $ready
}

function Helper($cmd, [switch]$Restart) {
  New-Item -ItemType Directory -Force "$dir\.update\helper" | Out-Null
  Copy-Item -Force "$ready\deskway-update.exe" "$dir\.update\helper\deskway-update.exe"
  $a = @($cmd, "--exe", "Deskway.exe"); if ($Restart) { $a += "--restart" }
  (Start-Process -PassThru -Wait -FilePath "$dir\.update\helper\deskway-update.exe" -ArgumentList $a).ExitCode
}
function From-Ready { Stop-Dw; Copy-Dir $ready $dir; Remove-Item "$dir\.update\*lock*" -Force -ErrorAction SilentlyContinue }

# ---------- 3. Mất điện ----------
Case "mất điện giữa lúc thay file, Windows tự sửa khi đăng nhập" {
  $env:DESKWAY_UPDATE_SELFTEST = $log
  $done = @()
  for ($k = 2; $k -lt 60; $k++) {
    From-Ready
    $env:DESKWAY_UPDATE_CUT_AT = "$k"; $code = Helper "apply"; Remove-Item Env:DESKWAY_UPDATE_CUT_AT
    if ($code -ne 86) { break }
    if ((Get-Content "$dir\.update\journal.json" -Raw | ConvertFrom-Json).phase -eq "trial") { Same (Snap $dir) $after "bước $k, đã thay xong"; $done += $k; continue }
    # Đúng lệnh mà Windows sẽ chạy ở lần đăng nhập kế tiếp.
    $cmd = (Get-ItemProperty $runOnce -Name "!DeskwayRecover" -ErrorAction SilentlyContinue)."!DeskwayRecover"
    Assert $cmd "bước $($k): không có mục RunOnce để tự sửa"
    Assert ($cmd.Length -le 260) "lệnh RunOnce dài $($cmd.Length) ký tự, Windows chỉ nhận 260"
    Start-Process -Wait -FilePath cmd.exe -ArgumentList "/s", "/c", "`"$cmd`"" -WindowStyle Hidden
    Same (Snap $dir) $old "bước $k, sau khi sửa"
    Assert (-not (Test-Path "$dir\.update\journal.json")) "bước $($k): còn nhật ký"
    $done += $k
  }
  Assert ($done.Count -ge 6) "chỉ cắt được $($done.Count) bước"
  Assert ($code -eq 0) "lần không bị cắt cũng lỗi ($code)"
  Say "đã cắt ở $($done.Count) bước: $($done -join ', ')"
}
Case "mất điện giữa chừng, người dùng mở lại Deskway" {
  From-Ready; Start-Srv (Join-Path $work "feed")
  $env:DESKWAY_UPDATE_SELFTEST = $log
  # Bước 4: Deskway.dll đã là bản mới, các file sau chưa thay. Deskway vẫn mở được và phải tự thấy là đang dở.
  $env:DESKWAY_UPDATE_CUT_AT = "4"; $code = Helper "apply"; Remove-Item Env:DESKWAY_UPDATE_CUT_AT
  Assert ($code -eq 86) "không cắt được ($code)"
  if ((Test-Path "$dir\Deskway.exe") -and (Test-Path "$dir\Deskway.dll")) {
    Open-App $dir $log | Out-Null
    Assert (Wait-File "$log\check-$ver.json" 240) "không tự sửa rồi cập nhật lại được"
    Assert (Wait-Idle 40) "Deskway không tắt"
    Same (Snap $dir) $after "sau khi tự sửa và cập nhật lại"
  } else {
    $c = (Get-ItemProperty $runOnce -Name "!DeskwayRecover")."!DeskwayRecover"
    Start-Process -Wait -FilePath cmd.exe -ArgumentList "/s", "/c", "`"$c`"" -WindowStyle Hidden
    Same (Snap $dir) $old "sau khi sửa bằng RunOnce"
    Say "ở bước này thiếu file chạy nên thử bằng RunOnce"
  }
}

# ---------- 4. File đã tải bị sửa ----------
Case "file đã tải bị sửa trên đĩa" {
  From-Ready
  $f = "$dir\.update\staging\$ver\files\Deskway.dll"; Assert (Test-Path $f) "không có Deskway.dll trong bản tải"
  $b = [IO.File]::ReadAllBytes($f); $b[$b.Length - 1] = $b[$b.Length - 1] -bxor 1; [IO.File]::WriteAllBytes($f, $b)
  Helper "apply" | Out-Null
  Same (Snap $dir) $old "sau khi từ chối"
  Assert ((Get-Content "$dir\.update\update.log" -Raw) -match "Deskway.dll") "không ghi lý do từ chối"
  From-Ready
  $m = "$dir\.update\staging\$ver\manifest.json"; [IO.File]::WriteAllText($m, [IO.File]::ReadAllText($m).Replace('"notes": "thu"', '"notes": "tha"'))
  Helper "apply" | Out-Null
  Same (Snap $dir) $old "sau khi từ chối bản kê bị sửa"
}

# ---------- 5. Bản mới không chạy ----------
Case "bản mới tắt ngang lúc mở: quay lại bản cũ" {
  From-Ready; Start-Srv (Join-Path $work "feed")
  $env:DESKWAY_SELFTEST_CRASH_VERSION = $ver; $env:DESKWAY_UPDATE_SELFTEST = $log
  Helper "apply" -Restart | Out-Null
  Assert (Wait-File "$log\check-0.0.1.json" 90) "bản cũ không tự mở lại"
  Assert (Wait-Idle 40) "Deskway không tắt"
  $c = Get-Content "$log\check-0.0.1.json" -Raw
  Assert (($c | ConvertFrom-Json).status -eq "held") "bản cũ không nhớ bản hỏng: $c"
  Same (Snap $dir) $old "sau khi quay lại"
}
Case "bản mới có Deskway.dll hỏng: quay lại bản cũ" {
  Fresh; Start-Srv (Join-Path $work "feed-bad")
  Open-App $dir $log | Out-Null
  Assert (Wait-File "$log\check-0.0.1.json" 120) "bản cũ không kiểm tra được"
  # Lần đầu ghi "ready"; sau khi quay lại, bản cũ mở lên ghi "held".
  $c = ""; for ($i = 0; $i -lt 300; $i++) { $c = Get-Content "$log\check-0.0.1.json" -Raw -ErrorAction SilentlyContinue; if ($c -match '"held"') { break }; Start-Sleep -Milliseconds 500 }
  Assert ($c -match '"held"') "bản cũ không mở lại hoặc không nhớ bản hỏng: $c"
  Assert (Wait-Idle 40) "Deskway không tắt"
  Same (Snap $dir) $old "sau khi quay lại"
  Assert ((App-Version $dir) -eq "0.0.1") "không về bản 0.0.1"
}

Stop-Srv
$env:DESKWAY_PROFILE = ""
$env:DESKWAY_UPDATE_KEY = $key
if ($script:failed -gt 0) { Write-Host "::error::Tự cập nhật hỏng $($script:failed) bài thử"; exit 1 }
Say "mọi bài đạt"
exit 0
