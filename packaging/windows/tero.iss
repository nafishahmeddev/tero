; Tero for Windows: a per-user installer built by Inno Setup 6.
; The release workflow runs:
;   iscc /DAppVersion=<version> /DSourceExe=<path to tero.exe> /DOutputDir=<dir> packaging\windows\tero.iss

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceExe
  #define SourceExe "..\..\target\release\tero.exe"
#endif
#ifndef OutputDir
  #define OutputDir "..\..\target\installer"
#endif

[Setup]
; The id ties upgrades and the uninstaller to this app; never change it.
AppId={{6F1B0E2A-7C4D-4C55-9B1E-3A2D5E7F9C10}
AppName=Tero
AppVersion={#AppVersion}
AppVerName=Tero {#AppVersion}
AppPublisher=Tero
AppPublisherURL=https://github.com/nafishahmeddev/tero
AppSupportURL=https://github.com/nafishahmeddev/tero/issues
AppUpdatesURL=https://github.com/nafishahmeddev/tero/releases
; Installs for the current user only (no administrator prompt), in
; %LOCALAPPDATA%\Programs\Tero.
PrivilegesRequired=lowest
DefaultDirName={autopf}\Tero
DisableProgramGroupPage=yes
LicenseFile=..\..\LICENSE
SetupIconFile=tero.ico
UninstallDisplayIcon={app}\tero.exe
UninstallDisplayName=Tero
OutputDir={#OutputDir}
OutputBaseFilename=tero-{#AppVersion}-windows-x86_64-setup
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Tero"; Filename: "{app}\tero.exe"
Name: "{autodesktop}\Tero"; Filename: "{app}\tero.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\tero.exe"; Description: "{cm:LaunchProgram,Tero}"; Flags: nowait postinstall skipifsilent
