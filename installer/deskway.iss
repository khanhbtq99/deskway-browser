; Bộ cài Deskway cho Windows (Inno Setup 6). Cài cho riêng người dùng, không cần quyền quản trị,
; để Deskway tự cập nhật được trong thư mục của nó. Dữ liệu (dấu trang, lịch sử, mật khẩu...) nằm riêng
; ở %LOCALAPPDATA%\Deskway nên bản giải nén cũ và bản cài dùng chung một dữ liệu.
; Dựng: ISCC.exe /DMyVer=0.2.5 /DSrc=..\dist\Deskway installer\deskway.iss

#ifndef MyVer
  #define MyVer "0.0.0"
#endif
#ifndef Src
  #define Src "..\dist\Deskway"
#endif

[Setup]
AppId={{8F3C9B2E-6D41-4A57-9E0C-DE5C0A7B2D11}
AppName=Deskway
AppVersion={#MyVer}
AppVerName=Deskway {#MyVer}
AppPublisher=Deskway
VersionInfoVersion={#MyVer}.0
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\Deskway
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableWelcomePage=yes
UsePreviousAppDir=yes
OutputBaseFilename=Deskway-Setup
SetupIconFile=..\assets\icon\deskway.ico
UninstallDisplayIcon={app}\Deskway.exe
UninstallDisplayName=Deskway
Compression=lzma2/ultra64
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
RestartApplications=no
WizardStyle=modern

[Languages]
#ifexist "compiler:Languages\Vietnamese.isl"
Name: "vi"; MessagesFile: "compiler:Languages\Vietnamese.isl"
#else
Name: "en"; MessagesFile: "compiler:Default.isl"
#endif

[CustomMessages]
DesktopIcon=Tạo lối tắt trên màn hình nền
Launch=Mở Deskway
AskData=Xoá luôn dữ liệu của Deskway (dấu trang, lịch sử, mật khẩu đã lưu, các tab đang mở)?%n%nChọn Không để giữ lại, cài lại sau vẫn dùng tiếp được.

[Tasks]
Name: "desktopicon"; Description: "{cm:DesktopIcon}"; Flags: unchecked

[InstallDelete]
; Cài đè: bỏ bản tải dở và nhật ký cập nhật cũ, vì mọi file đều được chép lại từ bộ cài.
Type: filesandordirs; Name: "{app}\.update"

[Files]
Source: "{#Src}\*"; DestDir: "{app}"; Excludes: "\manifest.json,\manifest.json.sig,\.update"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{userprograms}\Deskway"; Filename: "{app}\Deskway.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\Deskway"; Filename: "{app}\Deskway.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Registry]
; Các khoá Deskway tự ghi khi người dùng bấm "Đặt làm trình duyệt mặc định": xoá theo khi gỡ.
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Deskway"; Flags: uninsdeletekey dontcreatekey
Root: HKCU; Subkey: "Software\Classes\DeskwayURL"; Flags: uninsdeletekey dontcreatekey
Root: HKCU; Subkey: "Software\Classes\DeskwayHTML"; Flags: uninsdeletekey dontcreatekey
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: none; ValueName: "Deskway"; Flags: uninsdeletevalue dontcreatekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Deskway"; Flags: uninsdeletevalue dontcreatekey

[Run]
Filename: "{app}\Deskway.exe"; Description: "{cm:Launch}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; Thư mục chương trình (kể cả file do tự cập nhật thêm vào). Không đụng tới dữ liệu ở %LOCALAPPDATA%\Deskway.
Type: filesandordirs; Name: "{app}"

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Data: String;
begin
  if (CurUninstallStep = usPostUninstall) and (not UninstallSilent) then
  begin
    Data := ExpandConstant('{localappdata}\Deskway');
    if DirExists(Data) then
      if MsgBox(CustomMessage('AskData'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
        DelTree(Data, True, True, True);
  end;
end;
