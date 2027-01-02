# Bốn điểm giao diện Khánh báo trên 0.2.298:
# 1-3 chỉ ở theme kính: biểu tượng trang, đảo tab nhìn ra đầu cuối, ô ghim; Frost và Calm phải giữ nguyên (so với bản 0.2.298 đã đăng).
# 4 ở mọi theme: sau khi trả lời thẻ hỏi lưu mật khẩu (Lưu, Không, Không bao giờ) vẫn còn nút chìa khoá để đổi ý. Bấm bằng chuột thật.
param([string]$Dir = "dist/Deskway")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Q10 {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, int d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool r);
}
"@
[Q10]::SetProcessDPIAware() | Out-Null
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { "Không đổi được độ phân giải: $_" }
$root = (Resolve-Path ci).Path
$server = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList @((Resolve-Path ci/slow-server.py).Path, "8798", $root)
$base = "http://127.0.0.1:8798/test-pages/dot10"
$script:ok = 0; $script:bad = 0
$script:ww = 1500; $script:wh = 860
function Check($name, $cond, $info) { if ($cond) { $script:ok++; "DOT10 OK   $name $info" } else { $script:bad++; "DOT10 SAI  $name $info" } }
function Cmd($line) { Add-Content -Path (Join-Path $out "cmds.jsonl") -Value $line -Encoding utf8; Start-Sleep -Milliseconds 450 }
function Probe {
  $f = Join-Path $out "state.json"; Remove-Item $f -ErrorAction SilentlyContinue; Cmd "probe"
  for ($i = 0; $i -lt 40 -and -not (Test-Path $f); $i++) { Start-Sleep -Milliseconds 100 }
  Start-Sleep -Milliseconds 100; Get-Content $f -Raw -Encoding utf8 -ErrorAction SilentlyContinue | ConvertFrom-Json
}
function Tabs($st) { $l = @(); foreach ($it in $st.space.items) { if ($it.kind -eq "tab") { $l += $it.tab } else { foreach ($t in $it.tabs) { $l += $t } } }; $l }
function Launch($exe, $urls) {
  $env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_WAIT = "1800"; $env:DESKWAY_SELFTEST_URLS = $urls
  Remove-Item (Join-Path $out "cmds.jsonl") -ErrorAction SilentlyContinue
  $script:err = Join-Path $out "stderr-$(Get-Random).txt"
  $script:p = Start-Process -PassThru -FilePath $exe -RedirectStandardError $script:err
  Start-Sleep 18; $script:p.Refresh(); $script:h = $script:p.MainWindowHandle
  [Q10]::ShowWindow($script:h, 1) | Out-Null
  [Q10]::MoveWindow($script:h, 20, 20, $script:ww, $script:wh, $true) | Out-Null
  [Q10]::SetForegroundWindow($script:h) | Out-Null; Start-Sleep 2
}
function Kill-Dw { Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 3 }
function ShotWin($name) {
  $f = Join-Path $out $name
  try { $bmp = New-Object System.Drawing.Bitmap $script:ww, $script:wh; $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen(20, 20, 0, 0, $bmp.Size); $bmp.Save($f, [System.Drawing.Imaging.ImageFormat]::Jpeg); $g.Dispose(); $bmp.Dispose() } catch { return }
  "BEGIN-IMAGE dot10-$name"; [Convert]::ToBase64String([IO.File]::ReadAllBytes($f)); "END-IMAGE"
}
function NoteUi($key, $js) {
  Cmd ('ui:send({cmd:"test_note",key:"' + $key + '",value:""})')
  Cmd ('ui:(()=>{let v;try{v=String(' + $js + ')}catch(e){v="err "+e}send({cmd:"test_note",key:"' + $key + '",value:v})})()')
  Start-Sleep -Milliseconds 300; (Probe).test_notes.$key
}
function ClickAt($pt) { [Q10]::SetForegroundWindow($script:h) | Out-Null; [Q10]::SetCursorPos($pt[0], $pt[1]) | Out-Null; Start-Sleep -Milliseconds 250; [Q10]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 70; [Q10]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 1.2 }
. (Join-Path $PSScriptRoot "win-card-click.ps1")
function ClickSel($sel) { $pt = Get-DwCardButtonPoint $sel; if ($pt) { ClickAt $pt; return $true }; return $false }

# Kiểu đã tính xong của các phần cần giữ nguyên ở Frost và Calm (và cần đổi ở theme kính).
$styleJs = '(()=>{const P=["background-color","background-image","box-shadow","padding","margin","border-left","border-radius","height"];const f=(s,p)=>{const e=document.querySelector(s);if(!e)return s+": không có";const c=getComputedStyle(e);return s+": "+(p||P).map(k=>c.getPropertyValue(k)).join(" | ")};return [f(".island"),f(".sub-islands .island"),f(".island .tabs"),f(".island-head"),f(".island-head .dot"),f(".pin"),f(".pin img"),f(".tab .fav img"),f(".pinned",["gap","margin-top"])].join(" ## ")})()'
$gapJs = '(()=>{const t=document.querySelector("#top").getBoundingClientRect(),p=document.querySelector(".pinned").getBoundingClientRect();return Math.round(p.top-t.bottom)+" (dải trên cao "+Math.round(t.height)+")"})()'
$solidJs = '(()=>{const bg=(s)=>{const e=document.querySelector(s);if(!e)return "không có";const c=getComputedStyle(e);return c.backgroundColor+" / "+c.boxShadow.slice(0,60)};return "đảo: "+bg(".island")+" ## đảo con: "+bg(".sub-islands .island")+" ## ô ghim: "+bg(".pin")+" ## biểu tượng: "+getComputedStyle(document.querySelector(".tab .fav img")||document.body).boxShadow})()'
$keyJs = '(()=>{const k=$("#bar-key");return k?(!k.hidden)+" "+(k.dataset.after||"-")+" trong "+(k.ownerDocument===document?"thanh bên":"thanh trên"):"không có"})()'

# Dựng cùng một cảnh: hai ô ghim, đảo "MXH" 2 tab, một tab lẻ ngay dưới, đảo "Việc" có đảo con, và một trang không có biểu tượng.
function Scene($exe, $label, $look, $theme, $barTop) {
  $env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "dot10-$label-$look-$theme"
  $urls = (("a", "b", "c", "d", "e", "f", "g", "h") | ForEach-Object { "$base/$_.html" }) -join " "
  Launch $exe $urls
  Cmd ('{"cmd":"settings","patch":{"look":"' + $look + '","theme":"' + $theme + '","bar_top":' + $(if ($barTop) { "true" } else { "false" }) + '}}'); Start-Sleep 4
  $ids = @(Tabs (Probe) | ForEach-Object { $_.id })
  if ($ids.Count -lt 8) { "  ($label $look $theme) chỉ mở được $($ids.Count) tab"; return $null }
  Cmd ('{"cmd":"pin","tab":' + $ids[5] + ',"on":true}'); Cmd ('{"cmd":"pin","tab":' + $ids[6] + ',"on":true}'); Start-Sleep 1
  Cmd ('{"cmd":"group","tabs":[' + $ids[0] + ',' + $ids[1] + '],"name":"MXH"}'); Start-Sleep 1
  Cmd ('{"cmd":"group","tabs":[' + $ids[3] + ',' + $ids[7] + '],"name":"Việc"}'); Start-Sleep 1
  Cmd ('{"cmd":"group","tabs":[' + $ids[4] + '],"name":"Con"}'); Start-Sleep 1
  $st = Probe
  $viec = ($st.space.items | Where-Object { $_.kind -ne "tab" -and $_.name -eq "Việc" } | Select-Object -First 1).id
  $con = ($st.space.items | Where-Object { $_.kind -ne "tab" -and $_.name -eq "Con" } | Select-Object -First 1).id
  if ($viec -and $con) { Cmd ('{"cmd":"island_parent","island":' + $con + ',"parent":' + $viec + '}') }
  Cmd ('{"cmd":"activate","tab":' + $ids[0] + '}'); Start-Sleep 3
  [Q10]::SetCursorPos(900, 500) | Out-Null; Start-Sleep 1
  @{ ids = $ids; viec = $viec }
}

$out = Join-Path $env:RUNNER_TEMP "dot10"; New-Item -ItemType Directory -Force $out | Out-Null
Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"

# ----- Bản 0.2.298 đã đăng: kiểu của Frost và Calm để so, và ảnh "trước" của theme kính. -----
$before = @{}
try {
  $zip = Join-Path $env:RUNNER_TEMP "dw298.zip"; $dst = Join-Path $env:RUNNER_TEMP "dw298"
  Invoke-WebRequest -UseBasicParsing -Uri "https://github.com/khanhbtq99/deskway-browser/releases/download/v0.2.298/Deskway-windows-x64.zip" -OutFile $zip
  Expand-Archive -Force $zip $dst
  $old = (Get-ChildItem -Recurse -Filter Deskway.exe $dst | Select-Object -First 1).FullName
  foreach ($c in @(@("frost", "dark"), @("calm", "dark"), @("frost", "light"), @("calm", "light"), @("glass", "dark"), @("glass", "light"))) {
    $s = Scene $old "cu" $c[0] $c[1] $true
    if ($s) {
      $before["$($c[0])-$($c[1])"] = NoteUi "st" $styleJs
      if ($c[0] -eq "glass") { ShotWin "truoc-$($c[0])-$($c[1]).jpg"; "TRƯỚC $($c[0]) $($c[1]): khoảng trống trên ô ghim $(NoteUi 'gap' $gapJs)" }
    }
    Kill-Dw
  }
} catch { "BẢN 0.2.298: không chạy được ($_)" }

# ----- Bản này -----
foreach ($c in @(@("glass", "dark", $true), @("glass", "light", $true), @("glass", "dark", $false), @("frost", "dark", $true), @("calm", "dark", $true), @("frost", "light", $true), @("calm", "light", $true))) {
  $look = $c[0]; $theme = $c[1]; $top = $c[2]
  $tag = "$look-$theme$(if (-not $top) { '-thanh-ben' })"
  $s = Scene $exe "moi" $look $theme $top
  if (-not $s) { Check "$tag dựng cảnh" $false ""; Kill-Dw; continue }
  $st = NoteUi "st" $styleJs
  if ($look -eq "glass") {
    $v = NoteUi "solid" $solidJs
    Check "$tag đảo, đảo con và ô ghim có tấm nền riêng" ($v -match "^đảo: rgba\(\d+, \d+, \d+, 0\.\d+\)" -and $v -match "đảo con: rgba\(\d+, \d+, \d+, 0\.\d+\)" -and $v -match "ô ghim: rgba\(\d+, \d+, \d+, 0\.\d+\)") $v
    if ($theme -eq "dark") { Check "$tag biểu tượng trang có miếng lót bo tròn đều" ($v -match "biểu tượng: .*0px 0px 0px 2px") $v }
    "SAU $tag: khoảng trống trên ô ghim $(NoteUi 'gap' $gapJs)"
    ShotWin "sau-$tag.jpg"
    if ($s.viec) { Cmd ('{"cmd":"collapse","island":' + $s.viec + ',"collapsed":true}'); Start-Sleep 2; ShotWin "sau-$tag-thu-gon.jpg"; Cmd ('{"cmd":"collapse","island":' + $s.viec + ',"collapsed":false}'); Start-Sleep 1 }
  } else {
    $k = "$look-$theme"
    if ($before.ContainsKey($k)) { Check "$tag giữ nguyên như 0.2.298 (đảo, ô ghim, biểu tượng)" ($st -eq $before[$k]) "$(if ($st -ne $before[$k]) { "cũ: $($before[$k]) || mới: $st" })" }
    else { "  $tag: không có số của bản cũ để so" }
    if ($theme -eq "dark") { ShotWin "sau-$tag.jpg" }
  }
  Kill-Dw
}

# ----- Tỉ lệ 125% như máy Khánh (giả lập), theme kính tối, thanh địa chỉ ở trên. -----
$env:DESKWAY_CHROMIUM_FLAGS = "--force-device-scale-factor=1.25"; $script:ww = 1750; $script:wh = 963
$s = Scene $exe "125" "glass" "dark" $true
if ($s) { ShotWin "sau-glass-dark-125.jpg"; "SAU 125%: khoảng trống trên ô ghim $(NoteUi 'gap' $gapJs)" }
Kill-Dw
$env:DESKWAY_CHROMIUM_FLAGS = ""; $script:ww = 1500; $script:wh = 860

# ----- Nút chìa khoá: trả lời thẻ hỏi lưu mật khẩu rồi đổi ý, bằng chuột thật. Trang đăng nhập thử cục bộ, không mật khẩu thật. -----
function LoginCardId { NoteUi "lc" 'String((S.prompts||[]).filter(p=>p.kind==="login").map(p=>p.id).join(","))' }
function OpenLogin($q) {
  Cmd '{"cmd":"password_remove","host":"127.0.0.1","user":"nguoi-moi"}'; Start-Sleep 0.5
  Cmd ('{"cmd":"new","url":"http://127.0.0.1:8798/login-site/save.html?' + $q + '"}')
  for ($i = 0; $i -lt 15 -and -not (LoginCardId); $i++) { Start-Sleep 1 }
  LoginCardId
}
foreach ($look in "glass", "frost", "calm") {
  $env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "dot10-khoa-$look"
  Launch $exe "$base/a.html"
  Cmd ('{"cmd":"settings","patch":{"look":"' + $look + '","theme":"dark","bar_top":false}}'); Start-Sleep 3
  $id = OpenLogin $look
  Check "$look có thẻ hỏi lưu mật khẩu" ([bool]$id) "thẻ $id"
  if (-not $id) { Kill-Dw; continue }
  $clicked = ClickSel "#cards [data-act=login-no]"
  $k = NoteUi "k1" $keyJs
  Check "$look bấm Không: còn chìa khoá để hỏi lại" ($clicked -and $k -match "^true later") $k
  if ($look -eq "glass") { ShotWin "khoa-1-sau-khi-bam-khong.jpg" }
  $clicked = ClickSel "#bar-key"
  $id2 = LoginCardId
  Check "$look bấm chìa khoá: thẻ hỏi lưu hiện lại" ($clicked -and [bool]$id2) "thẻ $id2"
  if ($look -ne "glass") { Kill-Dw; continue }

  $clicked = ClickSel "#cards [data-act=login-never]"
  $st = Probe; $k = NoteUi "k2" $keyJs
  Check "bấm Không bao giờ: trang vào danh sách, vẫn còn chìa khoá" ($clicked -and (@($st.settings.never_save_passwords) -contains "127.0.0.1") -and $k -match "^true never") "$k, danh sách: $(@($st.settings.never_save_passwords) -join ',')"
  $clicked = ClickSel "#bar-key"
  $id3 = LoginCardId
  Check "đổi ý sau Không bao giờ: bấm chìa khoá thì hỏi lại" ($clicked -and [bool]$id3) "thẻ $id3"
  $clicked = ClickSel "#cards [data-act=login-save]"
  Start-Sleep 1; $st = Probe; $k = NoteUi "k3" $keyJs
  Check "chọn Lưu sau khi đổi ý: bỏ trang khỏi danh sách không bao giờ, chìa khoá thành đã lưu" ($clicked -and -not (@($st.settings.never_save_passwords) -contains "127.0.0.1") -and $k -match "^true saved") "$k, danh sách: $(@($st.settings.never_save_passwords) -join ',')"
  $clicked = ClickSel "#bar-key"
  $v = NoteUi "ks" '(()=>{const c=$("#cards .key-saved");return c?c.textContent.replace(/\s+/g," ").trim():"không có"})()'
  Check "bấm chìa khoá sau khi lưu: thẻ nhỏ báo đã lưu, có tên đăng nhập, không có mật khẩu" ($clicked -and $v -match "127\.0\.0\.1" -and $v -match "nguoi-moi" -and $v -notmatch "mat-khau-moi") $v
  ShotWin "khoa-2-da-luu.jpg"
  $clicked = ClickSel "#bar-key"
  $v = NoteUi "ks2" '(!!$("#cards .key-saved"))'
  Check "bấm chìa khoá lần nữa: thẻ đóng" ($clicked -and $v -eq "false") $v

  # Thanh địa chỉ ở trên trang: chìa khoá theo lên dải trên và vẫn bấm được.
  Cmd '{"cmd":"settings","patch":{"bar_top":true}}'; Start-Sleep 4
  $k = NoteUi "k4" $keyJs
  $clicked = ClickSel "#bar-key"
  $v = NoteUi "ks3" '(!!$("#cards .key-saved"))'
  Check "thanh địa chỉ ở trên: chìa khoá hiện ở dải trên và bấm được" ($k -match "^true saved trong thanh trên" -and $clicked -and $v -eq "true") "$k, thẻ $v"
  ShotWin "khoa-3-thanh-tren.jpg"
  $clicked = ClickSel "#cards [data-act=key-manage]"
  Start-Sleep 2; $st = Probe
  Check "nút Quản lý mật khẩu mở trang Cài đặt" ($clicked -and "$($st.activeUrl)$($st.active_url)" -match "settings") "$($st.activeUrl)$($st.active_url)"
  Kill-Dw
}

Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
"DOT10 tổng: $($script:ok) đạt, $($script:bad) sai"
if ($script:bad -gt 0) { exit 1 }
exit 0
