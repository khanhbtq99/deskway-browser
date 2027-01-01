# Theme Liquid Glass trên Windows thật: thấu kính WebGL có lên không, kính có nằm đúng dưới tab không, đứng yên có tốn CPU không,
# mất WebGL thì còn kính CSS không, đổi sang theme khác có gỡ sạch không; chụp ảnh từng màn hình.
param([string]$Dir = "dist/Deskway")
. (Join-Path $PSScriptRoot "win-theme-lib.ps1")
# CPU (giây) mọi tiến trình Deskway đã dùng.
function CpuSec { (Get-Process deskway -ErrorAction SilentlyContinue | Measure-Object CPU -Sum).Sum }
function GpuMB { $p = Get-CimInstance Win32_Process -Filter "Name='Deskway.exe'" | Where-Object { $_.CommandLine -match "--type=gpu-process" } | Select-Object -First 1; if ($p) { [math]::Round((Get-Process -Id $p.ProcessId).WorkingSet64 / 1MB) } }
function Glass { Note "g$(Get-Random)" '(()=>{try{return JSON.stringify(DwGlass.state)}catch(e){return "khong co"}})()' }
$slab = '(()=>{const a=document.querySelector(".tab.active"),s=document.querySelector(".lg-slab");if(!a||!s)return "thieu";const x=a.getBoundingClientRect(),y=s.getBoundingClientRect();return Math.max(Math.abs(x.x-y.x),Math.abs(x.y-y.y),Math.abs(x.width-y.width),Math.abs(x.height-y.height))<1?"khop":"lech "+[x.x-y.x,x.y-y.y,x.width-y.width,x.height-y.height]})()'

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
  Cmd '{"cmd":"open_settings"}'; Start-Sleep 3; Cmd 'page:document.querySelector(".looks").scrollIntoView({block:"center",behavior:"instant"})'; Start-Sleep 2; Shot "6-cai-dat.jpg"
  Cmd ('{"cmd":"activate","tab":' + $wk + '}'); Start-Sleep 2; Ui '__dw.toggleDesk()'; Start-Sleep 3; Shot "7-mat-ban.jpg"; Ui 'closeDesk()'; Start-Sleep 2
  Cmd '{"cmd":"settings","patch":{"compact":true}}'; Start-Sleep 2; [Q]::SetForegroundWindow($h) | Out-Null; [System.Windows.Forms.SendKeys]::SendWait("^l"); Start-Sleep 2; [System.Windows.Forms.SendKeys]::SendWait("ha noi"); Start-Sleep 3; Shot "8-thanh-lenh-noi.jpg"; [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
  Cmd '{"cmd":"settings","patch":{"compact":false,"bar_top":true}}'; Start-Sleep 4; MoveTo 900 300; "Kính khi thanh địa chỉ ở trên: $(Glass)"; Shot "9-thanh-dia-chi-tren.jpg"
  Cmd '{"cmd":"settings","patch":{"bar_top":false,"sidebar_icons":true}}'; Start-Sleep 3; MoveTo 900 300; Shot "10-cot-bieu-tuong.jpg"; Cmd '{"cmd":"settings","patch":{"sidebar_icons":false}}'; Start-Sleep 2
  $v = Note "s9" $slab; Check "sau mọi lần đổi bố cục kính vẫn khớp tab" ($v -eq "khop") $v
  # Mất WebGL giữa chừng (trình điều khiển hình lỗi): kính CSS thay chỗ.
  Ui '(()=>{const c=[...document.querySelectorAll("body>canvas")].pop();c&&c.getContext("webgl").getExtension("WEBGL_lose_context").loseContext()})()'; Start-Sleep 2
  $g = Glass; Check "mất WebGL thì về kính CSS" ($g -match '"broken":true' -and $g -match '"lenses":0') $g; Shot "11-khong-webgl.jpg"
  "Lỗi JS thanh bên: $(Note 'errs' 'JSON.stringify(__dwErrs)')"
  Check "Deskway còn chạy" (Alive "cuối bài") ""
  Kill-Dw
  Get-ChildItem $out -Filter "stderr*" | ForEach-Object { Get-Content $_.FullName | Select-String "panic|FATAL|CHECK|không hiểu|deskway-js" | Select-Object -First 12 | ForEach-Object { "LOG $($_.Line)" } }
}
"GLASS tổng: đúng $script:ok, sai $script:bad"
Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
