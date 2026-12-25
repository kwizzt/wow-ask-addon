; Built by installer/build.ps1. Installs for the current user, without administrator rights.
[Setup]
DisableWelcomePage=no
AppId={{6E0B1D52-4A0C-4B0B-9C39-5B8C1F2C7A41}
AppName=Ask Claude (unofficial)
AppVersion={#Version}
AppPublisher=kwizzt
AppPublisherURL=https://github.com/kwizzt/wow-ask-addon
DefaultDirName={localappdata}\AskClaude
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=AskClaudeSetup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\app\icon.ico
UninstallDisplayIcon={app}\setup\app\icon.ico
UninstallDisplayName=Ask Claude (unofficial)

[Messages]
WelcomeLabel2=This adds the Ask Claude addon to World of Warcraft: Forever and installs its companion app.%n%nBlizzard has not approved the companion app. While it is open and not paused, it checks the text you copy for the addon's marker and ignores everything else.%n%nClose Ask Claude and World of Warcraft first.

[Files]
Source: "..\dist\python\*"; DestDir: "{app}\python"; Flags: recursesubdirs ignoreversion
Source: "..\addon\*"; DestDir: "{app}\setup\addon"; Flags: recursesubdirs ignoreversion
Source: "..\app\*"; DestDir: "{app}\setup\app"; Excludes: "__pycache__"; Flags: recursesubdirs ignoreversion
Source: "..\install.py"; DestDir: "{app}\setup"; Flags: ignoreversion

[Run]
Filename: "{app}\python\pythonw.exe"; Parameters: """{app}\setup\install.py"" --window"; StatusMsg: "Adding the addon to World of Warcraft..."
Filename: "{app}\python\pythonw.exe"; Parameters: """{app}\ask_claude.py"""; Description: "Open Ask Claude"; Flags: postinstall nowait skipifsilent

[UninstallRun]
Filename: "{app}\python\pythonw.exe"; Parameters: """{app}\setup\install.py"" --remove"; RunOnceId: "RemoveAddon"

[UninstallDelete]
Type: files; Name: "{app}\ask_claude.py"
Type: files; Name: "{app}\settings.json"
Type: files; Name: "{app}\wow-folder.txt"
Type: filesandordirs; Name: "{app}\python"
Type: filesandordirs; Name: "{app}\setup"
Type: dirifempty; Name: "{app}"
