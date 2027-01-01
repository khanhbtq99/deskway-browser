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
"GLASS tổng: đúng $script:ok, sai $script:bad"
Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
