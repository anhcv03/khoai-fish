#ifndef MyAppVersion
  #error MyAppVersion must be passed with /DMyAppVersion=...
#endif

[Setup]
AppId={{D6FEFBB1-21CB-4DB2-9455-FAD385388D16}
AppName=khoai-fish
AppVersion={#MyAppVersion}
AppPublisher=khoai-tay-lab
AppPublisherURL=https://github.com/khoai-tay-lab/khoai-fish
DefaultDirName={localappdata}\khoai-fish
DisableDirPage=yes
UsePreviousAppDir=no
DefaultGroupName=khoai-fish
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\dist
OutputBaseFilename=khoai-fish-setup
SetupIconFile=khoai-fish.ico
UninstallDisplayIcon={app}\khoai-fish.ico
Compression=lzma2
SolidCompression=yes
CloseApplications=yes
RestartApplications=no

[Tasks]
Name: "startup"; Description: "Start aquarium when I sign in to Windows"; Flags: unchecked; Check: IsFreshInstall

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "khoai-fish"; ValueData: """{app}\khoai-fish.exe"" --daemon"; Tasks: startup

[Files]
Source: "..\..\target\release\khoai-fish.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\target\release\khoai-fish-ui.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "khoai-fish.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\khoai-fish"; Filename: "{app}\khoai-fish-ui.exe"; IconFilename: "{app}\khoai-fish.ico"
Name: "{autodesktop}\khoai-fish"; Filename: "{app}\khoai-fish-ui.exe"; IconFilename: "{app}\khoai-fish.ico"

[Run]
Filename: "{app}\khoai-fish.exe"; Parameters: "--daemon"; Flags: nowait
Filename: "{app}\khoai-fish-ui.exe"; Flags: nowait

[UninstallDelete]
Type: files; Name: "{userstartup}\khoai-fish.bat"

Type: files; Name: "{userstartup}\khoai-fish.cmd"

[Code]
function IsFreshInstall: Boolean;
begin
  Result := not FileExists(ExpandConstant('{app}\khoai-fish.exe'));
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'khoai-fish');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Overlay: HWND;
  Attempt: Integer;
begin
  Result := '';
  { A portable daemon may still own the PID file outside the install directory. }
  Overlay := FindWindowByClassName('KhoaiFishOverlay');
  if Overlay = 0 then Exit;
  PostMessage(Overlay, $0010, 0, 0);
  for Attempt := 1 to 100 do
  begin
    Sleep(100);
    if FindWindowByClassName('KhoaiFishOverlay') = 0 then Exit;
  end;
  Result := 'Stop the running aquarium in System & Updates and retry setup.';
end;
