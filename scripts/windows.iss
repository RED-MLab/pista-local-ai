; Makes the installer for Windows with Inno Setup. Used by scripts/package.ps1.
; It installs for the current user only, so it needs no administrator.

#ifndef Version
  #define Version "0.0.0"
#endif
#ifndef Program
  #define Program "..\target\release\pista-local-ai.exe"
#endif

[Setup]
; This id must never change, because Windows finds the old version with it.
AppId={{6E0B2C7A-3B0F-4C53-9F0B-5D3B1D9A7C41}
AppName=Pista Local AI
AppVersion={#Version}
AppVerName=Pista Local AI {#Version}
AppPublisher=RED-MLab
AppPublisherURL=https://github.com/RED-MLab/pista-local-ai
AppSupportURL=https://github.com/RED-MLab/pista-local-ai/issues
VersionInfoVersion={#Version}
DefaultDirName={autopf}\Pista Local AI
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
MinVersion=10.0.17763
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\assets\icons\pista-local-ai.ico
UninstallDisplayIcon={app}\pista-local-ai.exe
UninstallDisplayName=Pista Local AI
LicenseFile=..\LICENSE
OutputDir=..\dist
OutputBaseFilename=pista-local-ai-v{#Version}-windows-x86_64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes

[Tasks]
Name: "desktopicon"; Description: "Add an icon to the desktop"; Flags: unchecked

[Files]
Source: "{#Program}"; DestDir: "{app}"; DestName: "pista-local-ai.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\assets\fonts\LICENSE-*.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Pista Local AI"; Filename: "{app}\pista-local-ai.exe"
Name: "{autodesktop}\Pista Local AI"; Filename: "{app}\pista-local-ai.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\pista-local-ai.exe"; Description: "Open Pista Local AI"; Flags: nowait postinstall skipifsilent
