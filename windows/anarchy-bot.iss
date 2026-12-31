; The installer of Windows, for whoever runs it alone: nothing asks to be administrator. Built by
; the package workflow with `iscc /DVersion=… /DBuild=…`, `Build` being the folder of the programs.
; It also makes anarchy-bot.ico, out of the mark of the screen.

[Setup]
AppId={{C30866E4-B454-4019-A0BC-5657584BAA41}
AppName=anarchy-bot
AppVersion={#Version}
DefaultDirName={localappdata}\Programs\anarchy-bot
DefaultGroupName=anarchy-bot
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableDirPage=yes
DisableProgramGroupPage=yes
SetupIconFile=anarchy-bot.ico
UninstallDisplayIcon={app}\anarchy-botw.exe
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
OutputBaseFilename=anarchy-bot-setup-x64
OutputDir={#Build}

[Languages]
Name: "pt"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
pt.AutoStart=Iniciar o anarchy-bot junto com o Windows
en.AutoStart=Start anarchy-bot with Windows
pt.StopIt=Parar o anarchy-bot
en.StopIt=Stop anarchy-bot
pt.SeeCode=Ver o código do anarchy-bot
en.SeeCode=See the code of anarchy-bot
pt.CodeUse=Digite este código na tela do anarchy-bot. Vale por cinco minutos, uma vez. Enter fecha esta janela.
en.CodeUse=Type this code on the screen of anarchy-bot. It is good for five minutes, once. Enter closes this window.
pt.OpenNow=Abrir o anarchy-bot agora
en.OpenNow=Open anarchy-bot now
pt.DeleteData=Apagar também as conversas, os backups e as chaves guardadas em %1? Não há como desfazer.
en.DeleteData=Also delete the conversations, backups and keys kept in %1? This cannot be undone.

[Tasks]
; Off unless the person asks. What was chosen is kept by an update.
Name: "autostart"; Description: "{cm:AutoStart}"; Flags: unchecked

[Files]
Source: "{#Build}\anarchy-bot.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Build}\anarchy-botw.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Build}\anarchy-voice.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Build}\LICENSE.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Build}\NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
; The installer of the terminal, which `anarchy-bot update` and `uninstall` run.
Source: "install.ps1"; DestDir: "{app}"; Flags: ignoreversion

[UninstallDelete]
Type: files; Name: "{app}\install.env"

[InstallDelete]
; The icon is inside the programs now.
Type: files; Name: "{app}\anarchy-bot.ico"

[Icons]
Name: "{group}\anarchy-bot"; Filename: "{app}\anarchy-botw.exe"; Parameters: "open"
Name: "{group}\{cm:StopIt}"; Filename: "{app}\anarchy-botw.exe"; Parameters: "stop"
Name: "{group}\{cm:SeeCode}"; Filename: "{app}\anarchy-bot.exe"; Parameters: "code --wait ""{cm:CodeUse}"""

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "anarchy-bot"; ValueData: """{app}\anarchy-botw.exe"" start"; Tasks: autostart; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "anarchy-bot"; Tasks: not autostart; Flags: deletevalue
; The screen of the program turns the same value on and off: see CurPageChanged.

[Run]
; An update leaves running what was running.
Filename: "{app}\anarchy-botw.exe"; Parameters: "start"; Flags: nowait; Check: WasRunning
Filename: "{app}\anarchy-botw.exe"; Parameters: "open"; Description: "{cm:OpenNow}"; Flags: postinstall nowait skipifsilent

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

var
  Running: Boolean;

{ Stops the server that is installed. True when one was running. }
function Stop(): Boolean;
var
  Code: Integer;
begin
  Result := Exec(ExpandConstant('{app}\anarchy-bot.exe'), 'stop', '', SW_HIDE,
    ewWaitUntilTerminated, Code) and (Code = 0);
end;

function WasRunning(): Boolean;
begin
  Result := Running;
end;

{ Whether this program runs: it cannot be written over then. }
function InUse(Name: String): Boolean;
var
  Path: String;
  Held: TFileStream;
begin
  Result := False;
  Path := ExpandConstant('{app}\') + Name;
  if FileExists(Path) then
    try
      Held := TFileStream.Create(Path, fmOpenReadWrite or fmShareExclusive);
      Held.Free;
    except
      Result := True;
    end;
end;

{ Stops the server, waiting for one that is still starting, which is not there to be stopped yet.
  True when one was running. }
function StopWhatRuns(): Boolean;
var
  Left: Integer;
begin
  Result := Stop();
  for Left := 1 to 50 do
  begin
    if not (InUse('anarchy-bot.exe') or InUse('anarchy-botw.exe')) then
      Break;
    Sleep(300);
    if Stop() then
      Result := True;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Running := StopWhatRuns();
  Result := '';
end;

{ How the program was put here, for its commands of the terminal. }
procedure CurStepChanged(CurStep: TSetupStep);
var
  Lines: TArrayOfString;
begin
  if CurStep = ssPostInstall then
  begin
    SetArrayLength(Lines, 2);
    Lines[0] := 'KIND=computer';
    Lines[1] := 'INSTALLER=' + ExpandConstant('{app}\install.ps1');
    SaveStringsToUTF8File(ExpandConstant('{app}\install.env'), Lines, False);
  end;
end;

{ Installed before, it is as it is now, not as it was at the last install. }
procedure CurPageChanged(CurPageID: Integer);
begin
  if (CurPageID = wpSelectTasks) and FileExists(ExpandConstant('{app}\anarchy-bot.exe')) then
    if RegValueExists(HKCU, RunKey, 'anarchy-bot') then
      WizardSelectTasks('autostart')
    else
      WizardSelectTasks('!autostart');
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Data: String;
begin
  if Step = usUninstall then
  begin
    StopWhatRuns();
    RegDeleteValue(HKCU, RunKey, 'anarchy-bot');
  end;
  if Step = usPostUninstall then
  begin
    { The data stays, unless the person says otherwise: a silent removal keeps it. }
    Data := ExpandConstant('{localappdata}\anarchy-bot');
    if DirExists(Data) and (SuppressibleMsgBox(FmtMessage(CustomMessage('DeleteData'), [Data]),
      mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES) then
      DelTree(Data, True, True, True);
  end;
end;
