#ifndef AppVersion
  #define AppVersion "1.5.0"
#endif

[Setup]
AppId={{9A3E2D4C-8E17-4B9E-A82C-5E4A1C2F8B10}
AppName=ClipDrop
AppVersion={#AppVersion}
AppPublisher=Ryo-Eurofighter
AppPublisherURL=https://github.com/Ryo-Eurofighter/ClipDrop
AppSupportURL=https://github.com/Ryo-Eurofighter/ClipDrop/issues
AppUpdatesURL=https://github.com/Ryo-Eurofighter/ClipDrop/releases
DefaultDirName={localappdata}\Programs\ClipDrop
DefaultGroupName=ClipDrop
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=dist
OutputBaseFilename=ClipDrop-Setup
SetupIconFile=assets\icon.ico
UninstallDisplayIcon={app}\clipdrop.exe
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "autostart"; Description: "Start ClipDrop with Windows (minimized to tray)"; GroupDescription: "Startup:"

[Files]
Source: "target\release\clipdrop.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\ClipDrop"; Filename: "{app}\clipdrop.exe"
Name: "{group}\Uninstall ClipDrop"; Filename: "{uninstallexe}"
Name: "{userdesktop}\ClipDrop"; Filename: "{app}\clipdrop.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "ClipDrop"; ValueData: """{app}\clipdrop.exe"" --minimized"; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\clipdrop.exe"; Description: "{cm:LaunchProgram,ClipDrop}"; Flags: nowait postinstall skipifsilent
