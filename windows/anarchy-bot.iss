; The installer of Windows, for whoever runs it alone: only a server asks to be administrator. Built by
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
pt.ServerTerms=O Windows pedirá autorização. O servidor fica acessível pela internet, com certificado da Let's Encrypt, cujos termos você aceita ao instalar. O Claude Code e o Codex vêm dos sites oficiais. Os bots podem ler o que o servidor guarda, inclusive as senhas salvas.
en.ServerTerms=Windows will ask for permission. The server is reachable over the internet, with a Let's Encrypt certificate, whose terms you accept by installing it. Claude Code and Codex come from their official sites. The bots can read what the server keeps, saved passwords included.
pt.ServerTitle=Instalando o servidor
en.ServerTitle=Installing the server
pt.Doing_check=Verificando este computador
en.Doing_check=Checking this computer
pt.Doing_internet=Verificando a conexão
en.Doing_internet=Checking the connection
pt.Doing_disk=Verificando o espaço em disco
en.Doing_disk=Checking the disk space
pt.Doing_program=Instalando o programa
en.Doing_program=Installing the program
pt.Doing_service=Configurando o servidor
en.Doing_service=Setting up the server
pt.Doing_tools=Instalando o Claude Code e o Codex
en.Doing_tools=Installing Claude Code and Codex
pt.Doing_start=Iniciando o servidor
en.Doing_start=Starting the server
pt.Doing_entry=Preparando a página de entrada
en.Doing_entry=Preparing the sign-in page
pt.DoneTitle=Servidor instalado
en.DoneTitle=Server installed
pt.DoneText=A página de entrada foi aberta no navegador.
en.DoneText=The sign-in page was opened in the browser.
pt.DoneCode=Confira se a página mostra o código %1.
en.DoneCode=Check that the page shows the code %1.
pt.FailedTitle=O servidor não foi instalado
en.FailedTitle=The server was not installed
pt.Failed_internet=Não foi possível acessar a internet. Verifique a conexão e tente novamente.
en.Failed_internet=The internet could not be reached. Check the connection and try again.
pt.Failed_clock=A data e a hora deste computador estão incorretas. Ajuste-as nas configurações do Windows e tente novamente.
en.Failed_clock=The date and time of this computer are wrong. Set them in the settings of Windows and try again.
pt.Failed_disk=Não há espaço suficiente em disco. Libere espaço e tente novamente.
en.Failed_disk=There is not enough disk space. Free some space and try again.
pt.Failed_port=Outro programa deste computador já atende conexões da web, como outro servidor. Encerre esse programa e tente novamente.
en.Failed_port=Another program on this computer already serves web connections, such as another server. Close it and try again.
pt.Failed_folder=Há dados de um servidor criados por outra conta deste computador. A instalação precisa ser feita por essa conta.
en.Failed_folder=There is data of a server made by another account of this computer. That account has to do the installation.
pt.Failed_here=O anarchy-bot já está instalado neste computador para uso pessoal. Desinstale-o, o que mantém os dados, e tente novamente.
en.Failed_here=anarchy-bot is already installed on this computer for personal use. Uninstall it, which keeps the data, and try again.
pt.Failed_program=Não foi possível instalar o programa. Tente novamente.
en.Failed_program=The program could not be installed. Try again.
pt.Failed_service=Não foi possível configurar o servidor. Tente novamente.
en.Failed_service=The server could not be set up. Try again.
pt.Failed_start=O servidor foi instalado, mas não iniciou. Tente novamente.
en.Failed_start=The server was installed but did not start. Try again.
pt.Failed_entry=O servidor foi instalado, mas a página de entrada não pôde ser preparada. Tente novamente.
en.Failed_entry=The server was installed, but the sign-in page could not be prepared. Try again.
pt.Failed_other=Não foi possível concluir a instalação. Tente novamente.
en.Failed_other=The installation could not be finished. Try again.
pt.TryAgain=Tentar novamente
en.TryAgain=Try again
pt.Close=Fechar
en.Close=Close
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
  Changing: Boolean;
  Server: TNewRadioButton;
  AutoStart: TNewCheckBox;
  { A server is installed unseen: this shows how far it is, and how it ended. }
  Progress: TOutputMarqueeProgressWizardPage;
  Outcome: TWizardPage;
  OutcomeText: TNewStaticText;
  Tried, Installed: Boolean;
  EntryCode: String;
  Following: Longword;

function SetTimer(Window, Id, Every, Callback: Longword): Longword;
  external 'SetTimer@user32.dll stdcall';
function KillTimer(Window, Id: Longword): Boolean;
  external 'KillTimer@user32.dll stdcall';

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

function Say(Page: TWizardPage; Text: String; Left, Top: Integer): TNewStaticText;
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
  Result := Line;
end;

{ What the installation of the server leaves for this window, in a folder only this person reads. }
function Handed(Name: String): String;
begin
  Result := ExpandConstant('{tmp}\window\') + Name;
end;

function Stage(): String;
var
  Text: AnsiString;
begin
  Result := '';
  if LoadStringFromFile(Handed('stage'), Text) then
    Result := String(Text);
end;

{ The words of `Kind` for where the installation is, or for `Other` when there are none for it. }
function Words(Kind, Known, Other: String): String;
var
  Reached: String;
begin
  Reached := Stage();
  if (Reached = '') or (Pos(',' + Reached + ',', ',' + Known + ',') = 0) then
    Reached := Other;
  Result := CustomMessage(Kind + Reached);
end;

procedure Follow(Window, Msg, Id, Time: Longword);
begin
  Progress.SetText(Words('Doing_', 'internet,disk,program,service,tools,start,entry', 'check'), '');
  Progress.Animate;
end;

{ A server is put by the installer of the terminal, which needs to be administrator: Windows asks
  the person, and it runs unseen. False when Windows did not let it. Nothing of the setup of one
  person stays. }
function PutOnServer(): Boolean;
var
  Folder, Link, Log: String;
  Entry: TArrayOfString;
  Timer: Longword;
  Code: Integer;
begin
  ExtractTemporaryFiles('{app}\*');
  Folder := ExpandConstant('{tmp}\{{app}');
  DelTree(ExpandConstant('{tmp}\window'), True, True, True);
  ForceDirectories(ExpandConstant('{tmp}\window'));
  Progress.SetText(CustomMessage('Doing_check'), '');
  Progress.Show;
  Timer := SetTimer(0, 0, 300, Following);
  try
    Result := ShellExec('runas', ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
      '-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File "' + Folder +
      '\install.ps1" install --server --yes --unpacked "' + Folder + '" --window "' +
      ExpandConstant('{tmp}\window') + '"', '', SW_HIDE, ewWaitUntilTerminated, Code);
  finally
    KillTimer(0, Timer);
    Progress.Hide;
  end;
  if not Result then
  begin
    MsgBox(CustomMessage('ServerRefused'), mbError, MB_OK);
    Exit;
  end;
  Tried := True;
  Installed := (Code = 0) and LoadStringsFromFile(Handed('entry'), Entry) and
    (GetArrayLength(Entry) = 2);
  if Installed then
  begin
    DeleteFile(Handed('entry'));
    Link := Entry[0];
    EntryCode := Entry[1];
    ShellExec('open', Link, '', '', SW_SHOWNORMAL, ewNoWait, Code);
  end
  else
  begin
    { Only for who gives support: nothing on the screen says where it is. }
    Log := ExpandConstant('{localappdata}\anarchy-bot-setup.log');
    FileCopy(Handed('log'), Log, False);
  end;
end;

{ The page of how it ended, with its buttons. }
procedure Tell();
var
  Title: String;
begin
  WizardForm.BackButton.Visible := False;
  if Installed then
  begin
    Title := CustomMessage('DoneTitle');
    OutcomeText.Caption := CustomMessage('DoneText');
    if EntryCode <> '' then
      OutcomeText.Caption := OutcomeText.Caption + ' ' +
        FmtMessage(CustomMessage('DoneCode'), [EntryCode]);
    WizardForm.NextButton.Caption := CustomMessage('Close');
    WizardForm.CancelButton.Visible := False;
  end
  else
  begin
    Title := CustomMessage('FailedTitle');
    OutcomeText.Caption := Words('Failed_',
      'internet,clock,disk,port,folder,here,program,service,start,entry', 'other');
    WizardForm.NextButton.Caption := CustomMessage('TryAgain');
    WizardForm.CancelButton.Caption := CustomMessage('Close');
  end;
  WizardForm.PageNameLabel.Caption := Title;
  OutcomeText.AdjustHeight();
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
  Say(Rest, CustomMessage('ServerTerms'), Under, ScaleY(88));
  AutoStart := TNewCheckBox.Create(Rest);
  AutoStart.Parent := Rest.Surface;
  AutoStart.Top := ScaleY(164);
  AutoStart.Width := Rest.SurfaceWidth;
  AutoStart.Height := ScaleY(20);
  AutoStart.Caption := CustomMessage('AutoStart');
  AutoStart.Checked := WantsAutoStart();
  Say(Rest, CustomMessage('AutoStartNote'), Under, ScaleY(186));

  Outcome := CreateCustomPage(Rest.ID, CustomMessage('ServerTitle'), '');
  OutcomeText := Say(Outcome, '', 0, 0);
  Progress := CreateOutputMarqueeProgressPage(CustomMessage('ServerTitle'), '');
  Following := CreateCallback(@Follow);
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := ((PageID = Rest.ID) and not Changing) or ((PageID = Outcome.ID) and not Tried);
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
  if CurPageID = Outcome.ID then
    Tell();
end;

function NextButtonClick(CurPageID: Integer): Boolean;
var
  Code: Integer;
begin
  Result := True;
  if (CurPageID = Rest.ID) and Server.Checked then
    Result := PutOnServer();
  if CurPageID = Outcome.ID then
  begin
    Result := False;
    if Installed then
      WizardForm.Close
    else if PutOnServer() then
      Tell();
  end;
  if (CurPageID = wpFinished) and not WizardSilent() then
    Exec(ExpandConstant('{app}\anarchy-botw.exe'), 'open', '', SW_SHOWNORMAL, ewNoWait, Code);
end;

procedure CancelButtonClick(CurPageID: Integer; var Cancel, Confirm: Boolean);
begin
  { Once a server was tried, there is nothing left to give up. }
  Confirm := not Tried;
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
