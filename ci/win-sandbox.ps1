# Sandbox Chromium: mở Deskway với vài trang thật, rồi đọc token của từng tiến trình con (render, GPU, tiện ích, mạng):
# mức toàn vẹn (Untrusted/Low/Medium), token bị hạn chế, AppContainer. Tiến trình render mà ở mức Medium là chưa có sandbox.
# -Exe: chạy thẳng file này (bài thử gói Store dùng tên gọi deskway.exe của gói).
param([string]$Dir = "dist/Deskway", [string]$Exe = "")
$ErrorActionPreference = "Continue"
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class Tok {
  [DllImport("kernel32", SetLastError=true)] static extern IntPtr OpenProcess(uint access, bool inherit, int pid);
  [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
  [DllImport("advapi32", SetLastError=true)] static extern bool OpenProcessToken(IntPtr p, uint access, out IntPtr t);
  [DllImport("advapi32", SetLastError=true)] static extern bool GetTokenInformation(IntPtr t, int cls, IntPtr buf, int len, out int ret);
  [DllImport("advapi32")] static extern bool IsTokenRestricted(IntPtr t);
  [DllImport("advapi32")] static extern IntPtr GetSidSubAuthority(IntPtr sid, uint n);
  [DllImport("advapi32")] static extern IntPtr GetSidSubAuthorityCount(IntPtr sid);
  public static string Info(int pid) {
    IntPtr p = OpenProcess(0x1000 /*QUERY_LIMITED_INFORMATION*/, false, pid);
    if (p == IntPtr.Zero) return "không mở được tiến trình (" + Marshal.GetLastWin32Error() + ")";
    IntPtr t;
    if (!OpenProcessToken(p, 0x8 /*TOKEN_QUERY*/, out t)) { int e = Marshal.GetLastWin32Error(); CloseHandle(p); return "không đọc được token (" + e + ")"; }
    string il = "?";
    int len; GetTokenInformation(t, 25 /*TokenIntegrityLevel*/, IntPtr.Zero, 0, out len);
    IntPtr buf = Marshal.AllocHGlobal(len);
    if (GetTokenInformation(t, 25, buf, len, out len)) {
      IntPtr sid = Marshal.ReadIntPtr(buf);
      int cnt = Marshal.ReadByte(GetSidSubAuthorityCount(sid));
      uint rid = (uint)Marshal.ReadInt32(GetSidSubAuthority(sid, (uint)(cnt - 1)));
      il = rid < 0x1000 ? "Untrusted" : rid < 0x2000 ? "Low" : rid < 0x3000 ? "Medium" : rid < 0x4000 ? "High" : "System";
      il += " (0x" + rid.ToString("x") + ")";
    }
    Marshal.FreeHGlobal(buf);
    int ac = 0; IntPtr b2 = Marshal.AllocHGlobal(4);
    if (GetTokenInformation(t, 29 /*TokenIsAppContainer*/, b2, 4, out len)) ac = Marshal.ReadInt32(b2);
    Marshal.FreeHGlobal(b2);
    bool restricted = IsTokenRestricted(t);
    CloseHandle(t); CloseHandle(p);
    return il + "; token hạn chế: " + restricted + "; AppContainer: " + (ac != 0);
  }
}
'@
$exe = if ($Exe) { $Exe } else { Join-Path (Resolve-Path $Dir).Path "Deskway.exe" }
$prof = Join-Path $env:RUNNER_TEMP "dw-sandbox-profile"; New-Item -ItemType Directory -Force $prof | Out-Null
$env:DESKWAY_PROFILE = $prof
$env:DESKWAY_SELFTEST = Join-Path $env:RUNNER_TEMP "dw-sandbox-out"; New-Item -ItemType Directory -Force $env:DESKWAY_SELFTEST | Out-Null
$env:DESKWAY_SELFTEST_WAIT = "120"
$env:DESKWAY_SELFTEST_URLS = "https://vnexpress.net/ https://www.youtube.com/ https://github.com/"
$p = Start-Process -PassThru -FilePath $exe
Start-Sleep 30
$procs = Get-CimInstance Win32_Process -Filter "Name='Deskway.exe'"
"SANDBOX tiến trình Deskway: $($procs.Count)"
$bad = 0; $renderers = 0
foreach ($x in $procs) {
  $type = if ($x.CommandLine -match '--type=([a-z\-]+)') { $Matches[1] } else { "browser" }
  $sub = if ($x.CommandLine -match '--utility-sub-type=([A-Za-z0-9\.\-_]+)') { " " + $Matches[1] } else { "" }
  $info = [Tok]::Info([int]$x.ProcessId)
  "SANDBOX $type$sub (pid $($x.ProcessId)): $info"
  if ($type -eq "renderer") { $renderers++; if ($info -match "Medium|High|System") { $bad++ } }
}
$log = Join-Path $prof "deskway.log"
if (Test-Path $log) { "--- deskway.log (sandbox)"; Get-Content $log -Tail 15 | Where-Object { $_ -match "sandbox|Sandbox|SANDBOX|ERROR" } }
Stop-Process -Id $p.Id -ErrorAction SilentlyContinue; Start-Sleep 2
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force
"SANDBOX tổng: $renderers tiến trình render, $bad tiến trình render chạy không sandbox"
if ($renderers -eq 0 -or $bad -gt 0) { Write-Host "::error::Tiến trình render không chạy trong sandbox"; exit 1 }

# Thử thêm: sandbox cho dịch vụ mạng (Chromium có sẵn, mặc định tắt trong nhân này). Chỉ đo, không chặn.
$env:DESKWAY_CHROMIUM_FLAGS = "--enable-features=NetworkServiceSandbox"
$env:DESKWAY_SELFTEST_URLS = "https://vnexpress.net/"
$p = Start-Process -PassThru -FilePath $exe
Start-Sleep 25
foreach ($x in (Get-CimInstance Win32_Process -Filter "Name='Deskway.exe'")) {
  if ($x.CommandLine -match 'NetworkService') { "SANDBOX-MANG dịch vụ mạng (pid $($x.ProcessId)): $([Tok]::Info([int]$x.ProcessId))" }
}
$titles = Get-ChildItem $env:DESKWAY_SELFTEST -Filter "*.json" -ErrorAction SilentlyContinue | Select-Object -First 3 | ForEach-Object { $_.Name }
"SANDBOX-MANG file thử: $($titles -join ', ')"
if (Test-Path $log) { Get-Content $log -Tail 30 | Where-Object { $_ -match "network|Network|FATAL|ERROR" } | Select-Object -First 8 | ForEach-Object { "SANDBOX-MANG log: $_" } }
Stop-Process -Id $p.Id -ErrorAction SilentlyContinue; Start-Sleep 2
Get-Process Deskway -ErrorAction SilentlyContinue | Stop-Process -Force
$env:DESKWAY_CHROMIUM_FLAGS = ""
exit 0
