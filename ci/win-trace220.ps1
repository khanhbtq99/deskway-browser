# Bản 0.2.220 đã đăng: làm đúng các bước gửi cho người dùng (đặt DESKWAY_TRACE_INPUT=1 trong PowerShell rồi mở
# Deskway từ chính cửa sổ đó) và xem tệp trace-input có ra trong %LOCALAPPDATA%\Deskway không, với bản cài và bản zip.
# Cũng thử cái bẫy: Deskway đang chạy sẵn thì lần mở có biến không bật ghi.
param([string]$Dir = "dist/Deskway")
$ErrorActionPreference = "Continue"
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class T {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, int d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
}
"@
$tag = "v0.2.220"
$prof = Join-Path $env:LOCALAPPDATA "Deskway"
$work = Join-Path $env:RUNNER_TEMP "trace220"; New-Item -ItemType Directory -Force $work | Out-Null
Remove-Item Env:DESKWAY_PROFILE, Env:DESKWAY_SELFTEST, Env:DESKWAY_CHROMIUM_FLAGS, Env:DESKWAY_TRACE_INPUT -ErrorAction SilentlyContinue
$script:bad = 0
function Check($name, $cond, $info) { if ($cond) { "TRACE OK   $name $info" } else { $script:bad++; "TRACE SAI  $name $info" } }
function Traces { @(Get-ChildItem $prof -Filter "trace-input-*.txt" -ErrorAction SilentlyContinue) }
function Stop-Dw { Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 3 }
function Wheel($p) {
  $p.Refresh(); [T]::SetForegroundWindow($p.MainWindowHandle) | Out-Null; [T]::SetCursorPos(900, 500) | Out-Null
  for ($i = 0; $i -lt 10; $i++) { [T]::mouse_event(0x0800, 0, 0, -120, [UIntPtr]::Zero); Start-Sleep -Milliseconds 150 }
}
function Try-One($label, $exe) {
  Stop-Dw; $n0 = (Traces).Count
  $env:DESKWAY_TRACE_INPUT = "1"; $p = Start-Process -PassThru $exe; Start-Sleep 15
  $new = @(Traces | Sort-Object LastWriteTime | Select-Object -Last 1)
  Check "$label`: có tệp ngay khi mở (chưa cuộn)" ((Traces).Count -gt $n0) "$(if ($new) { $new[0].Name })"
  Wheel $p; Start-Sleep 3
  Stop-Dw
  if ((Traces).Count -gt $n0) {
    $f = (Traces | Sort-Object LastWriteTime | Select-Object -Last 1).FullName
    $head = Get-Content $f -TotalCount 3; "  " + ($head -join " | ")
    $wheel = @(Select-String -Path $f -Pattern "WHEEL" -SimpleMatch).Count
    "  (0.2.220 ghi số bản sai ở dòng đầu, đã sửa ở bản mới)"
    Check "$label`: có ghi bước cuộn chuột" ($wheel -gt 0) "$wheel dòng"
    "  cỡ tệp: $([math]::Round((Get-Item $f).Length / 1KB)) KB"
  }
  Remove-Item Env:DESKWAY_TRACE_INPUT
}

# 1. Bản cài
$setup = Join-Path $work "setup.exe"
Invoke-WebRequest "https://github.com/khanhbtq99/deskway-releases/releases/download/$tag/Deskway-Setup.exe" -OutFile $setup
Start-Process -Wait -FilePath $setup -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"
Stop-Dw
$inst = Join-Path $env:LOCALAPPDATA "Programs\Deskway\Deskway.exe"
Check "bản cài nằm ở %LOCALAPPDATA%\Programs\Deskway" (Test-Path $inst) ""
if (Test-Path $inst) { Try-One "bản cài" $inst }

# 2. Bản zip, giải nén chỗ khác
$zip = Join-Path $work "dw.zip"
Invoke-WebRequest "https://github.com/khanhbtq99/deskway-releases/releases/download/$tag/Deskway-windows-x64.zip" -OutFile $zip
$zdir = Join-Path $work "Tải về\Deskway zip"; Expand-Archive $zip -DestinationPath $zdir -Force
$zexe = Get-ChildItem $zdir -Recurse -Filter Deskway.exe | Select-Object -First 1
if ($zexe) { Try-One "bản zip" $zexe.FullName } else { Check "zip có Deskway.exe" $false "" }

# 3. Bẫy: Deskway đang chạy sẵn (mở không có biến), rồi mở lần nữa có biến.
if (Test-Path $inst) {
  Stop-Dw; $n0 = (Traces).Count
  $p = Start-Process -PassThru $inst; Start-Sleep 12
  $env:DESKWAY_TRACE_INPUT = "1"; Start-Process $inst; Start-Sleep 8; Remove-Item Env:DESKWAY_TRACE_INPUT
  Check "đang chạy sẵn thì lần mở có biến không tạo tệp (đúng như dự đoán)" ((Traces).Count -eq $n0) "$((Traces).Count - $n0) tệp mới"
  Stop-Dw
}
# 4. Bản mới: công tắc trong Cài đặt, không cần biến, không cần mở lại. Bấm nút trên trang Cài đặt.
$exe = Join-Path (Resolve-Path $Dir).Path "Deskway.exe"
$out = Join-Path $work "moi"; New-Item -ItemType Directory -Force $out | Out-Null
$env:DESKWAY_PROFILE = Join-Path $work "moi-profile"; $prof = $env:DESKWAY_PROFILE
$env:DESKWAY_SELFTEST = $out; $env:DESKWAY_SELFTEST_WAIT = "1500"; $env:DESKWAY_SELFTEST_URLS = "deskway://settings"
function Cmd($line) { Add-Content -Path (Join-Path $out "cmds.jsonl") -Value $line -Encoding utf8; Start-Sleep -Milliseconds 500 }
Stop-Dw; $n0 = (Traces).Count
$p = Start-Process -PassThru -FilePath $exe -RedirectStandardError (Join-Path $out "stderr.txt"); Start-Sleep 18
Check "bản mới: chưa bấm thì không ghi" ((Traces).Count -eq $n0) ""
Cmd 'page:document.querySelector("[data-open=\"trace_input_start\"]").click()'; Start-Sleep 3
Check "bản mới: bấm Ghi 3 phút trong Cài đặt thì có tệp ngay" ((Traces).Count -gt $n0) "$((Traces | Select-Object -Last 1).Name)"
Cmd 'page:document.title="nut:"+[...document.querySelectorAll("[data-open^=\"trace_input\"]")].map(b=>b.dataset.open).join(",")'; Start-Sleep 2
Cmd "probe"; Start-Sleep 2
$st = Get-Content (Join-Path $out "state.json") -Raw -Encoding utf8 -ErrorAction SilentlyContinue | ConvertFrom-Json
$title = ($st.space.items | Where-Object { $_.kind -eq "tab" } | ForEach-Object { $_.tab.title } | Where-Object { $_ -like "nut:*" } | Select-Object -First 1)
Check "bản mới: trang Cài đặt hiện nút Dừng và Mở thư mục" ("$title" -like "*trace_input_stop*" -and "$title" -like "*trace_input_reveal*") "$title"
Wheel $p; Start-Sleep 2
# Để yên 10 giây, chuột trên trang, rồi một lượt bánh xe nữa.
Start-Sleep 10; Wheel $p; Start-Sleep 2
Cmd 'page:document.querySelector("[data-open=\"trace_input_stop\"]").click()'; Start-Sleep 2
$f = (Traces | Sort-Object LastWriteTime | Select-Object -Last 1)
if ($f) {
  $txt = Get-Content $f.FullName -Raw
  Check "bản mới: dòng đầu ghi đúng số bản và nguồn bật" ($txt -match "# Deskway 0\.2\.\d+ trace input; bat tu: cai dat") (($txt -split "`n")[0])
  Check "bản mới: có ghi bước cuộn" ($txt -match "WM_MOUSEWHEEL") "$(([regex]::Matches($txt, 'WM_MOUSEWHEEL')).Count) dòng"
  Check "bản mới: bấm Dừng thì ghi dòng dừng" ($txt -match "# dung:") ""
  # Cho việc tìm lỗi cuộn: lớp cửa sổ nhận bánh xe, và lúc để yên có gì đổi chỗ hay đổi cỡ trang không
  # (đổi cỡ cửa sổ trang làm Windows dừng cử chỉ trackpad đang chạy).
  $lines = $txt -split "`n"
  "  bánh xe theo lớp cửa sổ: " + (($lines | Where-Object { $_ -match "WM_MOUSEWHEEL" } | ForEach-Object { ($_ -split "`t")[4] } | Group-Object | ForEach-Object { "$($_.Name)=$($_.Count)" }) -join ", ")
  "  đổi cỡ/chỗ theo lớp: " + (($lines | Where-Object { $_ -match "WM_SIZE|WM_WINDOWPOSCHANGED" } | ForEach-Object { ($_ -split "`t")[4] } | Group-Object | ForEach-Object { "$($_.Name)=$($_.Count)" }) -join ", ")
  "  dòng của Deskway: " + (($lines | Where-Object { $_ -match "`tapp`t" } | ForEach-Object { ($_ -split "`t")[2] } | Group-Object | ForEach-Object { "$($_.Name)=$($_.Count)" }) -join ", ")
  $lines | Where-Object { $_ -match "^#|tree" } | Select-Object -First 30 | ForEach-Object { "  | $_" }
  $n1 = $txt.Length; Wheel $p; Start-Sleep 2
  Check "bản mới: sau khi dừng không ghi thêm" ((Get-Content $f.FullName -Raw).Length -eq $n1) ""
}
Check "bản mới: Deskway còn chạy" (@(Get-Process Deskway -ErrorAction SilentlyContinue).Count -gt 0) ""
Stop-Dw
"TRACE tổng: $script:bad sai"
if ($script:bad -gt 0) { exit 1 }
exit 0
