# Dò cuộn giật (chỉ để xem): giả chuỗi bước lăn nhỏ dày như bàn di chuột gửi khi Windows không dùng đường cử chỉ riêng,
# so với bước lăn chuột thường, khi có và không có cuộn mượt. Đo vị trí cuộn mỗi khung hình ngay trong trang.
param([string]$Dir = "dist/Deskway")
$ErrorActionPreference = "Continue"
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, int d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("winmm.dll")] public static extern uint timeBeginPeriod(uint p);
}
"@
[W]::SetProcessDPIAware() | Out-Null; [W]::timeBeginPeriod(1) | Out-Null
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$base = Join-Path $env:RUNNER_TEMP "wheel"; New-Item -ItemType Directory -Force $base | Out-Null
function Cmd($line) { Add-Content -Path (Join-Path $script:out "cmds.jsonl") -Value $line -Encoding utf8; Start-Sleep -Milliseconds 300 }
function Probe {
  $f = Join-Path $script:out "state.json"; Remove-Item $f -ErrorAction SilentlyContinue; Cmd "probe"
  for ($i = 0; $i -lt 40 -and -not (Test-Path $f); $i++) { Start-Sleep -Milliseconds 100 }
  Start-Sleep -Milliseconds 100; Get-Content $f -Raw -Encoding utf8 -ErrorAction SilentlyContinue | ConvertFrom-Json
}
function Tabs($st) { $a = @(); foreach ($it in $st.space.items) { if ($it.kind -eq "tab") { $a += $it.tab } else { $a += $it.tabs } }; $a }
function ActTitle { $st = Probe; (Tabs $st | Where-Object { $_.id -eq $st.active }).title }
function StartDw($name, $flags, $url) {
  Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
  $script:out = Join-Path $base $name; New-Item -ItemType Directory -Force $script:out | Out-Null
  if ($flags) { $env:DESKWAY_CHROMIUM_FLAGS = $flags } else { Remove-Item Env:DESKWAY_CHROMIUM_FLAGS -ErrorAction SilentlyContinue }
  $env:DESKWAY_PROFILE = Join-Path $base "profile-$name"
  $env:DESKWAY_SELFTEST = $script:out; $env:DESKWAY_SELFTEST_WAIT = "2000"; $env:DESKWAY_SELFTEST_URLS = $url
  $script:p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $script:out "stderr.txt")
  Start-Sleep 20; $script:p.Refresh(); [W]::SetForegroundWindow($script:p.MainWindowHandle) | Out-Null; Start-Sleep 1
}
# Ghi vị trí cuộn mỗi khung hình (cửa sổ hay phần tử cuộn chính), rồi tóm tắt vào tiêu đề trang.
$rec = 'page:(()=>{const el=document.querySelector("main")&&getComputedStyle(document.querySelector("main")).overflowY=="auto"?document.querySelector("main"):null;const y=()=>Math.round(el?el.scrollTop:scrollY);window.__sl=[];window.__t0=performance.now();const f=()=>{window.__sl.push([Math.round(performance.now()-__t0),y()]);if(performance.now()-__t0<4000)requestAnimationFrame(f)};requestAnimationFrame(f)})()'
$sum = 'page:(()=>{const s=window.__sl||[];let moved=0,back=0,stall=0,cur=0,last=null,first=-1,end=-1;for(const [t,y] of s){if(last!==null){if(y!==last){moved++;if(first<0)first=t;end=t;cur=0;if(y<last)back++}else if(first>=0&&end<0){} }last=y}let gaps=[];let prevT=null;for(let i=1;i<s.length;i++){if(s[i][1]!==s[i-1][1]){if(prevT!==null)gaps.push(s[i][0]-prevT);prevT=s[i][0]}}const g=gaps.sort((a,b)=>b-a);document.title="NOTE:"+JSON.stringify({frames:s.length,moved:moved,back:back,dist:(s.length?s[s.length-1][1]-s[0][1]:0),first:first,lastMove:end,maxGap:g[0]||0,gap95:g[Math.floor(g.length*0.05)]||0})})()'
function Gesture($kind, $r) {
  $x = [int]($r[0] + $r[2] / 2); $y = [int]($r[1] + $r[3] / 2)
  [W]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 300
  Cmd 'page:scrollTo(0,0);document.querySelector("main")&&(document.querySelector("main").scrollTop=0)'; Start-Sleep 1
  Cmd $rec; Start-Sleep -Milliseconds 200
  if ($kind -eq "touchpad") {
    # Bàn di chuột: khoảng 120 bước nhỏ (delta 3 đến 15), cách nhau 8 ms, trong khoảng 1 giây, kiểu vuốt chậm dần.
    for ($i = 0; $i -lt 120; $i++) { $d = -[int][math]::Max(3, 15 - $i / 10); [W]::mouse_event(0x0800, 0, 0, $d, [UIntPtr]::Zero); Start-Sleep -Milliseconds 8 }
  } else {
    # Chuột: 8 nấc lăn, mỗi nấc 120, cách nhau 120 ms.
    for ($i = 0; $i -lt 8; $i++) { [W]::mouse_event(0x0800, 0, 0, -120, [UIntPtr]::Zero); Start-Sleep -Milliseconds 120 }
  }
  Start-Sleep 3.5
  Cmd $sum; Start-Sleep 0.8
  $t = "$(ActTitle)"; $i = $t.IndexOf("NOTE:"); if ($i -ge 0) { $t.Substring($i + 5) } else { "(không đọc được: $t)" }
}
foreach ($cfg in @(@{ n = "mac-dinh"; f = "" }, @{ n = "tat-cuon-muot"; f = "--disable-smooth-scrolling" })) {
  StartDw $cfg.n $cfg.f "https://vi.wikipedia.org/wiki/Vi%E1%BB%87t_Nam"
  $r = (Probe).active_view
  foreach ($k in "touchpad", "chuot") {
    foreach ($rep in 1, 2) { Write-Host "CUỘN $($cfg.n) trang web $k lượt $rep : $(Gesture $k $r)" }
  }
  Cmd '{"cmd":"go","text":"deskway://settings"}'; Start-Sleep 3
  $r = (Probe).active_view
  foreach ($k in "touchpad", "chuot") { Write-Host "CUỘN $($cfg.n) trang Cài đặt $k : $(Gesture $k $r)" }
}
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force
exit 0
