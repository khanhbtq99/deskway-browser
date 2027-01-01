# Theme Liquid Glass trên Windows thật: thấu kính WebGL có lên không, kính có nằm đúng dưới tab không, đứng yên có tốn CPU không,
# mất WebGL thì còn kính CSS không, đổi sang theme khác có gỡ sạch không; chụp ảnh từng màn hình.
param([string]$Dir = "dist/Deskway")
. (Join-Path $PSScriptRoot "win-theme-lib.ps1")
# CPU (giây) mọi tiến trình Deskway đã dùng.
function CpuSec { (Get-Process deskway -ErrorAction SilentlyContinue | Measure-Object CPU -Sum).Sum }
function GpuMB { $p = Get-CimInstance Win32_Process -Filter "Name='Deskway.exe'" | Where-Object { $_.CommandLine -match "--type=gpu-process" } | Select-Object -First 1; if ($p) { [math]::Round((Get-Process -Id $p.ProcessId).WorkingSet64 / 1MB) } }
function Glass { Note "g$(Get-Random)" '(()=>{try{return JSON.stringify(DwGlass.state)}catch(e){return "khong co"}})()' }
$slab = '(()=>{const a=document.querySelector(".tab.active"),s=document.querySelector(".lg-slab");if(!a||!s)return "thieu";const x=a.getBoundingClientRect(),y=s.getBoundingClientRect();return Math.max(Math.abs(x.x-y.x),Math.abs(x.y-y.y),Math.abs(x.width-y.width),Math.abs(x.height-y.height))<1?"khop":"lech "+[x.x-y.x,x.y-y.y,x.width-y.width,x.height-y.height]})()'

# Chỗ thanh bên giáp trang phải liền một tấm ảnh: cột điểm ảnh hai bên đường giáp khác nhau không hơn hai cột liền nhau bất kỳ.
function Seam($name, $x) {
  $b = New-Object System.Drawing.Bitmap (Join-Path $out $name); $px = [int]($x * $scale); $d = @(0.0, 0.0); $n = 0
  for ($y = 4; $y -lt $b.Height - 4; $y += 3) { $c = @(($px - 2), ($px - 1), $px, ($px + 1)) | ForEach-Object { $q = $b.GetPixel($_, $y); $q.R + $q.G + $q.B }
    $d[0] += [math]::Abs($c[1] - $c[2]); $d[1] += ([math]::Abs($c[0] - $c[1]) + [math]::Abs($c[2] - $c[3])) / 2; $n++ }
  $b.Dispose(); , @([math]::Round($d[0] / $n / 3, 2), [math]::Round($d[1] / $n / 3, 2))
}
# Chọn file trong hộp chọn của Windows bằng bàn phím, như người dùng.
function PickFile($path) { Start-Sleep 2; [System.Windows.Forms.SendKeys]::SendWait($path); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("{ENTER}"); Start-Sleep 5 }
function PageNote($key, $js) { Cmd ('page:deskway.send(JSON.stringify({cmd:"test_note",key:"' + $key + '",value:String(' + $js + ')}))'); (Probe).test_notes.$key }
function TabOf($id) { Tabs (Probe) | Where-Object { $_.id -eq $id } }
# Ảnh thử: một tấm "ảnh chụp" sáng, nhiều chi tiết; một file hỏng; một file nhỏ mà mở ra là ảnh 30000 x 30000.
$pic = Join-Path $env:RUNNER_TEMP "anh-thu"; New-Item -ItemType Directory -Force $pic | Out-Null
$bm = New-Object System.Drawing.Bitmap 3000, 2000; $gr = [System.Drawing.Graphics]::FromImage($bm); $rnd = New-Object Random 4
$br = New-Object System.Drawing.Drawing2D.LinearGradientBrush((New-Object System.Drawing.Point 0, 0), (New-Object System.Drawing.Point 0, 2000), [System.Drawing.Color]::FromArgb(255, 214, 160), [System.Drawing.Color]::FromArgb(60, 110, 170)); $gr.FillRectangle($br, 0, 0, 3000, 2000)
for ($i = 0; $i -lt 260; $i++) { $q = 40 + $rnd.Next(240); $sb = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(70, $rnd.Next(255), $rnd.Next(255), $rnd.Next(255))); $gr.FillEllipse($sb, $rnd.Next(3000) - 100, $rnd.Next(2000) - 100, $q, $q); $sb.Dispose() }
$gr.Dispose(); $bm.Save("$pic\cua-toi.jpg", [System.Drawing.Imaging.ImageFormat]::Jpeg); $bm.Dispose()
[IO.File]::WriteAllBytes("$pic\hong.jpg", [IO.File]::ReadAllBytes("$pic\cua-toi.jpg")[0..700])
python -c "import zlib,struct,sys;c=zlib.compressobj(9);r=bytes(30001);d=b''.join(c.compress(r) for _ in range(30000))+c.flush();k=lambda t,b:struct.pack('>I',len(b))+t+b+struct.pack('>I',zlib.crc32(t+b));open(sys.argv[1],'wb').write(b'\x89PNG\r\n\x1a\n'+k(b'IHDR',struct.pack('>IIBBBBB',30000,30000,8,0,0,0,0))+k(b'IDAT',d)+k(b'IEND',b''))" "$pic\khong-lo.png"

foreach ($run in @(
    @{ tag = "glass-sang"; scale = 1.0; dark = $false }, @{ tag = "glass-toi"; scale = 1.25; dark = $true })) {
  $tag = $run.tag; $scale = $run.scale
  "===== $tag ====="
  $out = Join-Path $env:RUNNER_TEMP "theme-$tag"; New-Item -ItemType Directory -Force $out | Out-Null
  $env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "theme-profile-$tag"; New-Item -ItemType Directory -Force $env:DESKWAY_PROFILE | Out-Null
  [IO.File]::WriteAllText((Join-Path $env:DESKWAY_PROFILE "settings.json"), ('{"theme":"' + $(if ($run.dark) { "dark" } else { "light" }) + '","sidebar_width":264,"look":"glass"}'))
  if ($scale -ne 1.0) { $env:DESKWAY_CHROMIUM_FLAGS = "--force-device-scale-factor=$scale" } else { Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue }
  Launch "https://vi.wikipedia.org/wiki/H%C3%A0_N%E1%BB%99i https://vnexpress.net/ https://github.com/khanhbtq99/deskway-browser https://dantri.com.vn/ $base/chu.html?5"
  $st = Probe
  $vn = IdOf $st "*vnexpress*"; $wk = IdOf $st "*wikipedia*"; $gh = IdOf $st "*github*"; $dt = IdOf $st "*dantri*"; $c5 = IdOf $st "*chu.html?5"
  Cmd ('{"cmd":"group","tabs":[' + $vn + ',' + $dt + '],"name":"Đọc báo"}'); Cmd ('{"cmd":"group","tabs":[' + $wk + ',' + $gh + '],"name":"Tra cứu"}')
  Cmd '{"cmd":"space_add","name":"Công việc","icon":"work","color":"blue"}'; $s0 = @((Probe).spaces)[0].id; Cmd ('{"cmd":"space_switch","space":' + $s0 + '}')
  foreach ($x in @($gh, $vn, $wk)) { Cmd ('{"cmd":"activate","tab":' + $x + '}'); Start-Sleep 3 }
  foreach ($x in @($dt, $c5)) { Cmd ('{"cmd":"sleep","tab":' + $x + '}') }
  Start-Sleep 5; MoveTo 900 60
  $g = Glass; "Kính: $g"; "WebGL: $(Note 'gl' '(()=>{const c=document.createElement("canvas").getContext("webgl");if(!c)return "khong co";const e=c.getExtension("WEBGL_debug_renderer_info");return e?c.getParameter(e.UNMASKED_RENDERER_WEBGL):"co"})()')"
  Check "mở thẳng vào Liquid Glass, kính lên" ((Note "lk" 'document.documentElement.dataset.look') -eq "glass" -and $g -match '"webgl":true') $g
  Shot "1-thanh-ben.jpg"
  # Bấm chuột thật sang tab khác: kính phải theo tới đúng chỗ.
  foreach ($x in @($vn, $gh, $wk)) { ClickSel ('[data-tab="' + $x + '"]'); Start-Sleep 2; $v = Note "sl$x" $slab; Check "kính nằm đúng dưới tab $x" ($v -eq "khop" -and (Probe).active -eq $x) "$v, đang mở $((Probe).active)" }
  # Đứng yên: so CPU của Liquid Glass và Frost, cùng trang, cùng cửa sổ.
  Cmd ('{"cmd":"activate","tab":' + $wk + '}'); foreach ($x in @($vn, $gh)) { Cmd ('{"cmd":"sleep","tab":' + $x + '}') }; MoveTo 900 60; Start-Sleep 12
  $cpu = @{}; foreach ($l in "glass", "frost", "glass", "frost") { Cmd ('{"cmd":"settings","patch":{"look":"' + $l + '"}}'); Start-Sleep 8; $a = CpuSec; Start-Sleep 15; $cpu[$l] = @($cpu[$l]) + [math]::Round((CpuSec) - $a, 2); "  $l, 15 giây đứng yên: $($cpu[$l][-1]) giây CPU, tiến trình GPU $(GpuMB) MB" }
  Check "về Frost thì gỡ sạch kính" ((Note "fr" '[typeof DwGlass,typeof LiquidGlassLib,document.querySelectorAll("#lg,.lg-on,.lg-lens,.lg-slab,script[data-look-js],link[data-look-css],canvas").length,document.documentElement.dataset.look].join()') -eq "undefined,undefined,0,frost") "$((Probe).test_notes.fr)"
  foreach ($l in "calm", "glass", "calm", "frost", "glass") { Cmd ('{"cmd":"settings","patch":{"look":"' + $l + '"}}'); Start-Sleep -Milliseconds 400 }; Start-Sleep 2
  Check "đổi qua lại nhanh giữa ba theme" ((Alive "đổi theme") -and (Note "l5" 'document.documentElement.dataset.look+" "+document.querySelectorAll("link[data-look-css]").length') -eq "glass 1") "$((Probe).test_notes.l5)"
  Cmd ('{"cmd":"activate","tab":' + $vn + '}'); Start-Sleep 5; MoveTo 900 60; Shot "2-trang-bao.jpg"
  if (Card) { ClickSel ".card.perm .x"; Start-Sleep 1 }
  # Menu, thanh lệnh, tab mới, Cài đặt, mặt bàn, cột biểu tượng, thanh địa chỉ trên trang.
  Ui '(()=>{const t=document.querySelector(".tab.active");const r=t.getBoundingClientRect();t.dispatchEvent(new MouseEvent("contextmenu",{bubbles:true,cancelable:true,clientX:r.left+40,clientY:r.top+10}))})()'; Start-Sleep 1; Shot "3-menu.jpg"; Ui 'menu.hidden=true'
  Cmd ('{"cmd":"activate","tab":' + $wk + '}'); Start-Sleep 2; [Q]::SetForegroundWindow($h) | Out-Null
  [System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("ha noi"); Start-Sleep 3; Shot "4-thanh-lenh.jpg"; [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
  Cmd '{"cmd":"new"}'; Start-Sleep 4; [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 2; Shot "5-tab-moi.jpg"
  $st = Probe; $q = Seam "5-tab-moi.jpg" 264; Check "ảnh nền liền một mảnh ở chỗ thanh bên giáp tab mới" ($q[0] -le $q[1] * 1.6 + 1.5) "lệch $($q[0]), hai cột thường $($q[1]); trang $($st.active_view_local -join ',') trong khung $($st.content_size -join ',')"
  Check "tab mới tràn sát mép cửa sổ" ($st.active_view_local[0] -eq 0 -and $st.active_view_local[1] -eq 0 -and $st.active_view_local[2] -eq $st.content_size[0]) ""
  # Nhiều tab ngủ liền nhau, rồi một cú bấm đánh thức. Lượt hai dừng chuột trên tab trước khi bấm (tab được gọi dậy sẵn).
  foreach ($x in @($vn, $dt, $gh, $c5)) { Cmd ('{"cmd":"sleep","tab":' + $x + '}') }; Start-Sleep 3; MoveTo 900 400; Start-Sleep 1; Shot "5b-tab-ngu.jpg"
  "Băng: $(Note 'ice' 'document.querySelectorAll(".tab.sleeping").length+" tab ngủ, "+getComputedStyle(document.querySelector(".tab.sleeping"),"::before").backgroundImage.slice(-18)')"
  $n0 = $script:bad
  foreach ($pair in @(@($dt, 0), @($gh, 900))) { $x = $pair[0]; $c = Center ('[data-tab="' + $x + '"]'); MoveTo $c[0] $c[1]; Start-Sleep -Milliseconds $pair[1]; Down; Start-Sleep -Milliseconds 60; Up; Start-Sleep -Milliseconds 350; if ($pair[1] -eq 0) { Shot "5c-dang-tan.jpg" }; Start-Sleep 2
    $st = Probe; $t = TabOf $x; Check "một cú bấm là tab ngủ dậy (dừng chuột $($pair[1]) ms)" ($st.active -eq $x -and -not $t.sleeping) "đang mở $($st.active)" }
  MoveTo 900 400
  Cmd '{"cmd":"open_settings"}'; Start-Sleep 3; Cmd 'page:document.querySelector(".looks").scrollIntoView({block:"center",behavior:"instant"})'; Start-Sleep 2; Shot "6-cai-dat.jpg"
  # Ảnh nền: bấm chuột thật chọn ảnh có sẵn, rồi ảnh từ máy.
  foreach ($x in "sand", "bamboo") { ClickPage ('[data-pic="' + $x + '"]'); MoveTo 900 20; Start-Sleep 2; $g = Glass; Check "bấm chọn ảnh $x" ((Probe).settings.glass_pic -eq $x -and $g -match ('"at":"[^"]*' + $x)) ""; Shot "6b-$x.jpg" }
  [Q]::SetForegroundWindow($h) | Out-Null
  $own = Join-Path $env:DESKWAY_PROFILE "ui/pics/own.js"
  ClickPage '[data-pic="own"]'; PickFile "$pic\hong.jpg"; $v = PageNote "t1" 'document.querySelector("#toast").textContent'; Check "ảnh hỏng: báo nhẹ, giữ ảnh cũ" ($v -match "Không đọc được" -and (Probe).settings.glass_pic -eq "bamboo" -and -not (Test-Path $own)) $v
  $m0 = (Get-Process Deskway | Measure-Object WorkingSet64 -Sum).Sum / 1MB
  ClickPage '[data-pic="own"]'; PickFile "$pic\khong-lo.png"; $v = PageNote "t2" 'document.querySelector("#toast").textContent+" bận="+picBusy'; $m1 = (Get-Process Deskway | Measure-Object WorkingSet64 -Sum).Sum / 1MB
  Check "ảnh khổng lồ: báo nhẹ, không phình RAM" ($v -match "bận=false" -and (Probe).settings.glass_pic -eq "bamboo" -and ($m1 - $m0) -lt 250) "$v RAM $([int]$m0) -> $([int]$m1) MB"
  ClickPage '[data-pic="own"]'; PickFile "$pic\cua-toi.jpg"; MoveTo 900 20; Start-Sleep 2; $st = Probe; $g = Glass
  Check "ảnh từ máy dùng được" ($st.settings.glass_pic -eq "own" -and $st.settings.glass_own -gt 0 -and (Test-Path $own) -and $g -match 'own:\d+' -and $g -notmatch '"lost":true') "file $([int]((Get-Item $own -ErrorAction SilentlyContinue).Length / 1KB)) KB $g"
  Check "ảnh cất trong máy không còn thông tin máy ảnh" (-not (Select-String -Path $own -Pattern "RXhpZg" -SimpleMatch -Quiet)) ""
  Shot "6c-anh-cua-toi.jpg"
  Cmd ('{"cmd":"activate","tab":' + $wk + '}'); Start-Sleep 2; Ui '__dw.toggleDesk()'; Start-Sleep 3; Shot "7-mat-ban.jpg"; Ui 'closeDesk()'; Start-Sleep 2
  Cmd '{"cmd":"settings","patch":{"compact":true}}'; Start-Sleep 2; [Q]::SetForegroundWindow($h) | Out-Null; [System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 2; [System.Windows.Forms.SendKeys]::SendWait("ha noi"); Start-Sleep 3; Shot "8-thanh-lenh-noi.jpg"; [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
  Cmd '{"cmd":"settings","patch":{"compact":false,"bar_top":true}}'; Start-Sleep 4; MoveTo 900 300; "Kính khi thanh địa chỉ ở trên: $(Glass)"; Shot "9-thanh-dia-chi-tren.jpg"
  Cmd '{"cmd":"settings","patch":{"bar_top":false,"sidebar_icons":true}}'; Start-Sleep 3; MoveTo 900 300; Shot "10-cot-bieu-tuong.jpg"; Cmd '{"cmd":"settings","patch":{"sidebar_icons":false}}'; Start-Sleep 2
  $v = Note "s9" $slab; Check "sau mọi lần đổi bố cục kính vẫn khớp tab" ($v -eq "khop") $v
  # Đổi sáng tối ngay lúc đang dùng, rồi đổi về.
  $o = $(if ($run.dark) { "light" } else { "dark" }); Cmd ('{"cmd":"settings","patch":{"theme":"' + $o + '"}}'); Start-Sleep 3; $g = Glass; Check "đổi sáng tối thì ảnh và kính theo" ($g -match ('"at":"[^"]*\|' + $o + '"')) $g; Shot "10b-doi-sang-toi.jpg"
  Cmd ('{"cmd":"settings","patch":{"theme":"' + $(if ($run.dark) { "dark" } else { "light" }) + '"}}'); Start-Sleep 2
  # Mất WebGL giữa chừng (trình điều khiển hình lỗi): kính CSS thay chỗ.
  Ui '(()=>{if(!document.getElementById("app"))return;const c=[...document.querySelectorAll("body>canvas")].pop();c&&c.getContext("webgl").getExtension("WEBGL_lose_context").loseContext()})()'; Start-Sleep 2
  $g = Glass; Check "mất WebGL thì về kính CSS" ($g -match '"broken":true' -and $g -match '"lenses":0') $g; Shot "11-khong-webgl.jpg"
  "Lỗi JS thanh bên: $(Note 'errs' 'JSON.stringify(__dwErrs)')"
  Check "Deskway còn chạy" (Alive "cuối bài") ""
  # Mở lại: ảnh của người dùng còn đó. Rồi làm hỏng file ảnh: tự về ảnh có sẵn. Rồi bỏ ảnh: xoá khỏi máy.
  Start-Sleep 3; Kill-Dw; Launch "$base/chu.html?6"; $g = Glass; Check "mở lại thì ảnh của tôi còn" ((Probe).settings.glass_pic -eq "own" -and $g -match 'own:\d+' -and $g -notmatch '"lost":true') $g; Shot "12-mo-lai.jpg"
  Kill-Dw; [IO.File]::WriteAllText($own, 'DwGlass.pic("own","AAAA")'); Launch "$base/chu.html?7"; $g = Glass; Check "file ảnh hỏng thì dùng ảnh có sẵn" ($g -match '"lost":true' -and $g -match '"veil"') $g
  Cmd '{"cmd":"open_settings"}'; Start-Sleep 3; ClickPage '[data-pic-do="remove"]'; Start-Sleep 1; $st = Probe; Check "bỏ ảnh: file không còn trong máy" ($st.settings.glass_pic -eq "water" -and $st.settings.glass_own -eq 0 -and -not (Test-Path $own)) "$($st.settings.glass_pic)"
  "Lỗi JS sau khi mở lại: $(Note 'errs2' 'JSON.stringify(__dwErrs)')"
  Kill-Dw
  Get-ChildItem $out -Filter "stderr*" | ForEach-Object { Get-Content $_.FullName | Select-String "panic|FATAL|CHECK|không hiểu|deskway-js" | Select-Object -First 12 | ForEach-Object { "LOG $($_.Line)" } }
}
# Bố cục khác: thanh bên phải, chia hai trang, hai cửa sổ. Ảnh nền phải liền một tấm ở mọi chỗ, vách và khung cùng màu.
# Ảnh cả màn hình, khi có hai cửa sổ.
function ShotAll($name) { $r = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $bmp = New-Object System.Drawing.Bitmap $r.Width, $r.Height; $gg = [System.Drawing.Graphics]::FromImage($bmp); $gg.CopyFromScreen(0, 0, 0, 0, $bmp.Size); $f = Join-Path $out $name; $bmp.Save($f, [System.Drawing.Imaging.ImageFormat]::Jpeg); $gg.Dispose(); $bmp.Dispose(); "BEGIN-IMAGE $tag-$name"; [Convert]::ToBase64String([IO.File]::ReadAllBytes($f)); "END-IMAGE" }
# Ảnh cửa sổ vừa chụp: điểm (DIP) này có phải đúng một màu quanh nó không, và màu gì.
function Px($name, $x, $y) { $b = New-Object System.Drawing.Bitmap (Join-Path $out $name); $c = $b.GetPixel([int]($x * $scale), [int]($y * $scale)); $b.Dispose(); , @($c.R, $c.G, $c.B) }
function Far($a, $b) { ([math]::Abs($a[0] - $b[0]) + [math]::Abs($a[1] - $b[1]) + [math]::Abs($a[2] - $b[2])) / 3 }
function GlassOf($win) { Cmd ('uiw:' + $win + ':send({cmd:"test_note",key:"gw' + $win + '",value:JSON.stringify(DwGlass.state)})'); Start-Sleep 1; (Probe).test_notes."gw$win" }
foreach ($run in @(@{ tag = "bocuc-sang"; scale = 1.0; dark = $false }, @{ tag = "bocuc-toi"; scale = 1.25; dark = $true })) {
  $tag = $run.tag; $scale = $run.scale; "===== $tag ====="
  $out = Join-Path $env:RUNNER_TEMP "theme-$tag"; New-Item -ItemType Directory -Force $out | Out-Null
  $env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "theme-profile-$tag"; New-Item -ItemType Directory -Force $env:DESKWAY_PROFILE | Out-Null
  [IO.File]::WriteAllText((Join-Path $env:DESKWAY_PROFILE "settings.json"), ('{"theme":"' + $(if ($run.dark) { "dark" } else { "light" }) + '","sidebar_width":264,"look":"glass","glass_pic":"' + $(if ($run.dark) { "bamboo" } else { "sand" }) + '"}'))
  if ($scale -ne 1.0) { $env:DESKWAY_CHROMIUM_FLAGS = "--force-device-scale-factor=$scale" } else { Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue }
  Launch "$base/chu.html?1 $base/chu.html?2 $base/chu.html?3 $base/chu.html?4"
  $st = Probe; $t1 = IdOf $st "*html?1"; $t2 = IdOf $st "*html?2"; $t3 = IdOf $st "*html?3"; $t4 = IdOf $st "*html?4"
  Cmd ('{"cmd":"sleep","tab":' + $t4 + '}')
  # Thanh bên bên phải.
  Cmd '{"cmd":"settings","patch":{"sidebar_right":true}}'; Start-Sleep 3; Cmd ('{"cmd":"activate","tab":' + $t1 + '}'); Start-Sleep 2
  $ww = (Probe).content_size[0] + 264; $side = $ww - 264
  $st = Probe; $g = Glass; Check "bên phải: thanh bên lấy đúng phần ảnh" ($g -match "264\|\d+\|[\d.]+\|$side\|0") "$side $g"
  $r = New-Object Q+RECT; [Q]::GetWindowRect($h, [ref]$r) | Out-Null; $sx = ($r.R - $r.L) / $scale - 264
  MoveTo 500 300; Shot "1-ben-phai-trang-web.jpg"
  function ClickRight($sel) { $c = Center $sel; if (-not $c) { "  (không thấy $sel)"; return }; ClickAt ($c[0] + $sx) $c[1] }
  ClickRight ('[data-tab="' + $t2 + '"]'); Start-Sleep 1; $v = Note "r2" $slab; Check "bên phải: bấm tab, kính theo" ($v -eq "khop" -and (Probe).active -eq $t2) "$v $((Probe).active)"
  ClickRight ('[data-tab="' + $t4 + '"]'); Start-Sleep 2; $st = Probe; Check "bên phải: một cú bấm gọi tab ngủ dậy" ($st.active -eq $t4 -and -not (TabOf $t4).sleeping) "$($st.active)"
  Cmd '{"cmd":"new"}'; Start-Sleep 4; [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 2; MoveTo 500 400; Shot "2-ben-phai-tab-moi.jpg"
  $q = Seam "2-ben-phai-tab-moi.jpg" $sx; Check "bên phải: ảnh liền một mảnh" ($q[0] -le $q[1] * 1.6 + 1.5) "lệch $($q[0]), hai cột thường $($q[1])"
  $tn = (Probe).active
  Cmd '{"cmd":"settings","patch":{"bar_top":true}}'; Start-Sleep 4; MoveTo 500 400; Shot "3-ben-phai-thanh-tren.jpg"; "Thanh trên, bên phải: $(Glass)"
  Cmd '{"cmd":"settings","patch":{"bar_top":false,"sidebar_icons":true}}'; Start-Sleep 3; MoveTo 500 400; Shot "4-ben-phai-bieu-tuong.jpg"; $v = Note "ic" '[...document.querySelectorAll("#bar canvas")].map(c=>Math.round(c.getBoundingClientRect().width)).join()+" ô "+Math.round(document.querySelector("#bar").getBoundingClientRect().width)'; Check "thanh trên về cột biểu tượng: không còn kính cỡ cũ" ($v -match "^\d+ ô (\d+)$" -and [int]($v -split " ")[0] -lt 120) $v; Cmd '{"cmd":"settings","patch":{"sidebar_icons":false}}'; Start-Sleep 2
  Ui '(()=>{const t=document.querySelector(".tab.active");const r=t.getBoundingClientRect();t.dispatchEvent(new MouseEvent("contextmenu",{bubbles:true,cancelable:true,clientX:r.left+40,clientY:r.top+10}))})()'; Start-Sleep 1; Shot "5-ben-phai-menu.jpg"; Ui 'menu.hidden=true'
  Cmd '{"cmd":"settings","patch":{"sidebar_right":false}}'; Start-Sleep 3; $v = Note "r3" $slab; $g = Glass; Check "về bên trái: kính và ảnh theo" ($v -eq "khop" -and $g -match '264\|\d+\|[\d.]+\|0\|0') "$v $g"
  # Chia hai trang: khung, khe giữa và góc cùng một màu lấy từ ảnh.
  Cmd ('{"cmd":"activate","tab":' + $t1 + '}'); Start-Sleep 2; Cmd ('{"cmd":"split","tab":' + $t2 + '}'); Start-Sleep 3; Cmd '{"cmd":"split_keep_sidebar"}'; Start-Sleep 2; MoveTo 120 740; Shot "6-chia-doi.jpg"
  function Gap { $d = (Probe).pops | Where-Object { $_.name -eq "dw-div" }; "$($d.visible) $($d.rect -join ',')" }
  $d = (Probe).pops | Where-Object { $_.name -eq "dw-div" }; $dx = $d.rect[0] + 1; $dy = $d.rect[1] + 40
  $a = Px "6-chia-doi.jpg" $dx $dy; $b2 = Px "6-chia-doi.jpg" ($d.rect[0] - 200) 4; Check "chia đôi: khe giữa cùng màu khung" ($d.visible -and (Far $a $b2) -lt 4) "khe $($a -join ',') khung $($b2 -join ',') $(Gap)"
  # Kéo vách bằng chuột thật.
  $p0 = $d.rect[0]; MoveTo ($d.rect[0] + $d.rect[2] / 2) 380; Start-Sleep -Milliseconds 300; Shot "7-vach-re-chuot.jpg"; Down; for ($i = 1; $i -le 12; $i++) { $pp = Pt ($p0 + 4 + $i * 12) 380; [Q]::SetCursorPos($pp[0], $pp[1]) | Out-Null; Start-Sleep -Milliseconds 40 }; Start-Sleep -Milliseconds 300; Shot "7b-vach-dang-keo.jpg"; Up; Start-Sleep 1
  $p1 = ((Probe).pops | Where-Object { $_.name -eq "dw-div" }).rect[0]; Check "kéo vách đổi tỉ lệ" (($p1 - $p0) -gt 100) "$p0 -> $p1"
  Cmd '{"cmd":"split_mode","mode":1}'; Start-Sleep 2; MoveTo 120 740; Shot "8-chia-tren-duoi.jpg"; Cmd '{"cmd":"split_mode","mode":0}'; Start-Sleep 1
  # Một bên là Cài đặt, một bên trang web; rồi hai trang của Deskway.
  Cmd '{"cmd":"unsplit"}'; Start-Sleep 1; Cmd '{"cmd":"open_settings"}'; Start-Sleep 3; $ts = (Probe).active; Cmd ('{"cmd":"split","tab":' + $t1 + '}'); Start-Sleep 3; Cmd '{"cmd":"split_keep_sidebar"}'; Start-Sleep 2; MoveTo 120 740; Shot "9-chia-cai-dat.jpg"
  Cmd '{"cmd":"unsplit"}'; Start-Sleep 1; Cmd ('{"cmd":"activate","tab":' + $ts + '}'); Start-Sleep 1; Cmd ('{"cmd":"split","tab":' + $tn + '}'); Start-Sleep 3; Cmd '{"cmd":"split_keep_sidebar"}'; Start-Sleep 2; MoveTo 120 740; Shot "10-chia-hai-trang-deskway.jpg"
  Cmd '{"cmd":"unsplit"}'; Start-Sleep 2; Cmd ('{"cmd":"activate","tab":' + $tn + '}'); Start-Sleep 2; MoveTo 900 400; Shot "11-het-chia.jpg"; $st = Probe; $q = Seam "11-het-chia.jpg" 264
  Check "hết chia: trang lại tràn mép, ảnh liền" ($st.active_view_local[0] -eq 0 -and $q[0] -le $q[1] * 1.6 + 1.5) "lệch $($q[0]), $($q[1]); $($st.active_view_local -join ',')"
  if (-not $run.dark) { # Những thứ không phụ thuộc sáng tối: thử một lượt là đủ.
  # Kéo cỡ cửa sổ 40 lần: bộ nhớ hình của kính không được dồn theo số cỡ đã vẽ.
  function GpuPriv { $q = Get-CimInstance Win32_Process -Filter "Name='Deskway.exe'" | Where-Object { $_.CommandLine -match "--type=gpu-process" } | Select-Object -First 1; [int]((Get-Process -Id $q.ProcessId).PrivateMemorySize64 / 1MB) }
  function AllPriv { [int]((Get-Process Deskway | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB) }
  function Wiggle { for ($i = 0; $i -lt 40; $i++) { [Q]::MoveWindow($h, 20, 20, [int]((1000 + ($i * 37) % 400) * $scale), [int]((560 + ($i * 23) % 210) * $scale), $true) | Out-Null; Start-Sleep -Milliseconds 90 }; [Q]::MoveWindow($h, 20, 20, [int](1400 * $scale), [int](770 * $scale), $true) | Out-Null; Start-Sleep 9 }
  Wiggle; $a = GpuPriv; Wiggle; $b2 = GpuPriv; Wiggle; $c = GpuPriv; $g = Glass; $v = Note "k1" $slab; Check "kéo cỡ 120 lần: bộ nhớ hình không dồn" (($c - $a) -lt 25 -and $g -match '"held":0' -and $g -notmatch '"held":[1-9]' -and $v -eq "khop") "tiến trình hình $a -> $b2 -> $c MB, $v"
  # Thẻ thông tin trang: mở, đóng, rồi bấm đúng chỗ thẻ vừa nằm thì trang phải nhận được.
  Cmd ('{"cmd":"activate","tab":' + $t1 + '}'); Start-Sleep 2; Cmd "page:addEventListener('mousedown',()=>{document.title='trung '+(window.__n=(window.__n||0)+1)},true)"
  foreach ($k in 1..3) { ClickSel "#shield"; Start-Sleep 2; $c1 = (Probe).pops | Where-Object { $_.name -eq "dw-card" }; if ($k -eq 1) { Shot "11b-thong-tin-trang.jpg"; $r0 = $c1.rect; $see = $c1.visible }; "  lần $k mở: hiện $($c1.visible), $($c1.rect -join ','), $(Note "si$k" '(!!$("#siteinfo"))+" "+(POPS["dw-card"]&&POPS["dw-card"].shown)+" "+S.activeUrl')"; ClickSel "#siteinfo .popup-close"; Start-Sleep 1 }
  $st = Probe; $c2 = $st.pops | Where-Object { $_.name -eq "dw-card" }; Check "thẻ thông tin trang: cao vừa nội dung, đóng là hết" ($see -and $c1.rect[3] -eq $r0[3] -and $r0[3] -lt 600 -and -not $c2.visible) "cao $($r0[3]) rồi $($c1.rect[3]), còn hiện: $($c2.visible)"
  ClickAt ($r0[0] + $r0[2] / 2) ($r0[1] + $r0[3] / 2); Start-Sleep 1; $v = TitleOf (Probe) "*html?1"; Check "bấm vào chỗ thẻ vừa đóng: trang nhận được" ($v -eq "trung 1") $v
  # Một cú bấm vào tab ngủ, đúng lúc ảnh nền đổi giữa lúc nhấn và nhả.
  Cmd ('{"cmd":"sleep","tab":' + $t3 + '}'); Start-Sleep 2; $c = Center ('[data-tab="' + $t3 + '"]'); MoveTo $c[0] $c[1]; Down; Cmd '{"cmd":"settings","patch":{"glass_pic":"bamboo"}}'; Start-Sleep -Milliseconds 400; Up; Start-Sleep 2; $st = Probe
  Check "một cú bấm gọi tab ngủ dậy, dù ảnh nền đổi giữa chừng" ($st.active -eq $t3 -and -not (TabOf $t3).sleeping) "đang mở $($st.active)"
  # Đổi ảnh của mình 10 lần: mỗi trang chỉ giữ ảnh đang dùng. Rồi bỏ ảnh ngay lúc ảnh mới đang được cất: không hiện lại.
  $own = Join-Path $env:DESKWAY_PROFILE "ui/pics/own.js"; $mk = 'const mk=async()=>{const c=document.createElement("canvas");c.width=2400;c.height=1500;const g=c.getContext("2d");for(let k=0;k<900;k++){g.fillStyle="hsl("+Math.random()*360+" 70% 60%)";g.fillRect(Math.random()*2400,Math.random()*1500,90,90)}return new File([await new Promise(r=>c.toBlob(r,"image/jpeg",.92))],"a.jpg",{type:"image/jpeg"})};'
  Cmd '{"cmd":"open_settings"}'; Start-Sleep 3; Cmd ('page:(async()=>{' + $mk + 'await ownPicture(await mk());send({cmd:"test_note",key:"o1",value:"xong"})})()'); Start-Sleep 12; $a = AllPriv
  Cmd ('page:(async()=>{' + $mk + 'for(let i=0;i<10;i++){await ownPicture(await mk());await new Promise(r=>setTimeout(r,700))}send({cmd:"test_note",key:"o2",value:"xong"})})()'); for ($i = 0; $i -lt 40 -and (Probe).test_notes.o2 -ne "xong"; $i++) { Start-Sleep 1 }; Start-Sleep 12; $b2 = AllPriv
  $g = Glass; $pg = PageNote "o3" 'DwGlass.state.files+" file, "+DwGlass.state.pics.length+" ảnh"'; $sd = Note "o4" 'DwGlass.state.files+" file, "+DwGlass.state.pics.length+" ảnh"'
  Check "đổi ảnh của mình 10 lần: chỉ giữ ảnh đang dùng" ((Probe).test_notes.o2 -eq "xong" -and $pg -eq "1 file, 1 ảnh" -and $sd -eq "1 file, 1 ảnh" -and $g -match '"at":"[^"]*own:\d+' -and ($b2 - $a) -lt 120) "trang $pg, thanh bên $sd, RAM $a -> $b2 MB"
  Cmd ('page:(async()=>{' + $mk + 'const f=await mk(),old=ownPicture.done;const q=ownPicture(f);while(ownPicture.done===old)await new Promise(r=>setTimeout(r,1));send({cmd:"glass_picture_remove"});await q;send({cmd:"test_note",key:"o5",value:document.querySelector("#toast").textContent})})()'); Start-Sleep 7; $st = Probe
  $left = @(Get-ChildItem (Split-Path $own) | Where-Object { $_.Name -match "own|moi" }).Count; Check "bỏ ảnh lúc ảnh mới đang cất: không hiện lại, không sót file" ($st.settings.glass_own -eq 0 -and $st.settings.glass_pic -ne "own" -and $left -eq 0) "$($st.settings.glass_pic), còn $left file, $($st.test_notes.o5)"
  # Không gian riêng tư: không thêm được ảnh vào máy.
  $s0 = $st.test.active_space; Cmd ('{"cmd":"close","tab":' + $st.active + '}'); Start-Sleep 1; Cmd '{"cmd":"space_private"}'; Start-Sleep 3; Cmd '{"cmd":"open_settings"}'; Start-Sleep 3; Cmd ('page:(async()=>{' + $mk + 'await ownPicture(await mk());send({cmd:"test_note",key:"pv",value:S.space.profile+" khoá="+document.querySelector(''[data-pic="own"]'').disabled+" "+document.querySelector(".pic-acts").textContent})})()'); Start-Sleep 5; $st = Probe
  Cmd 'page:document.querySelector(".pic-row").scrollIntoView({block:"center",behavior:"instant"})'; Shot "11c-rieng-tu.jpg"; Check "không gian riêng tư: không thêm ảnh vào máy" ($st.test_notes.pv -match "private khoá=true" -and $st.settings.glass_own -eq 0 -and -not (Test-Path $own)) "$($st.test_notes.pv)"
  Cmd ('{"cmd":"space_switch","space":' + $s0 + '}'); Start-Sleep 2; Cmd ('{"cmd":"activate","tab":' + $tn + '}'); Start-Sleep 2
  }
  # Hai cửa sổ: mỗi cửa sổ vẽ theo cỡ của mình, đổi ảnh và sáng tối thì cả hai cùng theo.
  $m0 = (Get-Process Deskway | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB
  Cmd '{"cmd":"new_window"}'; Start-Sleep 7; $st = Probe; $w2 = if ($st.test.cur_win -ne 0) { $st.test.cur_win } else { @($st.test.win_spaces)[0][0] }
  Check "mở cửa sổ thứ hai" ($st.test.windows -eq 2) "$w2"; Start-Sleep 8; "RAM thêm khi có cửa sổ thứ hai: $([int]((Get-Process Deskway | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB - $m0)) MB"
  $a = GlassOf 0; $b2 = GlassOf $w2; Check "hai cửa sổ: cửa sổ nào cũng có kính" ($a -match '"kind":"side","lenses":[1-9]' -and $b2 -match '"kind":"side","lenses":[1-9]') "chính $a | thứ hai $b2"
  ShotAll "12-hai-cua-so.jpg"
  $o = $(if ($run.dark) { "light" } else { "dark" }); Cmd ('{"cmd":"settings","patch":{"glass_pic":"water","theme":"' + $o + '"}}'); Start-Sleep 4
  $a = GlassOf 0; $b2 = GlassOf $w2; Check "đổi ảnh và sáng tối: cả hai cửa sổ cùng theo" ($a -match "water\|$o" -and $b2 -match "water\|$o") "chính $a | thứ hai $b2"; ShotAll "13-hai-cua-so-doi-anh.jpg"
  Cmd ('{"cmd":"close_window","win":' + $w2 + '}'); Start-Sleep 3; $st = Probe; $v = Note "w1" $slab; Check "đóng cửa sổ thứ hai: cửa sổ chính còn nguyên" ($st.test.windows -eq 1 -and $v -eq "khop" -and (Alive "đóng cửa sổ")) "$($st.test.windows) cửa sổ, $v"
  # Phóng to rồi thu lại: ảnh theo cỡ cửa sổ.
  [Q]::ShowWindow($h, 3) | Out-Null; Start-Sleep 3; MoveTo 900 400; Shot "14-phong-to.jpg"; $g = Glass; $r = New-Object Q+RECT; [Q]::GetWindowRect($h, [ref]$r) | Out-Null; $q = Seam "14-phong-to.jpg" (264 + [math]::Max(0, - $r.L) / $scale); Check "phóng to: ảnh liền một mảnh" ($q[0] -le $q[1] * 1.6 + 1.5) "lệch $($q[0]), $($q[1]) $g"
  [Q]::ShowWindow($h, 9) | Out-Null; Start-Sleep 2; $v = Note "w2" $slab; Check "thu lại: kính khớp tab" ($v -eq "khop") $v
  "Lỗi JS thanh bên: $(Note 'errs3' 'JSON.stringify(__dwErrs)')"; Check "Deskway còn chạy" (Alive "cuối bố cục") ""; Kill-Dw
  Get-ChildItem $out -Filter "stderr*" | ForEach-Object { Get-Content $_.FullName | Select-String "panic|FATAL|CHECK|không hiểu|deskway-js" | Select-Object -First 12 | ForEach-Object { "LOG $($_.Line)" } }
}
"GLASS tổng: đúng $script:ok, sai $script:bad"
Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
