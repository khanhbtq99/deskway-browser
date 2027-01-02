# Kéo tab từ thanh bên vào trang bằng chuột thật để chia màn hình, ở cả ba theme.
# Trước đây mọi bài thử chia màn hình đều gửi lệnh "split" thẳng, nên không bài nào bắt được lỗi ở đường kéo thả.
param([string]$Dir = "dist/Deskway")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Q9 {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, int d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool r);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  public struct RECT { public int L, T, R, B; }
}
"@
[Q9]::SetProcessDPIAware() | Out-Null
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { "Không đổi được độ phân giải: $_" }
$www = (Resolve-Path ci/test-pages).Path
$server = Start-Process -PassThru -WindowStyle Hidden -FilePath python -ArgumentList @((Resolve-Path ci/slow-server.py).Path, "8796", $www)
$base = "http://127.0.0.1:8796"
$script:ok = 0; $script:bad = 0
$script:sc = 1.0; $script:ww = 1500; $script:wh = 860
function Check($name, $cond, $info) { if ($cond) { $script:ok++; "DOT9 OK   $name $info" } else { $script:bad++; "DOT9 SAI  $name $info" } }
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
  [Q9]::ShowWindow($script:h, 1) | Out-Null
  [Q9]::MoveWindow($script:h, 20, 20, $script:ww, $script:wh, $true) | Out-Null
  [Q9]::SetForegroundWindow($script:h) | Out-Null; Start-Sleep 2
}
function Kill-Dw { Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 3 }
# Toạ độ màn hình của hàng tab (DIP = điểm ảnh, máy thử ở 100%).
function RowPoint($tab) {
  $k = "row$(Get-Random)"
  Cmd ('ui:(()=>{const b=document.querySelector(''.list [data-tab="' + $tab + '"] .title'')||document.querySelector(''[data-tab="' + $tab + '"]'');const r=b&&b.getBoundingClientRect();send({cmd:"test_note",key:"' + $k + '",value:r?JSON.stringify([r.x+Math.min(40,r.width/2),r.y+r.height/2]):""})})()')
  $st = Probe; $v = $st.test_notes.$k
  if (-not $v) { return $null }
  $a = $v | ConvertFrom-Json
  $sb = $st.sidebar_screen
  if ($sb) { return , @([int](($sb[0] + $a[0]) * $script:sc), [int](($sb[1] + $a[1]) * $script:sc)) }
  $r = New-Object Q9+RECT; [Q9]::GetWindowRect($h, [ref]$r) | Out-Null
  , @([int]($r.L + (8 + $a[0]) * $script:sc), [int]($r.T + (8 + $a[1]) * $script:sc))
}
# Cú kéo như tay người: nhấn, nhích vài điểm ảnh cho trình duyệt nhận là kéo, đưa dần sang trang, dừng một chút rồi thả.
function DragTo($from, $x, $y, $redraw = "") {
  [Q9]::SetCursorPos($from[0], $from[1]) | Out-Null; Start-Sleep -Milliseconds 300
  [Q9]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 150
  # Danh sách tab được vẽ lại lúc chuột đang giữ mà chưa nhích (máy thật có nhiều tab thì chuyện này thường xuyên).
  if ($redraw) { Cmd $redraw; Start-Sleep 1.5 }
  for ($i = 1; $i -le 6; $i++) { [Q9]::SetCursorPos($from[0] + 3 * $i, $from[1] + $i) | Out-Null; Start-Sleep -Milliseconds 40 }
  $n = 30
  for ($i = 1; $i -le $n; $i++) {
    $cx = [int]($from[0] + 18 + ($x - $from[0] - 18) * $i / $n); $cy = [int]($from[1] + 6 + ($y - $from[1] - 6) * $i / $n)
    [Q9]::SetCursorPos($cx, $cy) | Out-Null; Start-Sleep -Milliseconds 35
  }
  for ($i = 0; $i -lt 6; $i++) { [Q9]::SetCursorPos($x + ($i % 2), $y) | Out-Null; Start-Sleep -Milliseconds 100 }
  [Q9]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 2
}
# Một lượt: mở 3 trang, kéo trang thứ hai vào nửa phải (và nửa trái) của trang đang xem.
function DragRound($exe, $label, $look, [switch]$Count) {
  $env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "dot9-$label-$look"
  Launch $exe "$base/dot8-link.html?a $base/dot8-link.html?b $base/dot8-link.html?c"
  if ($look) { Cmd ('{"cmd":"settings","patch":{"look":"' + $look + '"}}'); Start-Sleep 3 }
  $st = Probe
  $tabs = @(Tabs $st)
  $act = $st.active
  $other = ($tabs | Where-Object { $_.id -ne $act } | Select-Object -First 1).id
  $a = $st.active_view; $r = New-Object Q9+RECT; [Q9]::GetWindowRect($h, [ref]$r) | Out-Null
  $res = @()
  foreach ($side in "phai", "trai") {
    Cmd '{"cmd":"unsplit"}'; Start-Sleep 1
    $st = Probe; $act = $st.active; $a = $st.active_view
    $other = (Tabs $st | Where-Object { $_.id -ne $act } | Select-Object -First 1).id
    $from = RowPoint $other
    if (-not $from -or -not $a) { $res += "${side}: không đo được hàng tab"; if ($Count) { Check "$label $look kéo sang $side" $false "không đo được hàng tab (tab $other, trang $($a -join ','))" }; continue }
    $fx = if ($side -eq "phai") { 0.85 } else { 0.15 }
    $tx = [int]($r.L + $a[0] + $a[2] * $fx); $ty = [int]($r.T + $a[1] + $a[3] * 0.5)
    DragTo $from $tx $ty
    $st = Probe
    $sp = @($st.split)
    $good = ($sp.Count -eq 2 -and ($sp -contains $other) -and ($sp -contains $act))
    $want = if ($side -eq "phai") { $sp.Count -eq 2 -and $sp[1] -eq $other } else { $sp.Count -eq 2 -and $sp[0] -eq $other }
    $log = (Select-String -Path $script:err -Pattern 'deskway-drag|tab_drag' -ErrorAction SilentlyContinue | Select-Object -Last 3 | ForEach-Object { $_.Line }) -join ' / '
    $info = "kéo tab $other từ ($($from -join ',')) tới ($tx,$ty): chia=[$($sp -join ',')] | $log"
    $res += "$side $(if ($good) { 'CHIA ĐƯỢC' } else { 'KHÔNG CHIA' }) $info"
    if ($Count) { Check "$label $look kéo sang $side thì chia màn hình" ($good -and $want) $info }
  }
  if ($Count) {
    $shot = Join-Path $env:RUNNER_TEMP "dot9-$look.png"
    try { $bmp = New-Object System.Drawing.Bitmap 1500, 860; $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen(20, 20, 0, 0, $bmp.Size); $bmp.Save($shot); $g.Dispose(); $bmp.Dispose() } catch {}
  }
  Kill-Dw
  $res
}

$out = Join-Path $env:RUNNER_TEMP "dot9"; New-Item -ItemType Directory -Force $out | Out-Null
Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"

"===== bản này, ba theme ====="
foreach ($look in "frost", "calm", "glass") { DragRound $exe "nay" $look -Count }

# ----- Các cách kéo khác: tab đang ngủ, tab ghim, tab trong đảo, thanh địa chỉ ở trên, thanh bên bên phải. -----
function DragOnce($name, $other, $redraw = "") {
  Start-Sleep 1
  $st = Probe; $act = $st.active; $a = $st.active_view
  $r = New-Object Q9+RECT; [Q9]::GetWindowRect($h, [ref]$r) | Out-Null
  $from = RowPoint $other
  if (-not $from -or -not $a) { Check "kéo: $name" $false "không đo được (tab $other, trang $($a -join ','))"; return }
  $tx = [int]($r.L + ($a[0] + $a[2] * 0.8) * $script:sc); $ty = [int]($r.T + ($a[1] + $a[3] * 0.5) * $script:sc)
  DragTo $from $tx $ty $redraw
  $sp = @((Probe).split)
  $log = (Select-String -Path $script:err -Pattern 'deskway-drag' -ErrorAction SilentlyContinue | Select-Object -Last 2 | ForEach-Object { $_.Line }) -join ' / '
  Check "kéo: $name" ($sp.Count -ge 2 -and ($sp -contains $other)) "tab $other từ ($($from -join ',')) tới ($tx,$ty), trang đang xem ${act}: chia=[$($sp -join ',')] | $log"
  Cmd '{"cmd":"unsplit"}'; Start-Sleep 1
}
foreach ($look in "glass", "frost") {
  $env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "dot9-kieu-$look"
  Launch $exe "$base/dot8-link.html?a $base/dot8-link.html?b $base/dot8-link.html?c $base/dot8-link.html?d $base/dot8-link.html?e $base/dot8-link.html?f"
  Cmd ('{"cmd":"settings","patch":{"look":"' + $look + '"}}'); Start-Sleep 3
  $ids = @(Tabs (Probe) | ForEach-Object { $_.id })
  "Tab: $($ids -join ',')"
  Cmd ('{"cmd":"activate","tab":' + $ids[0] + '}'); Start-Sleep 1
  Cmd ('{"cmd":"sleep","tab":' + $ids[1] + '}'); Start-Sleep 2
  DragOnce "$look tab đang ngủ" $ids[1]
  Cmd ('{"cmd":"activate","tab":' + $ids[0] + '}'); Start-Sleep 1
  Cmd ('{"cmd":"pin","tab":' + $ids[2] + ',"on":true}'); Start-Sleep 2
  DragOnce "$look tab ghim" $ids[2]
  Cmd ('{"cmd":"activate","tab":' + $ids[0] + '}'); Start-Sleep 1
  Cmd ('{"cmd":"group","tabs":[' + $ids[3] + '],"name":"Dao"}'); Start-Sleep 2
  DragOnce "$look tab trong đảo" $ids[3]
  Cmd ('{"cmd":"activate","tab":' + $ids[0] + '}'); Start-Sleep 1
  Cmd '{"cmd":"settings","patch":{"bar_top":true}}'; Start-Sleep 4
  DragOnce "$look thanh địa chỉ ở trên" $ids[4]
  Cmd '{"cmd":"settings","patch":{"bar_top":false,"sidebar_right":true}}'; Start-Sleep 4
  Cmd ('{"cmd":"activate","tab":' + $ids[0] + '}'); Start-Sleep 1
  DragOnce "$look thanh bên bên phải" $ids[4]
  Cmd '{"cmd":"settings","patch":{"sidebar_right":false}}'; Start-Sleep 3
  Cmd ('{"cmd":"activate","tab":' + $ids[0] + '}'); Start-Sleep 1
  DragOnce "$look danh sách vẽ lại lúc đang giữ chuột" $ids[4] ('{"cmd":"sleep","tab":' + $ids[5] + '}')
  Kill-Dw
}

# ----- Tỉ lệ 125% như màn hình Khánh (giả bằng cờ của Chromium), cửa sổ khoảng 1400x770 điểm ảnh CSS. -----
$env:DESKWAY_CHROMIUM_FLAGS = "--force-device-scale-factor=1.25"
$script:sc = 1.25; $script:ww = 1750; $script:wh = 963
foreach ($look in "glass", "frost") {
  $env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "dot9-125-$look"
  Launch $exe "$base/dot8-link.html?a $base/dot8-link.html?b $base/dot8-link.html?c $base/dot8-link.html?d"
  Cmd ('{"cmd":"settings","patch":{"look":"' + $look + '"}}'); Start-Sleep 3
  $ids = @(Tabs (Probe) | ForEach-Object { $_.id })
  "125%: tab $($ids -join ','), thanh bên $((Probe).sidebar_screen -join ','), trang $((Probe).active_view -join ',')"
  Cmd ('{"cmd":"activate","tab":' + $ids[0] + '}'); Start-Sleep 1
  DragOnce "125% $look tab thường" $ids[1]
  Cmd ('{"cmd":"activate","tab":' + $ids[0] + '}'); Start-Sleep 1
  Cmd ('{"cmd":"sleep","tab":' + $ids[2] + '}'); Start-Sleep 2
  DragOnce "125% $look tab đang ngủ" $ids[2]
  Cmd ('{"cmd":"activate","tab":' + $ids[0] + '}'); Start-Sleep 1
  Cmd ('{"cmd":"pin","tab":' + $ids[3] + ',"on":true}'); Start-Sleep 2
  DragOnce "125% $look tab ghim" $ids[3]
  Cmd ('{"cmd":"activate","tab":' + $ids[0] + '}'); Start-Sleep 1
  DragOnce "125% $look danh sách vẽ lại lúc đang giữ chuột" $ids[1] ('{"cmd":"sleep","tab":' + $ids[3] + '}')
  Kill-Dw
}
$env:DESKWAY_CHROMIUM_FLAGS = ""; $script:sc = 1.0; $script:ww = 1500; $script:wh = 860

# ----- Cùng cú kéo có vẽ lại giữa chừng trên bản 0.2.292 đã đăng (chỉ để so, không tính đạt/sai). -----
try {
  $zip = Join-Path $env:RUNNER_TEMP "dw-292.zip"; $dst = Join-Path $env:RUNNER_TEMP "dw-292"
  Invoke-WebRequest -UseBasicParsing -Uri "https://github.com/khanhbtq99/deskway-browser/releases/download/v0.2.292/Deskway-windows-x64.zip" -OutFile $zip
  Expand-Archive -Force $zip $dst
  $old = (Get-ChildItem -Recurse -Filter Deskway.exe $dst | Select-Object -First 1).FullName
  foreach ($look in "glass", "frost") {
    $env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "dot9-292-$look"
    Launch $old "$base/dot8-link.html?a $base/dot8-link.html?b $base/dot8-link.html?c"
    Cmd ('{"cmd":"settings","patch":{"look":"' + $look + '"}}'); Start-Sleep 3
    $ids = @(Tabs (Probe) | ForEach-Object { $_.id })
    Cmd ('{"cmd":"activate","tab":' + $ids[0] + '}'); Start-Sleep 1
    $b0 = $script:ok; $b1 = $script:bad
    $r = DragOnce "0.2.292 $look vẽ lại lúc đang giữ chuột" $ids[1] ('{"cmd":"sleep","tab":' + $ids[2] + '}')
    $script:ok = $b0; $script:bad = $b1
    $r | ForEach-Object { "BẢN 0.2.292: $_" }
    Kill-Dw
  }
} catch { "BẢN 0.2.292: không chạy được ($_)" }

# ----- Menu: hàng không chèn lên nhau khi nhãn xuống dòng; menu bo góc ở cửa sổ con không lộ khung vuông (ảnh để xem bằng mắt). -----
function ShotWin($name) {
  $f = Join-Path $out $name
  try { $bmp = New-Object System.Drawing.Bitmap 1500, 860; $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen(20, 20, 0, 0, $bmp.Size); $bmp.Save($f, [System.Drawing.Imaging.ImageFormat]::Jpeg); $g.Dispose(); $bmp.Dispose() } catch { return }
  "BEGIN-IMAGE dot9-$name"; [Convert]::ToBase64String([IO.File]::ReadAllBytes($f)); "END-IMAGE"
}
function NoteUi($key, $js) {
  Cmd ('ui:send({cmd:"test_note",key:"' + $key + '",value:""})')
  Cmd ('ui:(()=>{let v;try{v=String(' + $js + ')}catch(e){v="err "+e}send({cmd:"test_note",key:"' + $key + '",value:v})})()')
  (Probe).test_notes.$key
}
# Hàng nào có đáy thấp hơn đỉnh hàng kế tiếp (chèn lên nhau) trong menu ở tài liệu d.
$overlapJs = '((d)=>{const m=menu;if(!m||m.hidden)return "không mở";const b=[...m.querySelectorAll(":scope > button, :scope button")].filter(x=>x.offsetParent);let bad=[];for(let i=0;i+1<b.length;i++){const a=b[i].getBoundingClientRect(),c=b[i+1].getBoundingClientRect();if(Math.abs(a.left-c.left)<2&&c.top<a.bottom-0.5)bad.push(b[i].textContent.trim().slice(0,24))}return b.length+" hàng, rộng "+Math.round(m.getBoundingClientRect().width)+", chèn: "+(bad.join(" | ")||"không")})'
foreach ($lang in "vi", "en") {
  foreach ($look in "glass", "frost", "calm") {
    $env:DESKWAY_PROFILE = Join-Path $env:RUNNER_TEMP "dot9-menu-$look-$lang"
    Launch $exe "$base/dot8-link.html?a $base/dot8-link.html?b"
    Cmd ('{"cmd":"settings","patch":{"look":"' + $look + '","language":"' + $lang + '","sidebar_width":220}}'); Start-Sleep 3
    $st = Probe; $act = $st.active
    $pt = RowPoint $act
    if ($pt) {
      [Q9]::SetCursorPos($pt[0], $pt[1]) | Out-Null; Start-Sleep -Milliseconds 300
      [Q9]::mouse_event(8, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [Q9]::mouse_event(16, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 1.5
      $v = NoteUi "ov" ($overlapJs + '(document)')
      Check "menu tab ($look, $lang, thanh bên 220): hàng không chèn lên nhau" ("$v" -match "chèn: không$") "$v"
      ShotWin "menu-tab-$look-$lang.jpg"
      [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
    } else { Check "menu tab ($look, $lang)" $false "không đo được hàng tab" }
    if ($lang -eq "vi") {
      # Menu ở thanh địa chỉ trên trang: hiện trong cửa sổ con riêng, cùng loại cửa sổ với menu tiện ích trong ảnh của Khánh.
      Cmd '{"cmd":"settings","patch":{"bar_top":true}}'; Start-Sleep 4
      Cmd 'ui:(()=>{const p=POPS["dw-top"];const b=p&&p.doc.getElementById("bar");if(!b)return;const r=b.getBoundingClientRect();b.dispatchEvent(new MouseEvent("contextmenu",{bubbles:true,cancelable:true,clientX:r.left+60,clientY:r.top+r.height/2,view:p.win}))})()'; Start-Sleep 1.5
      ShotWin "menu-bar-thanh-tren-$look.jpg"
      $pop = (Probe).pops | Where-Object { $_.name -eq "dw-menu" } | Select-Object -First 1
      Check "menu ở thanh trên ($look): hiện trong cửa sổ con" ($pop.visible) "cửa sổ con $($pop.screen -join ',')"
      [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
    }
    Kill-Dw
  }
}

$env:DESKWAY_CHROMIUM_FLAGS = ""
Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
"DOT9 tổng: $($script:ok) đạt, $($script:bad) sai"
if ($script:bad -gt 0) { exit 1 }
exit 0
