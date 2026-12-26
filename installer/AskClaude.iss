; Built by installer/build.ps1. Installs for the current user, without administrator rights.
; The app was called Ask Claude first. Its folder and files keep that name, so older versions update in place.
[Setup]
DisableWelcomePage=no
AppId={{6E0B1D52-4A0C-4B0B-9C39-5B8C1F2C7A41}
AppName=Sagestone (unofficial)
AppVersion={#Version}
AppPublisher=kwizzt
AppPublisherURL=https://github.com/kwizzt/wow-ask-addon
DefaultDirName={localappdata}\AskClaude
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=force
RestartApplications=no
OutputDir=..\dist
OutputBaseFilename=SagestoneSetup
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\app\icons\icon.ico
UninstallDisplayIcon={app}\ask-claude.exe
UninstallDisplayName=Sagestone (unofficial)

[Messages]
WelcomeLabel2=This installs Sagestone, which asks Claude your questions from World of Warcraft: Forever, and adds its addon to the game.%n%nBlizzard has not approved this app. While it is open and not paused, it checks the text you copy for the addon's marker and ignores everything else.

[Files]
Source: "..\app\target\release\ask-claude.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\app\fonts\FONTS.txt"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
Type: files; Name: "{autoprograms}\Ask Claude.lnk"
Type: files; Name: "{autodesktop}\Ask Claude.lnk"

[Icons]
Name: "{autoprograms}\Sagestone"; Filename: "{app}\ask-claude.exe"
Name: "{autodesktop}\Sagestone"; Filename: "{app}\ask-claude.exe"

[Run]
Filename: "{app}\ask-claude.exe"; Description: "Open Sagestone"; Flags: postinstall nowait skipifsilent
Filename: "{app}\ask-claude.exe"; Parameters: "--hidden"; Flags: nowait; Check: Relaunch

[UninstallRun]
Filename: "{app}\ask-claude.exe"; Parameters: "--remove"; RunOnceId: "RemoveAddon"

[UninstallDelete]
Type: files; Name: "{app}\settings.json"
Type: files; Name: "{app}\wow-folder.txt"
Type: filesandordirs; Name: "{localappdata}\io.github.kwizzt.askclaude"
Type: dirifempty; Name: "{app}"

[Code]
function Relaunch: Boolean;
begin
  Result := ExpandConstant('{param:RELAUNCH|0}') = '1';
end;
