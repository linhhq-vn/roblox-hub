#define AppName "Roblox Hub"
#define AppVersion GetEnv("APP_VERSION")
#define AppExeName "roblox-hub.exe"
[Setup]
AppId={{D2E2F8E4-6B8A-4B50-9E87-2B7F19F4C3A1}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=Roblox Hub
DefaultDirName={autopf}\Roblox Hub
DefaultGroupName=Roblox Hub
OutputDir=..\dist
OutputBaseFilename=RobloxHub-Setup-{#AppVersion}-windows-x64
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\{#AppExeName}

[Files]
Source: "..\target\release\roblox-hub.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Roblox Hub"; Filename: "{app}\{#AppExeName}"
Name: "{autodesktop}\Roblox Hub"; Filename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Tạo biểu tượng ngoài Desktop"; GroupDescription: "Tùy chọn:"

[Run]
Filename: "{app}\{#AppExeName}"; Description: "Mở Roblox Hub"; Flags: nowait postinstall skipifsilent
