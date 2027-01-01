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
DisableReadyPage=yes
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

[Messages]
pt.WizardInstalling=Instalando
en.WizardInstalling=Installing
pt.InstallingLabel=Concluindo a instalação
en.InstallingLabel=Finishing the installation

[CustomMessages]
pt.InstallTitle=Instalar o anarchy-bot
en.InstallTitle=Install anarchy-bot
pt.InstallNote=A melhor configuração para este computador é escolhida automaticamente.
en.InstallNote=The best setup for this computer is chosen automatically.
pt.Install=Instalar
en.Install=Install
pt.Change=Alterar opções
en.Change=Change options
pt.Back=Voltar
en.Back=Back
pt.Open=Abrir
en.Open=Open
pt.OnThisComputer=Neste computador
en.OnThisComputer=On this computer
pt.OnThisComputerNote=Com ícone no menu e janela própria
en.OnThisComputerNote=With an icon in the menu and a window of its own
pt.OnServer=Em um servidor sem tela
en.OnServer=On a server with no screen
pt.OnServerNote=Sempre ativo, com acesso pelo navegador
en.OnServerNote=Always on, used through the browser
pt.ServerWindow=Será aberta uma janela de administrador, que informa o que será feito antes de começar. Feche-a ao terminar.
en.ServerWindow=An administrator window opens and says what will be done before it starts. Close it when done.
pt.ServerRefused=O Windows não autorizou o acesso de administrador. Nada foi instalado.
en.ServerRefused=Windows did not allow administrator access. Nothing was installed.
pt.AutoStart=Iniciar com o computador
en.AutoStart=Start with the computer
pt.AutoStartNote=Os bots são reativados automaticamente
en.AutoStartNote=The bots are started again automatically
pt.StopIt=Parar o anarchy-bot
en.StopIt=Stop anarchy-bot
pt.SeeCode=Ver o código do anarchy-bot
en.SeeCode=See the code of anarchy-bot
pt.CodeUse=Digite este código na tela do anarchy-bot. Vale por cinco minutos, uma vez. Enter fecha esta janela.
en.CodeUse=Type this code on the screen of anarchy-bot. It is good for five minutes, once. Enter closes this window.
pt.DeleteData=Apagar também as conversas, os backups e as chaves guardadas em %1? Não há como desfazer.
en.DeleteData=Also delete the conversations, backups and keys kept in %1? This cannot be undone.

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
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "anarchy-bot"; ValueData: """{app}\anarchy-botw.exe"" start"; Check: StartsWithWindows; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "anarchy-bot"; Check: not StartsWithWindows; Flags: deletevalue
; The screen of the program turns the same value on and off: see WantsAutoStart.

[Run]
; An update leaves running what was running.
Filename: "{app}\anarchy-botw.exe"; Parameters: "start"; Flags: nowait; Check: WasRunning

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

var
  Running: Boolean;
  { The first page has one button. "Alterar opções" shows the page with the rest. }
  Start, Rest: TWizardPage;
  Change: TNewButton;
  Changing, Leaving: Boolean;
  Server: TNewRadioButton;
  AutoStart: TNewCheckBox;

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

function StartsWithWindows(): Boolean;
begin
  Result := AutoStart.Checked;
end;

procedure Say(Page: TWizardPage; Text: String; Left, Top: Integer);
var
  Line: TNewStaticText;
begin
  Line := TNewStaticText.Create(Page);
  Line.Parent := Page.Surface;
  Line.Left := Left;
  Line.Top := Top;
  Line.Width := Page.SurfaceWidth - Left;
  Line.AutoSize := False;
  Line.WordWrap := True;
  Line.Caption := Text;
  Line.AdjustHeight();
end;

function Choice(Text: String; Top: Integer): TNewRadioButton;
begin
  Result := TNewRadioButton.Create(Rest);
  Result.Parent := Rest.Surface;
  Result.Top := Top;
  Result.Width := Rest.SurfaceWidth;
  Result.Height := ScaleY(20);
  Result.Caption := Text;
end;

procedure ShowTheRest(Sender: TObject);
begin
  Changing := True;
  WizardForm.NextButton.OnClick(WizardForm.NextButton);
end;

{ Installed before, it is as it is now, not as it was at the last install. A new install starts
  with Windows. `/TASKS=` says it for who installs with no window. }
function WantsAutoStart(): Boolean;
var
  Asked: String;
begin
  Asked := ExpandConstant('{param:TASKS|-}');
  if Asked <> '-' then
    Result := Pos('autostart', Asked) > 0
  else if FileExists(ExpandConstant('{localappdata}\Programs\anarchy-bot\anarchy-bot.exe')) then
    Result := RegValueExists(HKCU, RunKey, 'anarchy-bot')
  else
    Result := True;
end;

procedure InitializeWizard();
var
  Computer: TNewRadioButton;
  Under: Integer;
begin
  Start := CreateCustomPage(wpWelcome, CustomMessage('InstallTitle'), '');
  Say(Start, CustomMessage('InstallNote'), 0, 0);
  Change := TNewButton.Create(WizardForm);
  Change.Parent := WizardForm.NextButton.Parent;
  Change.SetBounds(ScaleX(12), WizardForm.NextButton.Top, ScaleX(110),
    WizardForm.NextButton.Height);
  Change.Anchors := [akLeft, akBottom];
  Change.Caption := CustomMessage('Change');
  Change.OnClick := @ShowTheRest;

  Rest := CreateCustomPage(Start.ID, CustomMessage('Change'), '');
  Under := ScaleX(20);
  Computer := Choice(CustomMessage('OnThisComputer'), 0);
  Computer.Checked := True;
  Say(Rest, CustomMessage('OnThisComputerNote'), Under, ScaleY(22));
  Server := Choice(CustomMessage('OnServer'), ScaleY(48));
  Say(Rest, CustomMessage('OnServerNote'), Under, ScaleY(70));
  Say(Rest, CustomMessage('ServerWindow'), Under, ScaleY(88));
  AutoStart := TNewCheckBox.Create(Rest);
  AutoStart.Parent := Rest.Surface;
  AutoStart.Top := ScaleY(136);
  AutoStart.Width := Rest.SurfaceWidth;
  AutoStart.Height := ScaleY(20);
  AutoStart.Caption := CustomMessage('AutoStart');
  AutoStart.Checked := WantsAutoStart();
  Say(Rest, CustomMessage('AutoStartNote'), Under, ScaleY(158));
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := (PageID = Rest.ID) and not Changing;
end;

function BackButtonClick(CurPageID: Integer): Boolean;
begin
  Changing := False;
  Result := True;
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  Change.Visible := CurPageID = Start.ID;
  if (CurPageID = Start.ID) or (CurPageID = Rest.ID) then
    WizardForm.NextButton.Caption := CustomMessage('Install');
  if CurPageID = Rest.ID then
    WizardForm.BackButton.Caption := CustomMessage('Back');
  if CurPageID = wpFinished then
    WizardForm.NextButton.Caption := CustomMessage('Open');
end;

{ A server is put by the installer of the terminal, which needs to be administrator: it says what
  it will do, waits, and shows how to come in. Nothing of the setup of one person stays. }
function PutOnServer(): Boolean;
var
  Folder: String;
  Code: Integer;
begin
  ExtractTemporaryFiles('{app}\*');
  Folder := ExpandConstant('{tmp}\{{app}');
  StringChangeEx(Folder, '''', '''''', True);
  Result := ShellExec('runas', ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
    '-NoProfile -ExecutionPolicy Bypass -Command "& ''' + Folder + '\install.ps1'' install ' +
    '--server --unpacked ''' + Folder + '''; Read-Host"', '', SW_SHOWNORMAL,
    ewWaitUntilTerminated, Code);
end;

function NextButtonClick(CurPageID: Integer): Boolean;
var
  Code: Integer;
begin
  Result := True;
  if (CurPageID = Rest.ID) and Server.Checked then
  begin
    Result := False;
    if PutOnServer() then
    begin
      Leaving := True;
      WizardForm.Close;
    end
    else
      MsgBox(CustomMessage('ServerRefused'), mbError, MB_OK);
  end;
  if (CurPageID = wpFinished) and not WizardSilent() then
    Exec(ExpandConstant('{app}\anarchy-botw.exe'), 'open', '', SW_SHOWNORMAL, ewNoWait, Code);
end;

procedure CancelButtonClick(CurPageID: Integer; var Cancel, Confirm: Boolean);
begin
  Confirm := not Leaving;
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
