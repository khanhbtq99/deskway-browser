# Chép biểu tượng và thông tin phiên bản của Deskway (từ file deskway.exe do cargo dựng) sang bootstrap.exe của CEF
# đã đổi tên thành Deskway.exe, để Explorer, thanh tác vụ, Trình quản lý tác vụ hiện đúng tên và biểu tượng Deskway.
param([Parameter(Mandatory)] [string]$From, [Parameter(Mandatory)] [string]$To)
$ErrorActionPreference = "Stop"
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class ResCopy {
  const uint LOAD_LIBRARY_AS_DATAFILE = 0x2;
  delegate bool EnumNames(IntPtr h, IntPtr type, IntPtr name, IntPtr param);
  delegate bool EnumLangs(IntPtr h, IntPtr type, IntPtr name, ushort lang, IntPtr param);
  [DllImport("kernel32", SetLastError=true, CharSet=CharSet.Unicode)] static extern IntPtr LoadLibraryEx(string f, IntPtr h, uint flags);
  [DllImport("kernel32")] static extern bool FreeLibrary(IntPtr h);
  [DllImport("kernel32", CharSet=CharSet.Unicode)] static extern bool EnumResourceNames(IntPtr h, IntPtr type, EnumNames cb, IntPtr p);
  [DllImport("kernel32", CharSet=CharSet.Unicode)] static extern bool EnumResourceLanguages(IntPtr h, IntPtr type, IntPtr name, EnumLangs cb, IntPtr p);
  [DllImport("kernel32")] static extern IntPtr FindResourceEx(IntPtr h, IntPtr type, IntPtr name, ushort lang);
  [DllImport("kernel32")] static extern IntPtr LoadResource(IntPtr h, IntPtr r);
  [DllImport("kernel32")] static extern IntPtr LockResource(IntPtr r);
  [DllImport("kernel32")] static extern uint SizeofResource(IntPtr h, IntPtr r);
  [DllImport("kernel32", SetLastError=true, CharSet=CharSet.Unicode)] static extern IntPtr BeginUpdateResource(string f, bool del);
  [DllImport("kernel32", SetLastError=true)] static extern bool UpdateResource(IntPtr u, IntPtr type, IntPtr name, ushort lang, byte[] data, uint cb);
  [DllImport("kernel32", SetLastError=true)] static extern bool EndUpdateResource(IntPtr u, bool discard);
  class Item { public IntPtr Type; public IntPtr Name; public ushort Lang; public byte[] Data; }
  static bool IsInt(IntPtr p) { return ((ulong)p.ToInt64() >> 16) == 0; }
  static IntPtr Keep(IntPtr name) { return IsInt(name) ? name : Marshal.StringToHGlobalUni(Marshal.PtrToStringUni(name)); }
  static List<Item> Read(string file, int[] types, bool withData) {
    var list = new List<Item>();
    IntPtr h = LoadLibraryEx(file, IntPtr.Zero, LOAD_LIBRARY_AS_DATAFILE);
    if (h == IntPtr.Zero) throw new Exception("không mở được " + file);
    foreach (int t in types) {
      IntPtr type = (IntPtr)t;
      EnumResourceNames(h, type, (hm, ty, name, p) => {
        IntPtr n = Keep(name);
        EnumResourceLanguages(hm, ty, name, (hm2, ty2, nm2, lang, p2) => {
          var it = new Item { Type = type, Name = n, Lang = lang };
          if (withData) {
            IntPtr r = FindResourceEx(hm2, ty2, nm2, lang);
            uint sz = SizeofResource(hm2, r);
            IntPtr ptr = LockResource(LoadResource(hm2, r));
            it.Data = new byte[sz]; Marshal.Copy(ptr, it.Data, 0, (int)sz);
          }
          list.Add(it); return true;
        }, IntPtr.Zero);
        return true;
      }, IntPtr.Zero);
    }
    FreeLibrary(h);
    return list;
  }
  public static string Copy(string from, string to) {
    int[] types = { 3 /*RT_ICON*/, 14 /*RT_GROUP_ICON*/, 16 /*RT_VERSION*/ };
    var old = Read(to, types, false);
    var src = Read(from, types, true);
    IntPtr u = BeginUpdateResource(to, false);
    if (u == IntPtr.Zero) throw new Exception("BeginUpdateResource lỗi " + Marshal.GetLastWin32Error());
    foreach (var it in old) UpdateResource(u, it.Type, it.Name, it.Lang, null, 0);
    foreach (var it in src) if (!UpdateResource(u, it.Type, it.Name, it.Lang, it.Data, (uint)it.Data.Length)) throw new Exception("UpdateResource lỗi " + Marshal.GetLastWin32Error());
    if (!EndUpdateResource(u, false)) throw new Exception("EndUpdateResource lỗi " + Marshal.GetLastWin32Error());
    return "bỏ " + old.Count + " tài nguyên cũ, chép " + src.Count + " tài nguyên (biểu tượng, phiên bản)";
  }
}
'@
[ResCopy]::Copy((Resolve-Path $From).Path, (Resolve-Path $To).Path)
$vi = (Get-Item $To).VersionInfo
"Sau khi chép: $($vi.FileDescription) / $($vi.ProductName)"
