[Setup]
AppId=EgressLoom.Desktop
AppName=EgressLoom
AppVersion={#Version}
DefaultDirName={localappdata}\Programs\EgressLoom
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
SetupIconFile=EgressLoom.ico
UninstallDisplayIcon={app}\EgressLoom.ico
OutputDir=..\..\target
OutputBaseFilename=egressloom-{#Version}-windows-x64-setup
Compression=lzma2
SolidCompression=yes

[Files]
Source: "EgressLoom.ico"; DestDir: "{app}"
Source: "..\..\target\release\egressloom.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"
Source: "..\..\panel\index.html"; DestDir: "{app}\panel"
Source: "..\..\panel\settings.css"; DestDir: "{app}\panel"
Source: "..\..\panel\panel.js"; DestDir: "{app}\panel"
Source: "..\..\panel\settings.js"; DestDir: "{app}\panel"
Source: "..\..\panel\results.js"; DestDir: "{app}\panel"
Source: "..\..\brand\icon.svg"; DestDir: "{app}\brand"
Source: "..\..\packs\clients\catalog.js"; DestDir: "{app}\packs\clients"

[Icons]
Name: "{userprograms}\EgressLoom"; Filename: "{app}\panel\index.html"; IconFilename: "{app}\EgressLoom.ico"

[Run]
Filename: "{app}\panel\index.html"; Description: "Open EgressLoom"; Flags: shellexec postinstall nowait skipifsilent
