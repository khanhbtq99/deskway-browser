# Cảnh báo trang lừa đảo và file tải về nguy hiểm, trên Windows thật. Chỉ dùng trang thử trên chính máy này
# (*.localhost), không mở trang xấu thật nào. Mỗi dòng "AN-TOÀN ... đạt/SAI" là một phép thử.
param([string]$Dir = "dist/Deskway")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class S {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, int d, UIntPtr e);
}
"@
[S]::SetProcessDPIAware() | Out-Null
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$tmp = Join-Path $env:RUNNER_TEMP "safety"; New-Item -ItemType Directory -Force $tmp | Out-Null
$port = 8791; $log = Join-Path $tmp "requests.txt"; "" | Set-Content $log
$server = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList @("ci/safety-server.py", $port, $log)
$ok = "http://trang.localhost:$port"; $bad = "http://xau.localhost:$port"
$dl = Join-Path $env:USERPROFILE "Downloads"
Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue
$script:sai = 0
. (Join-Path $PSScriptRoot "win-dumps.ps1"); Enable-DwDumps

function Start-Dw($name, $url, $listUrl) {
  Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
  $script:out = Join-Path $tmp $name; New-Item -ItemType Directory -Force $script:out | Out-Null
  $env:DESKWAY_PROFILE = Join-Path $tmp "profile-$name"
  $env:DESKWAY_SELFTEST = $script:out; $env:DESKWAY_SELFTEST_WAIT = "2000"; $env:DESKWAY_SELFTEST_URLS = $url
  if ($listUrl) { $env:DESKWAY_SAFETY_URL = $listUrl } else { Remove-Item Env:DESKWAY_SAFETY_URL -ErrorAction SilentlyContinue }
  $script:p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $script:out "stderr.txt")
}
function Cmd($line) { Add-Content -Path (Join-Path $script:out "cmds.jsonl") -Value $line -Encoding utf8; Start-Sleep -Milliseconds 700 }
function Probe {
  $f = Join-Path $script:out "state.json"; Remove-Item $f -ErrorAction SilentlyContinue; Cmd "probe"
  for ($i = 0; $i -lt 30 -and -not (Test-Path $f); $i++) { Start-Sleep -Milliseconds 200 }
  Start-Sleep -Milliseconds 150; Get-Content $f -Raw -Encoding utf8 -ErrorAction SilentlyContinue | ConvertFrom-Json
}
function Act($st) {
  $all = @($st.space.pinned); foreach ($it in $st.space.items) { if ($it.kind -eq "tab") { $all += $it.tab } else { $all += $it.tabs } }
  $all | Where-Object { $_.id -eq $st.active } | Select-Object -First 1
}
# Chờ tới khi điều kiện đúng (tối đa vài giây) rồi trả về trạng thái cuối.
function Until([scriptblock]$c, $n = 8) { for ($i = 0; $i -lt $n; $i++) { $st = Probe; if (& $c $st) { return $st } }; return $st }
function Check($name, $good, $more = "") { if (-not $good) { $script:sai++ }; "AN-TOÀN $name : $(if ($good) { 'đạt' } else { 'SAI' }) $more" }
function Sent($h) { @(Get-Content $log | Where-Object { $_ -like "$h *" }) }
function Open($u) { Cmd ('{"cmd":"new","url":"' + $u + '"}') }
function Shot($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $codec = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
  $ep = New-Object System.Drawing.Imaging.EncoderParameters 1
  $ep.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality), 85L
  $f = Join-Path $tmp $name; $bmp.Save($f, $codec, $ep); $g.Dispose(); $bmp.Dispose()
  "BEGIN-IMAGE $name"; [Convert]::ToBase64String([IO.File]::ReadAllBytes($f)); "END-IMAGE"
}
$warned = { param($s) (Act $s).title -like "Trang này*" }

# ---------- 1. Các đường vào trang xấu ----------
Start-Dw "chinh" "$ok/" "http://127.0.0.1:$port/list.txt"
for ($i = 0; $i -lt 60 -and -not (Test-Path (Join-Path $script:out "ready.json")); $i++) { Start-Sleep -Milliseconds 500 }
Start-Sleep 4
$script:p.Refresh(); $h = $script:p.MainWindowHandle; [S]::ShowWindow($h, 3) | Out-Null; [S]::SetForegroundWindow($h) | Out-Null
$st = Until { param($s) $s.safety.count -gt 0 } 20
Check "tải được danh sách" ($st.safety.count -eq 2 -and $st.safety.updated -gt 0) "($($st.safety.count) mục, lỗi '$($st.safety.error)')"

Open "$bad/thang"; $st = Until $warned; $t = Act $st
Check "mở thẳng: hiện cảnh báo" (& $warned $st) "tiêu đề '$($t.title)'"
Check "mở thẳng: thanh địa chỉ giữ địa chỉ trang bị chặn, có dấu nguy hiểm" ($t.url -eq "$bad/thang" -and $st.danger) $t.url
Start-Sleep 2; Shot "an-toan-1-trang-canh-bao.jpg"
Open "$ok/chuyen"; $st = Until $warned; Check "chuyển hướng tới trang xấu" ((& $warned $st) -and (Act $st).url -like "*sau-chuyen-huong") (Act $st).url
Open "http://con.phu.xau2.localhost:$port/"; $st = Until $warned; Check "tên miền con của trang xấu" (& $warned $st)
Open "$ok/khung"; Start-Sleep 3; $st = Probe; Check "khung con xấu trong trang thường: trang thường vẫn mở" ((Act $st).title -eq "co khung con") (Act $st).title
Open "http://vietcombank-xacthuc.localhost:$port/"; $st = Until $warned; Check "địa chỉ nhái ngân hàng" ((Act $st).title -like "*Vietcombank*") (Act $st).title
Start-Sleep 1; Shot "an-toan-2-gia-ngan-hang.jpg"
Open "$ok/a"; $st = Until { param($s) (Act $s).title -eq "TRANG trang.localhost" }; Check "trang thường mở bình thường, không có dấu nguy hiểm" ((Act $st).title -eq "TRANG trang.localhost" -and -not $st.danger)

# Từ trang thường bấm liên kết sang trang xấu, rồi Quay lại bằng chuột thật vào nút.
Cmd "page:location.href='$bad/bam'"; $st = Until $warned; Check "bấm liên kết trong trang" (& $warned $st)
Cmd "page:(()=>{const r=document.getElementById('back').getBoundingClientRect();document.title='VT '+Math.round(r.x+r.width/2)*devicePixelRatio+' '+Math.round(r.y+r.height/2)*devicePixelRatio})()"
$st = Until { param($s) (Act $s).title -like "VT *" }; $xy = (Act $st).title -split ' '; $v = $st.active_view
[S]::SetForegroundWindow($h) | Out-Null; [S]::SetCursorPos([int]($v[0] + [double]$xy[1]), [int]($v[1] + [double]$xy[2])) | Out-Null; Start-Sleep -Milliseconds 400
[S]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [S]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
$st = Until { param($s) (Act $s).url -eq "$ok/a" }; Check "nút Quay lại (chuột thật)" ((Act $st).url -eq "$ok/a") (Act $st).url
# Trang tự ý gọi địa chỉ nút "vẫn vào" thì không được gì.
Cmd "page:location.href=location.origin+'/ui/blocked.html?act=go&u=$bad/lua'"; Start-Sleep 1
Check "trang web không giả được nút của trang cảnh báo" ((Sent "xau.localhost").Count -eq 0)

# Xem nhanh, chia đôi, không gian riêng tư, cửa sổ thứ hai.
$n0 = @(Select-String -Path (Join-Path $script:out "stderr.txt") -Pattern "\[deskway-safety\]").Count
Cmd ('{"cmd":"glance","url":"' + $bad + '/xem-nhanh"}'); Start-Sleep 2; $st = Probe
Check "xem nhanh" ($st.peek_open -and (Select-String -Path (Join-Path $script:out "stderr.txt") -Pattern "xem-nhanh").Count -gt 0); Shot "an-toan-3-xem-nhanh.jpg"
Cmd '{"cmd":"peek_to_tab"}'; $st = Until $warned; Check "xem nhanh mở thành tab vẫn cảnh báo, đúng địa chỉ" ((& $warned $st) -and (Act $st).url -eq "$bad/xem-nhanh") (Act $st).url
$xau = (Act $st).id; Open "$ok/b"; Start-Sleep 1; Cmd ('{"cmd":"split","tab":' + $xau + '}'); Start-Sleep 2; $st = Probe; Check "chia đôi với trang bị chặn" (@($st.split).Count -eq 2); Shot "an-toan-4-chia-doi.jpg"; Cmd '{"cmd":"unsplit"}'
$sp0 = (Probe).space.id
Cmd '{"cmd":"space_private"}'; Start-Sleep 2; Open "$bad/rieng-tu"; $st = Until $warned; Check "không gian riêng tư" ((& $warned $st) -and $st.space.profile -eq "private") $st.space.profile
Cmd ('{"cmd":"space_switch","space":' + $sp0 + '}'); Start-Sleep 1
Cmd '{"cmd":"new_window"}'; Start-Sleep 5
# Cửa sổ thứ hai có thể mở chậm trên máy CI: chờ tới khi nó có tab hiện ra rồi mới mở trang.
$null = Until { param($s) $s.test.windows -ge 2 -and (Act $s) } 20
$before = @(Select-String -Path (Join-Path $script:out "stderr.txt") -Pattern "cua-so-hai").Count
Open "$bad/cua-so-hai"; Start-Sleep 3; $c = @(Select-String -Path (Join-Path $script:out "stderr.txt") -Pattern "\[deskway-safety\].*cua-so-hai").Count
Check "khi có cửa sổ thứ hai" ($c -ge 1) "windows=$((Probe).test.windows)"
Check "chưa có yêu cầu nào tới trang xấu" ((Sent "xau.localhost").Count + (Sent "con.phu.xau2.localhost").Count + (Sent "vietcombank-xacthuc.localhost").Count -eq 0) "($((Sent 'xau.localhost') -join '; '))"

# "Vẫn vào" chỉ mở đúng trang đó, và địa chỉ vẫn mang dấu nguy hiểm.
$st = Until $warned 25; Cmd "page:document.getElementById('go').click()"; $st = Until { param($s) (Act $s).title -eq "TRANG xau.localhost" }
Check "vẫn vào" ((Act $st).title -eq "TRANG xau.localhost" -and $st.danger) (Act $st).title
Open "http://vietcombank-xacthuc.localhost:$port/"; $st = Until $warned; Check "trang xấu khác vẫn bị chặn" (& $warned $st)
Cmd "page:document.getElementById('always').click();document.getElementById('go').click()"; $st = Until { param($s) (Act $s).title -like "TRANG viet*" } 20
Check "không cảnh báo nữa: vào được và nhớ trong cài đặt" ((Act $st).title -like "TRANG viet*" -and @($st.settings.safe_sites) -contains "vietcombank-xacthuc.localhost") (@($st.settings.safe_sites) -join ',')

# ---------- 2. File tải về (chạy lại từ đầu, một cửa sổ; mỗi file một tab như bấm liên kết mở tab mới) ----------
Start-Dw "file" "$ok/" "http://127.0.0.1:$port/list.txt"; Start-Sleep 9
$script:p.Refresh(); $h = $script:p.MainWindowHandle; [S]::ShowWindow($h, 3) | Out-Null; [S]::SetForegroundWindow($h) | Out-Null
Cmd ('{"cmd":"glance","url":"' + $bad + '/xem-nhanh-2"}'); Start-Sleep 2; $st = Probe; $v = $st.active_view
# Nút Quay lại trong khung xem nhanh: tìm bằng Tab từ đầu trang (nút đã nhận sẵn bàn phím).
if ($st.peek_open) { $b = $st.peek_bar; [S]::SetForegroundWindow($h) | Out-Null; $r = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
  [S]::SetCursorPos([int]($v[0] + 200), [int]($r.Bottom - 80)) | Out-Null; [S]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [S]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 500
  [System.Windows.Forms.SendKeys]::SendWait("{TAB}"); Start-Sleep -Milliseconds 300; [System.Windows.Forms.SendKeys]::SendWait("{ENTER}"); Start-Sleep 2 }
$st = Probe; Check "xem nhanh: bàn phím bấm Quay lại thì đóng khung" ($st -and -not $st.peek_open -and -not $script:p.HasExited)
if ($script:p.HasExited) { Show-DwCrash "xem nhanh" }
# Quay lại khi không có trang trước: tab về trang tab mới, khung xem nhanh thì đóng.
Open "$bad/khong-co-truoc"; $st = Until $warned; Cmd "page:document.getElementById('back').click()"; $st = Until { param($s) -not (Act $s).url }
Check "Quay lại khi không có trang trước: về tab mới" (-not (Act $st).url) (Act $st).title

function Get-File($n) { Open "$ok/tai/$n"; Start-Sleep 2 }
Get-File "hoa-don.pdf.exe"; $st = Until { param($s) @($s.file_cards).Count -gt 0 }; $c = @($st.file_cards)[0]
Check "exe giả dạng pdf: hỏi, gợi ý bỏ" ($c.high -and $c.name -eq "hoa-don.pdf.exe" -and $c.why -like "*giả dạng*") "$($c.why)"
Check "exe giả dạng pdf: chưa có file nào trong Tải xuống" (-not (Test-Path "$dl/hoa-don.pdf.exe"))
Shot "an-toan-5-the-file.jpg"
Cmd ('{"cmd":"download_discard","id":' + $c.id + '}'); Start-Sleep 2; $st = Probe
Check "bỏ file: không còn thẻ, không còn file" (@($st.file_cards).Count -eq 0 -and -not (Test-Path "$dl/hoa-don*") -and @($st.dl | Where-Object { -not $_.name }).Count -eq 0) "trạng thái: $(@($st.dl | ForEach-Object { $_.name + '=' + $_.state }) -join ',')"
"  File tạm còn lại trong Tải xuống: $(@(Get-ChildItem $dl -ErrorAction SilentlyContinue | ForEach-Object Name) -join ', ')"
# Thẻ tải nguy hiểm thuộc tab đã yêu cầu, nút cũ không thể trả lời khi chuyển tab.
function VisibleFileCards {
  Cmd 'ui:send({cmd:"test_note",key:"visibleFiles",value:JSON.stringify((S.prompts||[]).filter(p=>p.kind==="file").map(p=>p.id))})'
  return @(((Probe).test_notes.visibleFiles | ConvertFrom-Json))
}
Open "$ok/a"; $src = Until { param($s) (Act $s).title -eq "TRANG trang.localhost" }; $srcId = $src.active
Cmd "page:location.href='$ok/tai/hoa-don.pdf.exe'"
$st = Until { param($s) @($s.file_cards).Count -gt 0 }; $held = @($st.file_cards)[0]
Check "thẻ file hiện đúng tab gốc" ($held -and (@(VisibleFileCards) -contains $held.id))
Open "$ok/b"; $st = Until { param($s) (Act $s).title -eq "TRANG trang.localhost" }
Check "tab khác không thấy thẻ file gốc" (-not (@(VisibleFileCards) -contains $held.id))
Cmd ('ui:send({cmd:"download_discard",card:true,id:' + $held.id + '})')
Check "cú bấm thẻ cũ không huỷ file ở tab khác" (@((Probe).file_cards | Where-Object id -eq $held.id).Count -eq 1)
Cmd ('{"cmd":"activate","tab":' + $srcId + '}')
Check "về tab gốc còn thẻ file" (@(VisibleFileCards) -contains $held.id)
# Bấm thực ở chính popup native, như bài xin quyền R2; không mô phỏng click bằng JS.
. (Join-Path $PSScriptRoot "win-card-click.ps1")
$point = Get-DwCardButtonPoint ('#cards [data-dl=discard][data-id="' + $held.id + '"]')
if ($point) {
  [S]::SetCursorPos($point[0], $point[1]) | Out-Null
  Start-Sleep -Milliseconds 150
  [S]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [S]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
}
$hit = Test-DwCardButtonHit
$st = Until { param($s) @($s.file_cards).Count -eq 0 }
Check "bỏ đúng file từ thẻ gốc" ($point -and $hit -and @($st.file_cards).Count -eq 0) "nút=$([bool]$point), chuột=$hit, thẻ còn=$(@($st.file_cards).Count)"
Get-File "cai-dat.exe"; $st = Until { param($s) @($s.file_cards).Count -gt 0 }; $c = @($st.file_cards)[0]
Check "chương trình thường: hỏi nhẹ" ($c -and -not $c.high) "$($c.why)"
Cmd ('{"cmd":"download_keep","id":' + $c.id + '}'); Start-Sleep 3
Check "giữ file: có trong Tải xuống, đủ dung lượng" ((Test-Path "$dl/cai-dat.exe") -and (Get-Item "$dl/cai-dat.exe").Length -eq 4002)
$z = Get-Content "$dl/cai-dat.exe" -Stream Zone.Identifier -ErrorAction SilentlyContinue
Check "file giữ lại mang dấu tải từ mạng (Windows SmartScreen kiểm khi mở)" ($z -match "ZoneId=") (@($z) -join ' ')
Get-File "bao-cao.zip"; Start-Sleep 1; $st = Probe; Check "file thường: tải thẳng, không hỏi" ((Test-Path "$dl/bao-cao.zip") -and @($st.file_cards).Count -eq 0)
Get-File "lon.exe"; $st = Until { param($s) @($s.file_cards).Count -gt 0 }; $c = @($st.file_cards)[0]
Cmd ('{"cmd":"download_discard","id":' + $c.id + '}'); Start-Sleep 2; $st = Probe; Check "bỏ file lớn đang tải" ($c.name -eq "lon.exe" -and @($st.file_cards).Count -eq 0 -and -not (Test-Path "$dl/lon.exe"))
Cmd '{"cmd":"settings","patch":{"safe_downloads":false}}'; Start-Sleep 1; Get-File "chay.bat"; $st = Probe; Check "tắt hỏi file: tải thẳng" ((Test-Path "$dl/chay.bat") -and @($st.file_cards).Count -eq 0)
Cmd '{"cmd":"open_settings"}'; Start-Sleep 3; Cmd "page:document.getElementById('safety').scrollIntoView({behavior:'instant'})"; Start-Sleep 1; Shot "an-toan-6-cai-dat.jpg"
Check "Deskway còn chạy" (-not $script:p.HasExited)
if ($script:p.HasExited) { Show-DwCrash "tải file" }
Remove-Item "$dl/cai-dat.exe", "$dl/bao-cao.zip", "$dl/chay.bat" -ErrorAction SilentlyContinue

# ---------- 3. Danh sách hỏng, không tải được ----------
$d = Join-Path $tmp "profile-hong/safety"; New-Item -ItemType Directory -Force $d | Out-Null
[IO.File]::WriteAllBytes((Join-Path $d "trang-xau.dat"), [byte[]](1..200))
Start-Dw "hong" "$ok/" "http://127.0.0.1:9/khong-co"
Start-Sleep 9; $st = Until { param($s) $s.safety.error } 10; Open "$ok/c"; $st = Until { param($s) (Act $s).title -eq "TRANG trang.localhost" }
Check "danh sách hỏng và mất mạng: vẫn duyệt web" ((Act $st).title -eq "TRANG trang.localhost" -and $st.safety.count -eq 0) "lỗi hiện cho người dùng: '$($st.safety.error)'"
Open "http://vietcombank-xacthuc.localhost:$port/"; $st = Until $warned; Check "danh sách hỏng: vẫn nhận ra tên nhái" (& $warned $st)

# ---------- 4. Danh sách thật, RAM và tốc độ ----------
function Meas($on, $k) {
  $name = "do-$on-$k"; $pr = Join-Path $tmp "profile-$name"; New-Item -ItemType Directory -Force "$pr/safety" | Out-Null
  '{"safe_browsing":' + $on + ',"adblock":false,"restore_session":false,"panels":[]}' | Set-Content "$pr/settings.json" -Encoding ascii
  $src = Join-Path $tmp "trang-xau.dat"; if ($on -eq "true" -and (Test-Path $src)) { Copy-Item $src "$pr/safety/" }
  Start-Dw $name "$ok/do" $null
  for ($i = 0; $i -lt 40; $i++) { Start-Sleep 1; $t = (Act (Probe)).title; if ($t -like "DO *") { break } }
  if ($on -eq "true" -and -not (Test-Path $src)) {
    $st = Until { param($s) $s.safety.count -gt 1000 -or $s.safety.error } 40
    "AN-TOÀN danh sách thật: $($st.safety.count) tên miền, lỗi '$($st.safety.error)'"
    Copy-Item "$pr/safety/trang-xau.dat" $src -ErrorAction SilentlyContinue
  }
  Start-Sleep 5
  $main = [math]::Round((Get-Process -Id $script:p.Id).PrivateMemorySize64 / 1MB, 1)
  $ws = (Get-Counter '\Process(deskway*)\Working Set - Private' -ErrorAction SilentlyContinue).CounterSamples
  $sum = [math]::Round((($ws | Measure-Object CookedValue -Sum).Sum) / 1MB, 1)
  [pscustomobject]@{ on = $on; k = $k; nav = [double](("$t" -replace 'DO ', '') + ''); main = $main; sum = $sum; window = ((Get-Content (Join-Path $script:out "startup.json") -ErrorAction SilentlyContinue) -replace '\D', ''); n = (Probe).safety.count }
}
$r = @(); $r += Meas "true" 0
foreach ($k in 1..4) { $r += Meas "false" $k; $r += Meas "true" $k }
$r | Where-Object { $_.k -gt 0 } | ForEach-Object { "ĐO bật=$($_.on) lần $($_.k): mỗi lượt mở trang $($_.nav) ms | tiến trình chính $($_.main) MB | tổng $($_.sum) MB | cửa sổ lên sau $($_.window) ms | danh sách $($_.n)" }
foreach ($o in "false", "true") {
  $x = @($r | Where-Object { $_.k -gt 0 -and $_.on -eq $o }); $f = { param($p) $s = @($x | ForEach-Object { [double]$_.$p } | Sort-Object); [math]::Round(($s[1] + $s[2]) / 2, 2) }
  "ĐO trung vị bật=$o : mở trang $(& $f nav) ms, tiến trình chính $(& $f main) MB, tổng $(& $f sum) MB, cửa sổ $(& $f window) ms"
}
"AN-TOÀN tổng: $script:sai phép thử SAI"
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force
Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
exit $script:sai
