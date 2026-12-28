; Built by installer/build.ps1. Installs for the current user, without administrator rights.
; AppId never changes, so this also updates versions from before the app was renamed.
; Only for updating from before 0.17.0. See app/src/old.rs for when these can go.
#define RenamedFrom "Ask Claude"
#define OldFolder "AskClaude"
#define OldProgram "ask-claude.exe"

[Setup]
DisableWelcomePage=no
AppId={{6E0B1D52-4A0C-4B0B-9C39-5B8C1F2C7A41}
AppName=Sagestone (unofficial)
AppVersion={#Version}
AppPublisher=kwizzt
AppPublisherURL=https://github.com/kwizzt/wow-ask-addon
DefaultDirName={code:Place}
UsePreviousAppDir=no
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
UninstallDisplayIcon={app}\Sagestone.exe
UninstallDisplayName=Sagestone (unofficial)

[Messages]
SelectDirLabel3=Setup will put Sagestone in this folder. Your settings and the addon in WoW stay where they are.
WelcomeLabel2=This installs Sagestone, which asks Claude your questions from World of Warcraft: Forever, and adds its addon to the game.%n%nBlizzard has not approved this app. While it is open and not paused, it checks the text you copy for the addon's marker and ignores everything else.

[Tasks]
Name: "startup"; Description: "Start Sagestone with Windows"; Flags: unchecked

[Files]
Source: "..\app\target\release\sagestone.exe"; DestDir: "{app}"; DestName: "Sagestone.exe"; Flags: ignoreversion
Source: "..\app\fonts\FONTS.txt"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
Type: files; Name: "{autoprograms}\{#RenamedFrom}.lnk"
Type: files; Name: "{autodesktop}\{#RenamedFrom}.lnk"

[Icons]
Name: "{autoprograms}\Sagestone"; Filename: "{app}\Sagestone.exe"
Name: "{autodesktop}\Sagestone"; Filename: "{app}\Sagestone.exe"

[Run]
Filename: "{app}\Sagestone.exe"; Description: "Open Sagestone"; Flags: postinstall nowait skipifsilent
Filename: "{app}\Sagestone.exe"; Parameters: "--hidden"; Flags: nowait; Check: Relaunch

[UninstallRun]
Filename: "{app}\Sagestone.exe"; Parameters: "--remove"; RunOnceId: "RemoveAddon"

[UninstallDelete]
Type: files; Name: "{localappdata}\Sagestone\settings.json"
Type: files; Name: "{localappdata}\Sagestone\wow-folder.txt"
Type: files; Name: "{localappdata}\Sagestone\past.json"
Type: dirifempty; Name: "{localappdata}\Sagestone"
Type: files; Name: "{localappdata}\{#OldFolder}\settings.json"
Type: files; Name: "{localappdata}\{#OldFolder}\wow-folder.txt"
Type: dirifempty; Name: "{localappdata}\{#OldFolder}"
Type: dirifempty; Name: "{app}"

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  RunName = 'Sagestone'; // the app's own switch for this uses the same entry
  OldRunName = '{#RenamedFrom}';
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{6E0B1D52-4A0C-4B0B-9C39-5B8C1F2C7A41}_is1';
var
  OldPlace: String; // where it was, if this setup moves it
  TaskShown: Boolean;

// Where it is now, except that the folder with the old name is left for a new one.
function Place(Param: String): String;
begin
  if not RegQueryStringValue(HKCU, UninstallKey, 'Inno Setup: App Path', Result) or (Result = '')
    or (CompareText(RemoveBackslash(Result), ExpandConstant('{localappdata}\{#OldFolder}')) = 0) then
    Result := ExpandConstant('{localappdata}\Sagestone');
end;

function StartsWithWindows: Boolean;
begin
  Result := RegValueExists(HKCU, RunKey, RunName) or RegValueExists(HKCU, RunKey, OldRunName);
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

// The program can stay in use for a moment after it was closed.
procedure RemoveProgram(Path: String);
var
  Tries: Integer;
begin
  for Tries := 1 to 20 do begin
    if not FileExists(Path) or DeleteFile(Path) then break;
    Sleep(250);
  end;
end;

procedure RemoveOldPlace;
begin
  OldPlace := AddBackslash(OldPlace);
  RemoveProgram(OldPlace + 'Sagestone.exe');
  RemoveProgram(OldPlace + '{#OldProgram}');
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
    // Setup itself only closes a program whose files it replaces, not one with the old name or in another folder.
    Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM {#OldProgram}', '', SW_HIDE, ewWaitUntilTerminated, Code);
    if OldPlace <> '' then Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM Sagestone.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  end;
  if Step = ssPostInstall then begin
    if OldPlace <> '' then RemoveOldPlace;
    RemoveProgram(ExpandConstant('{app}\{#OldProgram}'));
    // An update asks nothing, so it keeps what you chose.
    if WizardIsTaskSelected('startup') or (WizardSilent and StartsWithWindows) then
      RegWriteStringValue(HKCU, RunKey, RunName, ExpandConstant('"{app}\Sagestone.exe" --hidden'))
    else
      RegDeleteValue(HKCU, RunKey, RunName);
    RegDeleteValue(HKCU, RunKey, OldRunName);
  end;
end;

function Relaunch: Boolean;
begin
  Result := ExpandConstant('{param:RELAUNCH|0}') = '1';
end;
