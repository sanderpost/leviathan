[Setup]
AppId=dev.leviathan.desktop
AppName=Leviathan (Experimental)
AppVersion={#Version}
VersionInfoVersion={#Version}.0
DefaultDirName={localappdata}\Programs\Leviathan
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\build\desktop
OutputBaseFilename=leviathan-desktop-{#Version}-x64-setup
SignTool=authenticode
SignedUninstaller=yes

[Files]
Source: "..\desktop\target\release\leviathan-desktop.exe"; DestDir: "{app}"; Flags: ignoreversion sign
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Leviathan (Experimental)"; Filename: "{app}\leviathan-desktop.exe"
