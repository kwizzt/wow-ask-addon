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
DisableDirPage=no
UsePreviousTasks=no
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
SelectDirLabel3=Setup will put Sagestone in this folder. Your settings and the addon in WoW stay where they are.
WelcomeLabel2=This installs Sagestone, which asks Claude your questions from World of Warcraft: Forever, and adds its addon to the game.%n%nBlizzard has not approved this app. While it is open and not paused, it checks the text you copy for the addon's marker and ignores everything else.

[Tasks]
Name: "startup"; Description: "Start Sagestone with Windows"; Flags: unchecked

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
Type: files; Name: "{localappdata}\AskClaude\settings.json"
Type: files; Name: "{localappdata}\AskClaude\wow-folder.txt"
Type: filesandordirs; Name: "{localappdata}\io.github.kwizzt.askclaude"
Type: dirifempty; Name: "{localappdata}\AskClaude"
Type: dirifempty; Name: "{app}"

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  RunName = 'Ask Claude'; // the app's own switch for this uses the same entry
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{6E0B1D52-4A0C-4B0B-9C39-5B8C1F2C7A41}_is1';
var
  OldPlace: String; // where it was, if this setup moves it
  TaskShown: Boolean;

function StartsWithWindows: Boolean;
begin
  Result := RegValueExists(HKCU, RunKey, RunName);
end;

// Shows how it is set now, which may have been changed in the app since the last setup.
procedure CurPageChanged(Page: Integer);
begin
  if (Page = wpSelectTasks) and not TaskShown then begin
    TaskShown := True;
    if StartsWithWindows then WizardSelectTasks('startup');
  end;
end;

// Without administrator rights some folders are closed to us, and to later updates.
function CanWrite(Folder: String): Boolean;
var
  Test: String;
begin
  if DirExists(Folder) then begin
    Test := AddBackslash(Folder) + 'sagestone-test.tmp';
    Result := SaveStringToFile(Test, 'test', False);
    if Result then DeleteFile(Test);
    exit;
  end;
  while not DirExists(Folder) and (ExtractFileDir(Folder) <> Folder) do Folder := ExtractFileDir(Folder);
  Test := AddBackslash(Folder) + 'sagestone-test.tmp';
  Result := CreateDir(Test);
  if Result then RemoveDir(Test);
end;

function NextButtonClick(Page: Integer): Boolean;
begin
  Result := True;
  if (Page = wpSelectDir) and not CanWrite(RemoveBackslashUnlessRoot(WizardDirValue)) then begin
    MsgBox('Sagestone can''t write to that folder without administrator rights. Pick another one, such as a folder of your own.', mbError, MB_OK);
    Result := False;
  end;
end;

procedure RemoveOldPlace;
var
  Tries: Integer;
begin
  OldPlace := AddBackslash(OldPlace);
  // The program can stay in use for a moment after it was closed.
  for Tries := 1 to 20 do begin
    if not FileExists(OldPlace + 'ask-claude.exe') or DeleteFile(OldPlace + 'ask-claude.exe') then break;
    Sleep(250);
  end;
  DeleteFile(OldPlace + 'FONTS.txt');
  DeleteFile(OldPlace + 'unins000.exe');
  DeleteFile(OldPlace + 'unins000.dat');
  DeleteFile(OldPlace + 'unins000.msg');
  RemoveDir(OldPlace); // only works if nothing else is in it
end;

procedure CurStepChanged(Step: TSetupStep);
var
  Code: Integer;
begin
  if Step = ssInstall then begin
    if not RegQueryStringValue(HKCU, UninstallKey, 'Inno Setup: App Path', OldPlace) then OldPlace := '';
    if CompareText(RemoveBackslash(OldPlace), RemoveBackslash(ExpandConstant('{app}'))) = 0 then OldPlace := '';
    // Setup itself only closes a program whose files it replaces, and this one is in another folder.
    if OldPlace <> '' then Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM ask-claude.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  end;
  if Step = ssPostInstall then begin
    if OldPlace <> '' then RemoveOldPlace;
    // An update asks nothing, so it keeps what you chose.
    if WizardIsTaskSelected('startup') or (WizardSilent and StartsWithWindows) then
      RegWriteStringValue(HKCU, RunKey, RunName, ExpandConstant('"{app}\ask-claude.exe" --hidden'))
    else
      RegDeleteValue(HKCU, RunKey, RunName);
  end;
end;

function Relaunch: Boolean;
begin
  Result := ExpandConstant('{param:RELAUNCH|0}') = '1';
end;
