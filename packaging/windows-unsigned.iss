[Setup]
AppId=dev.leviathan.desktop
AppName=Leviathan
AppVersion={#Version}
VersionInfoVersion={#Version}.0
DefaultDirName={localappdata}\Programs\Leviathan
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\build\desktop
OutputBaseFilename=leviathan-desktop-{#Version}-x64-setup

[Files]
Source: "..\desktop\target\release\leviathan-desktop.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Leviathan"; Filename: "{app}\leviathan-desktop.exe"
