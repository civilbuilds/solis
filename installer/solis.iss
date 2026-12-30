#define AppName "Solis"
#define AppVersion "1.3.1"
#define AppPublisher "Solis (civilbuilds fork)"
#define AppURL "https://github.com/civilbuilds/solis"
#define AppExeName "solis.exe"

[Setup]
AppId={{8D6B4A2F-5E19-4C7A-9B0E-3A7D2E9F1C44}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}/issues
AppUpdatesURL={#AppURL}/releases
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=commandline dialog
OutputDir=..\target\release
OutputBaseFilename=Solis-Setup
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\{#AppExeName}
CloseApplications=force
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; GroupDescription: "Additional icons:"; Flags: unchecked
Name: "autostart"; Description: "Start Solis when I sign in to Windows"; GroupDescription: "Startup:"
Name: "elevated"; Description: "Enable elevated logon task (needed to minimize/restore Administrator apps without UAC prompts)"; GroupDescription: "Startup:"; Check: IsAdminInstallMode; Flags: unchecked

[Files]
Source: "..\target\release\{#AppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD-PARTY.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExeName}"; WorkingDir: "{app}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; WorkingDir: "{app}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Solis"; ValueData: """{app}\{#AppExeName}"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "schtasks.exe"; Parameters: "/Create /F /TN ""Solis {username}"" /TR ""\""{app}\{#AppExeName}\"" --logon"" /SC ONLOGON /RL HIGHEST"; Flags: runhidden; Tasks: elevated; Check: IsAdminInstallMode
Filename: "{app}\{#AppExeName}"; Description: "Launch {#AppName}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "schtasks.exe"; Parameters: "/Delete /F /TN ""Solis {username}"""; Flags: runhidden; RunOnceId: "RemoveSolisTask"

[UninstallDelete]
Type: filesandordirs; Name: "{app}"
