# Mở Deskway cho do.js trên Windows. Node đặt chế độ "không báo lỗi" và mọi tiến trình con thừa hưởng, nên mở thẳng từ node
# thì văng mà không có file dump. Mở qua đây, trả chế độ đó về mặc định trước.
param([string]$Exe, [string]$Err)
Add-Type -Namespace W -Name E -MemberDefinition '[DllImport("kernel32.dll")] public static extern uint SetErrorMode(uint m);'
[W.E]::SetErrorMode(0) | Out-Null
$p = Start-Process -PassThru -FilePath $Exe -WorkingDirectory (Split-Path $Exe) -RedirectStandardError $Err
$null = $p.Handle
$p.WaitForExit()
exit $p.ExitCode
