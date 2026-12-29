# Đo đánh thức tab ngủ (chỉ để đo, không chặn phát hành): thời gian từng bước trong Deskway, và cái người dùng
# thấy trên màn hình sau khi bấm (bao lâu thì hình đứng yên). Máy thử không có GPU: số vẽ hình chậm hơn máy thật.
param([string]$Dir = "dist/Deskway")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class S {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
"@
[S]::SetProcessDPIAware() | Out-Null
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$tmp = Join-Path $env:RUNNER_TEMP "wake-test"; New-Item -ItemType Directory -Force $tmp | Out-Null
$out = Join-Path $tmp "run"; New-Item -ItemType Directory -Force $out | Out-Null
Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue
$env:DESKWAY_PROFILE = Join-Path $tmp "profile"
$env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_WAIT = "2000"
$env:DESKWAY_SELFTEST_URLS = "https://vnexpress.net/ https://dantri.com.vn/ https://www.youtube.com/ https://vi.wikipedia.org/wiki/Vi%E1%BB%87t_Nam https://github.com/"
$p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr.txt")
function Cmd($line) { Add-Content -Path (Join-Path $out "cmds.jsonl") -Value $line -Encoding utf8; Start-Sleep -Milliseconds 300 }
function Probe {
  $f = Join-Path $out "state.json"; Remove-Item $f -ErrorAction SilentlyContinue; Cmd "probe"
  for ($i = 0; $i -lt 40 -and -not (Test-Path $f); $i++) { Start-Sleep -Milliseconds 100 }
  Start-Sleep -Milliseconds 100; Get-Content $f -Raw -Encoding utf8 -ErrorAction SilentlyContinue | ConvertFrom-Json
}
function Front { $p.Refresh(); $h = $p.MainWindowHandle; [S]::ShowWindowAsync($h, 3) | Out-Null; [S]::SetForegroundWindow($h) | Out-Null; Start-Sleep -Milliseconds 300 }
function Tabs($st) { $a = @(); foreach ($it in $st.space.items) { if ($it.kind -eq "tab") { $a += $it.tab } else { $a += $it.tabs } }; $a }
# Ảnh nhỏ của vùng trang: dấu vân tay để biết hình còn đổi hay đã đứng yên, và tỉ lệ điểm gần trắng.
function Frame($r) {
  $bmp = New-Object System.Drawing.Bitmap ([int]$r[2]), ([int]$r[3])
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen([int]$r[0], [int]$r[1], 0, 0, $bmp.Size)
  $small = New-Object System.Drawing.Bitmap $bmp, 48, 32; $sum = 0; $white = 0; $sig = New-Object System.Text.StringBuilder
  for ($y = 0; $y -lt 32; $y += 2) { for ($x = 0; $x -lt 48; $x += 2) { $c = $small.GetPixel($x, $y); $v = [int](($c.R + $c.G + $c.B) / 3); if ($v -gt 245) { $white++ }; [void]$sig.Append([char](65 + [int]($v / 16))) } }
  $g.Dispose(); $bmp.Dispose(); $small.Dispose()
  return @{ sig = $sig.ToString(); white = [math]::Round($white / 384.0, 2) }
}
function Shot($name, $r) {
  $bmp = New-Object System.Drawing.Bitmap ([int]$r[2]), ([int]$r[3])
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen([int]$r[0], [int]$r[1], 0, 0, $bmp.Size)
  $f = Join-Path $tmp $name; $bmp.Save($f, [System.Drawing.Imaging.ImageFormat]::Jpeg); $g.Dispose(); $bmp.Dispose()
  Write-Host "BEGIN-IMAGE $name"; Write-Host ([Convert]::ToBase64String([IO.File]::ReadAllBytes($f))); Write-Host "END-IMAGE"
}
# Đổi sang tab rồi theo dõi màn hình 4 giây: lúc hình đổi lần cuối, có lúc nào gần trắng hết không.
function Watch($tab, $label, $shots) {
  $st = Probe; $r = $st.active_view
  $sw = [Diagnostics.Stopwatch]::StartNew()
  Add-Content -Path (Join-Path $out "cmds.jsonl") -Value ('{"cmd":"activate","tab":' + $tab + '}') -Encoding utf8
  $prev = ""; $last = 0; $maxWhite = 0; $firstChange = -1; $n = 0
  while ($sw.ElapsedMilliseconds -lt 4000) {
    $fr = Frame $r; $t = $sw.ElapsedMilliseconds
    if ($prev -and $fr.sig -ne $prev) { $last = $t; if ($firstChange -lt 0) { $firstChange = $t } }
    if ($t -gt 150 -and $fr.white -gt $maxWhite) { $maxWhite = $fr.white }
    $prev = $fr.sig; $n++
    if ($shots -and $n -in 2, 4, 10) { Shot "danh-thuc-$label-$t-ms.jpg" $r }
  }
  return @{ first = $firstChange; settle = $last; white = $maxWhite; frames = $n }
}

Start-Sleep 30; Front
$st = Probe
$tabs = @(Tabs $st | Where-Object { $_.url -like "http*" } | ForEach-Object { $_.id })
Write-Host "ĐÁNH-THỨC tab trang thật: $($tabs -join ',')"
$res = @()
foreach ($round in 1, 2) {
  foreach ($t in $tabs) {
    # Tab khác làm tab đang xem, cho tab $t ngủ, đợi chắc chắn tiến trình đã đóng, rồi đánh thức.
    $other = $tabs | Where-Object { $_ -ne $t } | Select-Object -First 1
    Cmd ('{"cmd":"activate","tab":' + $other + '}'); Start-Sleep 2
    Cmd ('{"cmd":"sleep","tab":' + $t + '}'); Start-Sleep 3
    $w = Watch $t "ngu-$round-$t" ($round -eq 2 -and $t -in $tabs[1], $tabs[2])
    Start-Sleep 3
    $wm = @((Probe).wake_ms) | Where-Object { $_.tab -eq $t } | Select-Object -Last 1
    Write-Host ("ĐÁNH-THỨC-ĐO ngủ lượt $round tab $t | hình đổi lần đầu $($w.first) ms, đứng yên sau $($w.settle) ms, trắng nhiều nhất $($w.white) | trong Deskway: tạo trang $([math]::Round($wm.create_us / 1000.0, 1)) ms, bắt đầu tải $($wm.start_ms) ms, dựng xong DOM $($wm.dcl_ms) ms, tải xong $($wm.load_ms) ms | $($w.frames) ảnh")
    $res += [pscustomobject]@{ kind = "ngu"; settle = $w.settle; first = $w.first; white = $w.white; start = $wm.start_ms; dcl = $wm.dcl_ms; load = $wm.load_ms }
  }
}
# So sánh: tab còn thức.
foreach ($t in $tabs) {
  $other = $tabs | Where-Object { $_ -ne $t } | Select-Object -First 1
  Cmd ('{"cmd":"activate","tab":' + $other + '}'); Start-Sleep 2
  $w = Watch $t "thuc-$t" $false
  Write-Host "ĐÁNH-THỨC-ĐO thức tab $t | hình đổi lần đầu $($w.first) ms, đứng yên sau $($w.settle) ms, trắng nhiều nhất $($w.white)"
  $res += [pscustomobject]@{ kind = "thuc"; settle = $w.settle; first = $w.first; white = $w.white }
}
# Vị trí cuộn: cuộn xuống, cho ngủ, đánh thức, đọc lại.
$t = $tabs[3]; Cmd ('{"cmd":"activate","tab":' + $t + '}'); Start-Sleep 2
Cmd 'page:window.scrollTo(0,2500)'; Start-Sleep 1
Cmd 'page:document.title="Y:"+Math.round(scrollY)'; Start-Sleep 1
$before = (Tabs (Probe) | Where-Object { $_.id -eq $t }).title
Cmd ('{"cmd":"activate","tab":' + $tabs[0] + '}'); Start-Sleep 1; Cmd ('{"cmd":"sleep","tab":' + $t + '}'); Start-Sleep 3
Cmd ('{"cmd":"activate","tab":' + $t + '}'); Start-Sleep 8
Cmd 'page:document.title="Y:"+Math.round(scrollY)'; Start-Sleep 1
$after = (Tabs (Probe) | Where-Object { $_.id -eq $t }).title
Write-Host "ĐÁNH-THỨC-ĐO vị trí cuộn: trước khi ngủ '$before', sau khi đánh thức '$after'"
$show = @((Probe).show_us | Where-Object { $_ -ne $null })
if ($show.Count -gt 0) { $s = $show | Sort-Object; Write-Host "ĐÁNH-THỨC-ĐO đổi tab trong luồng giao diện (show_active): trung vị $([math]::Round($s[[int]($s.Count/2)]/1000.0,1)) ms, lớn nhất $([math]::Round($s[-1]/1000.0,1)) ms, $($s.Count) lần" }
function Med($xs) { $a = @($xs | Where-Object { $_ -ne $null } | Sort-Object); if (-not $a.Count) { return "-" }; $a[[int]($a.Count / 2)] }
$ngu = $res | Where-Object kind -eq "ngu"; $thuc = $res | Where-Object kind -eq "thuc"
Write-Host "ĐÁNH-THỨC tổng: tab ngủ, hình đứng yên sau (trung vị) $(Med ($ngu | % settle)) ms, tải xong $(Med ($ngu | % load)) ms, bắt đầu tải $(Med ($ngu | % start)) ms, trắng nhiều nhất $(Med ($ngu | % white)); tab thức, hình đứng yên sau $(Med ($thuc | % settle)) ms"
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep 1
$log = Get-Content (Join-Path $out "stderr.txt") -ErrorAction SilentlyContinue
Write-Host "ĐÁNH-THỨC-ĐO ảnh phủ: phủ $(@($log | Select-String 'deskway-cover\] phủ').Count) lần, gỡ $(@($log | Select-String 'deskway-cover\] gỡ').Count) lần"
exit 0
