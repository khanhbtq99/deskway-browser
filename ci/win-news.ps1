# Chỉ ở nhánh thử, không chặn: báo Việt Nam có còn khoảng trống quảng cáo không (toàn khung và chia đôi).
# Chạy hai lần: lần "truoc" tắt phần thu gọn quảng cáo mới (DESKWAY_COSM_OFF), lần "sau" bật.
param([string]$Dir = "dist/Deskway")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class N {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
"@
[N]::SetProcessDPIAware() | Out-Null
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$sites = @("https://vnexpress.net/", "https://dantri.com.vn/", "https://tuoitre.vn/", "https://thanhnien.vn/", "https://vietnamnet.vn/", "https://cafef.vn/", "https://znews.vn/", "https://www.24h.com.vn/")
$abJs = '(function(){var t=document.body?document.body.innerText:'''';var re=/((t\u1eaft|b\u1ecf|v\u00f4 hi\u1ec7u)[^\n]{0,40}(ad ?block|ch\u1eb7n qu\u1ea3ng c\u00e1o))|(disable[^\n]{0,20}ad ?block)|(ad ?block[^\n]{0,20}(detected|enabled))/i;var m=re.exec(t);var box='''';if(m){var all=document.querySelectorAll(''div,section,aside'');for(var i=all.length-1;i>=0;i--){var e=all[i];var cs=getComputedStyle(e);if((cs.position===''fixed''||cs.position===''absolute'')&&e.innerText&&re.test(e.innerText)){box=(e.id?''#''+e.id:'''')+''.''+String(e.className).trim().split(/\s+/).join(''.'');}}}document.title=''DWAB ''+(m?''HIT ''+box:''OK'')+'' adblock=''+(typeof window.adblock===''undefined''?''u'':String(window.adblock));})();'
function Shot($out, $name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $codec = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
  $ep = New-Object System.Drawing.Imaging.EncoderParameters 1
  $ep.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality), 70L
  $f = Join-Path $out $name; $bmp.Save($f, $codec, $ep); $g.Dispose(); $bmp.Dispose()
  "BEGIN-IMAGE $name"; [Convert]::ToBase64String([IO.File]::ReadAllBytes($f)); "END-IMAGE"
}
foreach ($pass in @("sau", "truoc")) {
  $out = Join-Path $env:RUNNER_TEMP "news-$pass"; New-Item -ItemType Directory -Force $out | Out-Null
  $env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "news-profile-$pass"
  $env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_WAIT = "1200"
  $env:DESKWAY_SELFTEST_URLS = $sites -join " "
  if ($pass -eq "truoc") { $env:DESKWAY_COSM_OFF = "1" } else { Remove-Item Env:DESKWAY_COSM_OFF -ErrorAction SilentlyContinue }
  $p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr.txt")
  Start-Sleep 30
  $p.Refresh(); $h = $p.MainWindowHandle
  [N]::ShowWindow($h, 3) | Out-Null; [N]::SetForegroundWindow($h) | Out-Null; Start-Sleep 2
  function Cmd($line) { Add-Content -Path (Join-Path $out "cmds.jsonl") -Value $line -Encoding utf8; Start-Sleep -Milliseconds 900 }
  function Probe { Remove-Item (Join-Path $out "state.json") -ErrorAction SilentlyContinue; Cmd "probe"; Start-Sleep 1; Get-Content (Join-Path $out "state.json") -Raw -Encoding utf8 | ConvertFrom-Json }
  $st = Probe
  $tabs = @(); foreach ($it in $st.space.items) { if ($it.kind -eq "tab") { $tabs += $it.tab } }
  $i = 0
  foreach ($t in $tabs) {
    if (-not ($t.url -like "http*")) { continue }
    $i++
    Cmd ('{"cmd":"activate","tab":' + $t.id + '}'); Start-Sleep 7
    $s2 = Probe; $tt = ($s2.space.items | Where-Object { $_.kind -eq "tab" -and $_.tab.id -eq $t.id }).tab
    "BÁO $pass $($t.url) đang tải=$($tt.loading) chặn=$($s2.adblock.page)"
    # Trang có hộp đòi tắt chặn quảng cáo đang hiện không (chữ thấy được trên trang, không tính khung ẩn).
    Cmd ('page:' + $abJs); Start-Sleep 2
    $s3 = Probe; $t3 = ($s3.space.items | Where-Object { $_.kind -eq "tab" -and $_.tab.id -eq $t.id }).tab
    "BÁO-AB $pass $($t.url) $($t3.title)"
    $host_ = ([uri]$t.url).Host -replace '^www\.', '' -replace '\..*$', ''
    Shot $out "bao-$pass-$i-$host_.jpg"
  }
  if ($pass -eq "sau") {
    # Chia đôi hai trang báo, như ảnh Khánh nhận xét.
    $ids = @($tabs | Where-Object { $_.url -like "http*" } | ForEach-Object { $_.id })
    for ($k = 0; $k + 1 -lt $ids.Count -and $k -lt 4; $k += 2) {
      Cmd ('{"cmd":"activate","tab":' + $ids[$k] + '}'); Start-Sleep 1
      Cmd ('{"cmd":"split","tab":' + $ids[$k + 1] + '}'); Start-Sleep 7
      Shot $out "bao-chia-$k.jpg"
      Cmd '{"cmd":"unsplit"}'; Start-Sleep 1
    }
  }
  Stop-Process -Id $p.Id -ErrorAction SilentlyContinue; Start-Sleep 2
  Get-Content (Join-Path $out "stderr.txt") -ErrorAction SilentlyContinue | Select-String "deskway-scriptlet" | Select-Object -First 10 | ForEach-Object { "  $pass $_" }
  Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force
}
Remove-Item Env:DESKWAY_COSM_OFF -ErrorAction SilentlyContinue
exit 0
