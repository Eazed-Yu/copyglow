[Setup]
AppId=com.eazedyu.copyglow
AppName=CopyGlow
AppVersion={#AppVersion}
DefaultDirName={autopf}\CopyGlow
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SetupIconFile=icon.ico
UninstallDisplayIcon={app}\CopyGlow.exe
OutputBaseFilename=CopyGlow-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
DisableProgramGroupPage=yes

[Files]
Source: "bin\publish\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\CopyGlow"; Filename: "{app}\CopyGlow.exe"
