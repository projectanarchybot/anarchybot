# Puts anarchy-bot on this Windows: for the person at this computer, or as a service of a server,
# which runs with nobody signed in and is reached through HTTPS. It says what it will do and waits
# for Enter; running it again fixes what is not right and goes on where it stopped.
#
#   irm https://github.com/projectanarchybot/anarchybot/releases/latest/download/install.ps1 | iex
#
#   powershell -File install.ps1 [install] [--computer|--server] [--domain team.example.com] [--yes]
#   powershell -File install.ps1 update | status
#   powershell -File install.ps1 auto     what a server installed here is changed by when its button
#                                         is pressed
#   powershell -File install.ps1 uninstall [--delete-data] [--yes]
#
# `--domain` is only for whoever has one; `--certificate <file> --certificate-key <file>` are its
# own certificate. `--no-tools` leaves the bots without Claude Code and Codex. `ANARCHY_NO_MAP=1`
# keeps a server from ever saying that it exists, `ANARCHY_NO_ACCOUNTS=1` keeps it out of the
# service of accounts and `ANARCHY_NO_REPORTS=1` keeps what people report of an answer in it.
# `--version 1.2.0` takes that version instead of the last, and `--from <file>` one already here,
# with its SHA256SUMS beside it, and `--unpacked <folder>` puts a server with the files the setup
# of Windows brought. That setup runs it unseen and gives `--window <folder>`, private to the person,
# where this leaves how far it is (`stage`), what was said (`log`) and how to get in (`entry`).
#
# Kept in plain ASCII: what comes by `irm` is read as Latin, so accents are written as entities.

function Invoke-AnarchyInstall([string[]]$Words) {
    Set-StrictMode -Version 3
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    # Windows PowerShell started from PowerShell 7 by way of another program, as `anarchy-bot
    # update` is, looks for its own commands among the modules of 7, and does not find them.
    if ($PSVersionTable.PSVersion.Major -lt 6) {
        $env:PSModulePath = ($env:PSModulePath -split ';' | Where-Object { $_ -notmatch '\\PowerShell\\' }) -join ';'
    }
    [Net.ServicePointManager]::SecurityProtocol = 'Tls12'

    $releases = 'https://github.com/projectanarchybot/anarchybot/releases'
    # The public keys that sign the sums, written here by the packaging from release-keys.txt. With
    # none, only the sum is checked.
    $keys = ''
    $name = 'anarchy-bot'
    $programs = Join-Path $env:ProgramFiles $name
    $state = Join-Path $env:ProgramData $name
    $data = Join-Path $state 'data'
    $bots = Join-Path $state 'bots'
    # The account the bots run in, its service, and the copies of the program that stand for what
    # they use.
    $botsUser = 'anarchy-bots'
    $hands = "$name-bots"
    $agent = Join-Path $programs 'agent'
    $mine = Join-Path $env:LOCALAPPDATA "Programs\$name"
    $portuguese = (Get-UICulture).TwoLetterISOLanguageName -eq 'pt'

    # `T <english> <portuguese>`: the one of the language of this Windows.
    function T([string]$english, [string]$other) {
        if ($portuguese) { [Net.WebUtility]::HtmlDecode($other) } else { $english }
    }
    function Say([string]$text, [string]$colour) {
        if ($colour -and -not $env:NO_COLOR) { Write-Host $text -ForegroundColor $colour } else { Write-Host $text }
    }
    function Item([string]$text) { Say "  - $text" }
    function Step([string]$english, [string]$other) { Say "$([char]0x2713) $(T $english $other)" Green }

    $options = @{ command = 'install' }
    $Words = @($Words | Where-Object { $_ })
    for ($at = 0; $at -lt $Words.Count; $at++) {
        $word = $Words[$at] -replace '^-+', ''
        switch ($word) {
            { $_ -in 'install', 'setup', 'update', 'status', 'uninstall', 'apply', 'auto' } { $options.command = $_ }
            { $_ -in 'yes', 'computer', 'server', 'delete-data', 'no-tools' } { $options[$_] = $true }
            { $_ -in 'domain', 'from', 'version', 'certificate', 'certificate-key', 'unpacked', 'window' } {
                if ($at + 1 -ge $Words.Count) { throw (T "$word needs a value" "$word precisa de um valor") }
                $options[$word] = $Words[++$at]
            }
            default { throw (T "it does not know $word" "$word n&atilde;o &eacute; reconhecido") }
        }
    }

    if ($options['window']) { $null = Start-Transcript -Path (Join-Path $options['window'] 'log') }

    # How far this is, which is also what a failure stopped at.
    function Stage([string]$is) {
        if (-not $options['window']) { return }
        # Read at the same time: one word missed is not a reason to stop.
        try { [IO.File]::WriteAllText((Join-Path $options['window'] 'stage'), $is) } catch { }
    }

    # The way in of this computer, where nothing is asked, for the setup to open. Handed over and
    # never said: whoever opens it has the server.
    function HandEntry {
        $here = "http://127.0.0.1:$(Setting 'PORT')"
        $way = "$(ProgramSays $programs @('link', '--data', $data, '--address', $here))"
        [IO.File]::WriteAllText((Join-Path $options['window'] 'entry'), $way)
    }

    function IsAdministrator {
        $who = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
        $who.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    }

    function Existing {
        if (Test-Path (Join-Path $programs 'install.env')) { 'server' }
        elseif (Test-Path (Join-Path $mine "$name.exe")) { 'computer' }
    }

    function Setting([string]$of) {
        $file = Join-Path $programs 'install.env'
        if (-not (Test-Path $file)) { return }
        foreach ($line in Get-Content $file -Encoding UTF8) {
            if ($line.StartsWith("$of=")) { return $line.Substring($of.Length + 1) }
        }
    }

    function Confirm([string]$question) {
        if ($options['yes']) { return 'yes' }
        if ([Console]::IsInputRedirected) {
            throw (T 'say --yes to go on without being asked' 'diga --yes para continuar sem perguntas')
        }
        $answer = Read-Host $question
        if ($answer -in '', 'y', 's') { return 'yes' }
        if ($answer -eq 'm') { return 'change' }
        throw (T 'nothing was changed' 'nada foi alterado')
    }

    # --- What is checked before anything changes ---------------------------------------------

    function CheckInternet {
        if ($options['from']) { return }
        Stage 'internet'
        try { $head = Invoke-WebRequest -UseBasicParsing -Method Head -Uri $releases -TimeoutSec 20 }
        catch {
            throw (T 'no way to reach github.com. Check the internet of this machine and run this again' `
                    'n&atilde;o foi poss&iacute;vel acessar o github.com. Verifique a internet desta m&aacute;quina e execute novamente')
        }
        $there = [DateTimeOffset]::Parse([string]$head.Headers['Date'], [Globalization.CultureInfo]::InvariantCulture)
        if ([Math]::Abs(([DateTimeOffset]::UtcNow - $there).TotalSeconds) -gt 300) {
            Stage 'clock'
            throw (T 'the clock of this machine is wrong, and certificates depend on it. Run: w32tm /resync' `
                    'o rel&oacute;gio desta m&aacute;quina est&aacute; errado, e os certificados dependem dele. Rode: w32tm /resync')
        }
    }

    function CheckRoom([int]$megabytes, [string]$folder) {
        Stage 'disk'
        $drive = New-Object IO.DriveInfo ([IO.Path]::GetPathRoot($folder))
        $free = [int]($drive.AvailableFreeSpace / 1MB)
        if ($free -lt $megabytes) {
            throw (T "the disk is full: $($drive.Name) has $free MB free and this takes $megabytes MB. Free some space and run this again" `
                    "o disco est&aacute; cheio: $($drive.Name) tem $free MB livres e isto precisa de $megabytes MB. Libere espa&ccedil;o e execute novamente")
        }
    }

    function Holder([int]$port) {
        $listening = Get-NetTCPConnection -LocalPort $port -State Listen -ErrorAction SilentlyContinue
        if ($listening) { (Get-Process -Id @($listening)[0].OwningProcess).ProcessName }
    }

    function PublicAddress {
        $near = '^(0\.|10\.|127\.|169\.254\.|192\.168\.|172\.(1[6-9]|2[0-9]|3[01])\.|100\.(6[4-9]|[7-9][0-9]|1[01][0-9]|12[0-7])\.)'
        $own = Get-NetIPAddress -AddressFamily IPv4 | Where-Object { $_.IPAddress -notmatch $near } |
            Select-Object -First 1
        if ($own) { return $own.IPAddress }
        try {
            $trace = Invoke-RestMethod -Uri 'https://cloudflare.com/cdn-cgi/trace' -TimeoutSec 10
            if ($trace -match '(?m)^ip=(.+)$') { return $Matches[1].Trim() }
        } catch { }
        throw (T 'could not tell the address of this server: give --domain' `
                'n&atilde;o foi poss&iacute;vel descobrir o endere&ccedil;o deste servidor: informe --domain')
    }

    # --- Getting the program -------------------------------------------------------------------

    # Git brings an OpenSSL that reads these signatures; Windows has none of its own.
    function OpenSsl {
        $found = @(
            (Get-Command openssl.exe -ErrorAction SilentlyContinue | ForEach-Object Source),
            (Join-Path $env:ProgramFiles 'Git\usr\bin\openssl.exe')
        ) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
        if ($found -and "$(& $found version)" -match '^OpenSSL [3-9]') { $found }
    }

    function CheckSignature([string]$folder, [string]$openssl) {
        # What the program says by the way of errors is not an end of this script.
        $ErrorActionPreference = 'Continue'
        foreach ($key in $keys -split ' ') {
            $pem = Join-Path $folder 'key.pem'
            Set-Content $pem "-----BEGIN PUBLIC KEY-----`n$key`n-----END PUBLIC KEY-----" -Encoding Ascii
            & $openssl pkeyutl -verify -pubin -inkey $pem -rawin -in (Join-Path $folder 'SHA256SUMS') `
                -sigfile (Join-Path $folder 'SHA256SUMS.sig') 2>&1 | Out-Null
            if ($LASTEXITCODE -eq 0) { return }
        }
        throw (T 'the sums are not signed by who publishes anarchy-bot: nothing was changed' `
                'as somas n&atilde;o s&atilde;o assinadas por quem publica o anarchy-bot: nada foi alterado')
    }

    # Gets `$file` of the release into a new folder, checked, and returns its path.
    function Fetch([string]$file) {
        $folder = Join-Path ([IO.Path]::GetTempPath()) ("$name-" + [guid]::NewGuid())
        $null = New-Item -ItemType Directory $folder
        $openssl = if ($keys) { OpenSsl }
        if ($keys -and -not $openssl) {
            Say (T 'With no OpenSSL here, the sum is checked and the signature is not.' `
                    'Sem OpenSSL aqui, a soma &eacute; conferida e a assinatura n&atilde;o.') Yellow
        }
        $wanted = @($file, 'SHA256SUMS') + @(if ($openssl) { 'SHA256SUMS.sig' })
        if ($options['from']) {
            $file = Split-Path $options['from'] -Leaf
            $beside = Split-Path (Resolve-Path $options['from']) -Parent
            Copy-Item $options['from'], (Join-Path $beside 'SHA256SUMS') $folder
            if ($openssl) { Copy-Item (Join-Path $beside 'SHA256SUMS.sig') $folder }
        } else {
            $url = if ($options['version']) { "$releases/download/v$($options['version'] -replace '^v', '')" }
            else { "$releases/latest/download" }
            foreach ($each in $wanted) {
                try { Invoke-WebRequest -UseBasicParsing -Uri "$url/$each" -OutFile (Join-Path $folder $each) }
                catch { throw (T "could not get $url/$each" "n&atilde;o foi poss&iacute;vel baixar $url/$each") }
            }
        }
        if ($openssl) { CheckSignature $folder $openssl }
        $path = Join-Path $folder $file
        $sum = (Get-FileHash $path -Algorithm SHA256).Hash.ToLowerInvariant()
        $published = Get-Content (Join-Path $folder 'SHA256SUMS') | Where-Object { ($_ -split '\s+\*?')[1] -eq $file }
        if (-not $published -or ($published -split '\s+')[0] -ne $sum) {
            throw (T "the sum of $file is not the one published: nothing was changed" `
                    "a soma de $file n&atilde;o &eacute; a publicada: nada foi alterado")
        }
        Step 'Program checked' 'Programa conferido'
        $path
    }

    # Waits for a program alone, not for what it leaves running, which `-Wait` would.
    function RunToTheEnd([string]$file, [string[]]$arguments) {
        $process = Start-Process $file -ArgumentList $arguments -PassThru -WindowStyle Hidden
        $null = $process.Handle
        $process.WaitForExit()
        $process.ExitCode
    }

    # --- The bots' tools ------------------------------------------------------------------------

    # By the installer each publishes, into the home of the bots, in a PowerShell of its own so that
    # what it does to the folders of a person stays in it. On a server `$shell` is the copy that
    # runs it in the account of the bots: what is downloaded never runs as who installs.
    function PutTools([string]$home_, [string[]]$shell) {
        if ($options['no-tools']) { return }
        Stage 'tools'
        $tools = @(
            @{ file = 'claude'; name = 'Claude Code'; from = 'https://claude.ai/install.ps1' },
            @{ file = 'codex'; name = 'Codex'; from = 'https://chatgpt.com/codex/install.ps1' }
        )
        $bin = Join-Path $home_ '.local\bin'
        foreach ($tool in $tools) {
            if ((Test-Path (Join-Path $bin "$($tool.file).exe")) -or
                ($home_ -eq $env:USERPROFILE -and (Get-Command $tool.file -ErrorAction SilentlyContinue))) {
                continue
            }
            Say (T "$($tool.name), by its official installer..." "$($tool.name), pelo instalador oficial...")
            $local = Join-Path $home_ 'AppData\Local'
            $script = "`$env:USERPROFILE='$home_'; `$env:HOME='$home_'; `$env:LOCALAPPDATA='$local'; " +
                "`$env:CODEX_INSTALL_DIR='$bin'; `$env:CODEX_NON_INTERACTIVE='1'; " +
                "`$null = New-Item -ItemType Directory -Force '$local'; " +
                "[Net.ServicePointManager]::SecurityProtocol='Tls12'; irm $($tool.from) | iex"
            $words = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command', $script)
            if ($shell) {
                InBots { & $shell[0] powershell.exe @words | Out-Host }
            } else {
                & powershell.exe @words | Out-Host
            }
            if (Test-Path (Join-Path $bin "$($tool.file).exe")) {
                Step "$($tool.name) installed" "$($tool.name) instalado"
            } else {
                Say (T "$($tool.name) did not get installed: run anarchy-bot setup again later." `
                        "$($tool.name) n&atilde;o foi instalado: execute anarchy-bot setup novamente mais tarde.") Yellow
            }
        }
    }

    # --- Kept in one place: telling whether it is well, and going back ----------------------------

    function Healthy([string]$folder, [string[]]$more) {
        # While it is not yet well, the program says so by the way of errors.
        $ErrorActionPreference = 'Continue'
        for ($i = 0; $i -lt 180; $i++) {
            & (Join-Path $folder "$name.exe") health @more 2>&1 | Out-Null
            if ($LASTEXITCODE -eq 0) { return $true }
            Start-Sleep -Milliseconds 500
        }
        $false
    }

    function ProgramSays([string]$folder, [string[]]$arguments) {
        $said = & (Join-Path $folder "$name.exe") @arguments
        if ($LASTEXITCODE -ne 0) { throw "$name $($arguments[0]) failed" }
        $said
    }

    # A program that runs, like the one that asked for this, cannot be written over nor removed,
    # but it can be moved away.
    function SetAside([string]$folder) {
        $held = @("$name.exe", "${name}w.exe", 'anarchy-voice.exe' | ForEach-Object { Join-Path $folder $_ })
        # The copies that stand for what the bots use are the program under more names, held as it is.
        $held += @(Get-ChildItem (Join-Path $folder 'agent\*') -Include '*.exe', '*.old' -ErrorAction SilentlyContinue |
                ForEach-Object { $_.FullName })
        foreach ($path in $held) {
            if (Test-Path $path) {
                Move-Item $path (Join-Path ([IO.Path]::GetTempPath()) "$([guid]::NewGuid()).old") -Force
            }
        }
    }

    # `$put`, `$start` and `$stop` are what differs between a computer and a server.
    function Update([string]$folder, [string[]]$kept, [scriptblock]$put, [scriptblock]$start, [scriptblock]$stop) {
        $previous = Join-Path $folder 'previous'
        & $stop
        try {
            ProgramSays $folder (@('backup') + $kept) | Out-Host
        } catch {
            $null = & $start
            throw (T 'the backup failed, so nothing was changed' 'o backup falhou, ent&atilde;o nada foi alterado')
        }
        $backups = if ($kept) { Join-Path $data 'backups' } else { Join-Path $env:LOCALAPPDATA "$name\backups" }
        $backup = Get-ChildItem $backups -Filter 'anarchy-*.db' | Sort-Object LastWriteTime | Select-Object -Last 1
        Say "Backup: $($backup.FullName)"
        $null = New-Item -ItemType Directory -Force $previous
        Copy-Item (Join-Path $folder '*.exe') $previous -Force
        SetAside $folder
        $new = & $put
        if ($new -and (& $start)) {
            Say (T 'Updated.' 'Atualizado.') Green
            return
        }
        # A program that does not even say this is one whose data is put back.
        $after = try { "$(ProgramSays $folder @('schema'))" } catch { '' }
        & $stop
        SetAside $folder
        Copy-Item (Join-Path $previous '*.exe') $folder -Force
        if ($after -ne "$(ProgramSays $folder @('schema'))") {
            ProgramSays $folder (@('restore', $backup.FullName) + $kept) | Out-Host
        }
        if (-not (& $start)) {
            throw (T 'the previous version did not start either: see anarchy-bot logs' `
                    'a vers&atilde;o anterior tamb&eacute;m n&atilde;o ficou de p&eacute;: veja anarchy-bot logs')
        }
        throw (T 'the new version did not start: the previous one was restored' `
                'a nova n&atilde;o ficou de p&eacute;: a anterior voltou')
    }

    # --- A server, as a service of Windows -------------------------------------------------------

    function StopService_ {
        foreach ($each in $name, $hands) {
            if (Get-Service $each -ErrorAction SilentlyContinue) {
                Stop-Service $each -Force
                (Get-Service $each).WaitForStatus('Stopped', '00:00:30')
                # The process lets go of the program a moment after Windows calls it stopped.
                Start-Sleep -Seconds 1
            }
        }
    }

    function StartService_ {
        if (Get-Service $hands -ErrorAction SilentlyContinue) {
            # The copies follow the program that is installed, a newer one or the one of before.
            Links
            if (-not (StartBots)) { return $false }
        }
        try { Start-Service $name } catch { return $false }
        Healthy $programs @('--port', (Setting 'PORT'))
    }

    function Unpack {
        $zip = Fetch "$name-windows-x64.zip"
        $new = Join-Path (Split-Path $zip -Parent) 'new'
        Expand-Archive $zip $new
        $new
    }

    function PutProgram([string]$from) {
        $null = New-Item -ItemType Directory -Force $programs
        Copy-Item (Join-Path $from '*') $programs -Recurse -Force
    }

    # Anyone can make a folder in ProgramData. One made there by another, waiting for what the
    # server will keep, is not used.
    function CheckState {
        if (-not (Test-Path $state)) { return }
        $folder = Get-Item $state -Force
        $owner = (New-Object Security.Principal.NTAccount((Get-Acl $state).Owner)).Translate(
            [Security.Principal.SecurityIdentifier]).Value
        if (($folder.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
            $owner -notin 'S-1-5-18', 'S-1-5-32-544', [Security.Principal.WindowsIdentity]::GetCurrent().User.Value) {
            Stage 'folder'
            throw (T "$state was made by someone else: remove it and run this again" `
                    "$state foi criada por outra pessoa: apague e execute novamente")
        }
    }

    function Quoted([string]$text) { if ($text -match '\s') { "`"$text`"" } else { $text } }

    # --- The account of the bots ---------------------------------------------------------------

    # What Windows only lets be done by its own calls: which account may sign in how, and the
    # filters of the network by account, the loopback included, which the firewall does not see.
    function Native {
        if ('AnarchyBot.Account' -as [type]) { return }
        Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Net;
using System.Runtime.InteropServices;
using System.Security.AccessControl;
using System.Security.Principal;

namespace AnarchyBot {
    public static class Account {
        [StructLayout(LayoutKind.Sequential)]
        struct Text { public ushort Length; public ushort Room; public IntPtr Buffer; }
        [StructLayout(LayoutKind.Sequential)]
        struct Attributes {
            public int Length; public IntPtr Root; public IntPtr Name; public uint Flags;
            public IntPtr Descriptor; public IntPtr Quality;
        }
        [DllImport("advapi32.dll")]
        static extern uint LsaOpenPolicy(IntPtr system, ref Attributes attributes, uint access, out IntPtr policy);
        [DllImport("advapi32.dll")]
        static extern uint LsaAddAccountRights(IntPtr policy, byte[] sid, Text[] rights, int count);
        [DllImport("advapi32.dll")]
        static extern uint LsaRemoveAccountRights(IntPtr policy, byte[] sid, byte all, IntPtr rights, int count);
        [DllImport("advapi32.dll")]
        static extern uint LsaClose(IntPtr policy);
        [DllImport("advapi32.dll")]
        static extern int LsaNtStatusToWinError(uint status);

        static byte[] Bytes(string sid) {
            SecurityIdentifier who = new SecurityIdentifier(sid);
            byte[] bytes = new byte[who.BinaryLength];
            who.GetBinaryForm(bytes, 0);
            return bytes;
        }
        static IntPtr Open() {
            Attributes none = new Attributes();
            IntPtr policy;
            // To look up names and to make the entry of an account.
            Check(LsaOpenPolicy(IntPtr.Zero, ref none, 0x810, out policy));
            return policy;
        }
        static void Check(uint status) {
            if (status != 0) { throw new Win32Exception(LsaNtStatusToWinError(status)); }
        }
        public static void Give(string sid, string[] rights) {
            Text[] texts = new Text[rights.Length];
            for (int at = 0; at < rights.Length; at++) {
                texts[at].Length = (ushort)(rights[at].Length * 2);
                texts[at].Room = (ushort)(rights[at].Length * 2 + 2);
                texts[at].Buffer = Marshal.StringToHGlobalUni(rights[at]);
            }
            IntPtr policy = Open();
            try { Check(LsaAddAccountRights(policy, Bytes(sid), texts, texts.Length)); }
            finally { LsaClose(policy); }
        }
        public static void Forget(string sid) {
            IntPtr policy = Open();
            // One that was given nothing has nothing to forget.
            try { LsaRemoveAccountRights(policy, Bytes(sid), 1, IntPtr.Zero, 0); }
            finally { LsaClose(policy); }
        }
    }

    public static class Wall {
        [StructLayout(LayoutKind.Sequential)]
        struct Display {
            [MarshalAs(UnmanagedType.LPWStr)] public string Name;
            [MarshalAs(UnmanagedType.LPWStr)] public string Description;
        }
        [StructLayout(LayoutKind.Sequential)]
        struct Blob { public uint Size; public IntPtr Data; }
        [StructLayout(LayoutKind.Sequential)]
        struct Value { public uint Type; public IntPtr Data; }
        [StructLayout(LayoutKind.Sequential)]
        struct Provider {
            public Guid Key; public Display Display; public uint Flags; public Blob Data; public IntPtr Service;
        }
        [StructLayout(LayoutKind.Sequential)]
        struct Sublayer {
            public Guid Key; public Display Display; public uint Flags; public IntPtr Provider; public Blob Data;
            public ushort Weight;
        }
        [StructLayout(LayoutKind.Sequential)]
        struct Condition { public Guid Field; public uint Match; public Value Value; }
        [StructLayout(LayoutKind.Sequential)]
        struct Filter {
            public Guid Key; public Display Display; public uint Flags; public IntPtr Provider; public Blob Data;
            public Guid Layer; public Guid Sublayer; public Value Weight; public uint Count; public IntPtr Conditions;
            public uint Action; public Guid ActionType; public ulong Context; public ulong MoreContext;
            public IntPtr Reserved; public ulong Id; public Value Effective;
        }
        [DllImport("fwpuclnt.dll", CharSet = CharSet.Unicode)]
        static extern uint FwpmEngineOpen0(string server, uint authentication, IntPtr identity, IntPtr session, out IntPtr engine);
        [DllImport("fwpuclnt.dll")]
        static extern uint FwpmEngineClose0(IntPtr engine);
        [DllImport("fwpuclnt.dll")]
        static extern uint FwpmProviderAdd0(IntPtr engine, ref Provider provider, IntPtr descriptor);
        [DllImport("fwpuclnt.dll")]
        static extern uint FwpmProviderDeleteByKey0(IntPtr engine, ref Guid key);
        [DllImport("fwpuclnt.dll")]
        static extern uint FwpmSubLayerAdd0(IntPtr engine, ref Sublayer sublayer, IntPtr descriptor);
        [DllImport("fwpuclnt.dll")]
        static extern uint FwpmSubLayerDeleteByKey0(IntPtr engine, ref Guid key);
        [DllImport("fwpuclnt.dll")]
        static extern uint FwpmFilterAdd0(IntPtr engine, ref Filter filter, IntPtr descriptor, out ulong id);
        [DllImport("fwpuclnt.dll")]
        static extern uint FwpmFilterDeleteByKey0(IntPtr engine, ref Guid key);

        // Ours, so that they are found again to be replaced and removed.
        static Guid ProviderKey = new Guid("8c1d7a52-2f0e-4b7a-9d3c-61f0b8a4e201");
        static Guid SublayerKey = new Guid("8c1d7a52-2f0e-4b7a-9d3c-61f0b8a4e202");
        static Guid[] FilterKeys = {
            new Guid("8c1d7a52-2f0e-4b7a-9d3c-61f0b8a4e211"), new Guid("8c1d7a52-2f0e-4b7a-9d3c-61f0b8a4e212"),
            new Guid("8c1d7a52-2f0e-4b7a-9d3c-61f0b8a4e213"), new Guid("8c1d7a52-2f0e-4b7a-9d3c-61f0b8a4e214")
        };
        static Guid ConnectV4 = new Guid("c38d57d1-05a7-4c33-904f-7fbceee60e82");
        static Guid ConnectV6 = new Guid("4a72393b-319f-44bc-84c3-ba54dcb3b6b4");
        static Guid User = new Guid("af043a0a-b34d-4f86-979c-c90371af6e66");
        static Guid Flags = new Guid("632ce23b-5167-435c-86d7-e903684aa80c");
        static Guid RemotePort = new Guid("c35a604d-d22b-4e1a-91b4-68f674ee674b");
        static Guid RemoteAddress = new Guid("b235ae9a-1d64-49b8-a44c-5ff3d9095045");

        const uint Persistent = 1, Block = 0x1001, Equal = 0, Less = 2, AllSet = 6;
        const uint Uint16 = 2, Uint32 = 3, Descriptor = 14, V4Mask = 0x100, V6Mask = 0x101;
        // Already there, and not there.
        const uint Exists = 0x80320009, NoFilter = 0x80320003, NoProvider = 0x80320005, NoSublayer = 0x80320007;

        static void Check(uint status, params uint[] fine) {
            if (status != 0 && Array.IndexOf(fine, status) < 0) { throw new Win32Exception((int)status); }
        }
        static IntPtr Kept(List<IntPtr> kept, int size) {
            IntPtr at = Marshal.AllocHGlobal(size);
            kept.Add(at);
            return at;
        }
        static Condition Of(Guid field, uint match, uint type, IntPtr data) {
            Condition condition = new Condition();
            condition.Field = field;
            condition.Match = match;
            condition.Value.Type = type;
            condition.Value.Data = data;
            return condition;
        }
        // "address/bits", of either family.
        static Condition Network(List<IntPtr> kept, string network) {
            string[] parts = network.Split('/');
            byte[] address = IPAddress.Parse(parts[0]).GetAddressBytes();
            int bits = int.Parse(parts[1]);
            if (address.Length == 4) {
                IntPtr four = Kept(kept, 8);
                Array.Reverse(address);
                Marshal.WriteInt32(four, 0, BitConverter.ToInt32(address, 0));
                Marshal.WriteInt32(four, 4, unchecked((int)(0xffffffffu << (32 - bits))));
                return Of(RemoteAddress, Equal, V4Mask, four);
            }
            IntPtr six = Kept(kept, 17);
            Marshal.Copy(address, 0, six, 16);
            Marshal.WriteByte(six, 16, (byte)bits);
            return Of(RemoteAddress, Equal, V6Mask, six);
        }
        static void Add(IntPtr engine, List<IntPtr> kept, int number, Guid layer, List<Condition> conditions) {
            int size = Marshal.SizeOf(typeof(Condition));
            IntPtr all = Kept(kept, size * conditions.Count);
            for (int at = 0; at < conditions.Count; at++) {
                Marshal.StructureToPtr(conditions[at], IntPtr.Add(all, at * size), false);
            }
            IntPtr provider = Kept(kept, 16);
            Marshal.StructureToPtr(ProviderKey, provider, false);
            Filter filter = new Filter();
            filter.Key = FilterKeys[number];
            filter.Display.Name = "anarchy-bot";
            filter.Display.Description = "What the bots do not reach";
            filter.Flags = Persistent;
            filter.Provider = provider;
            filter.Layer = layer;
            filter.Sublayer = SublayerKey;
            filter.Count = (uint)conditions.Count;
            filter.Conditions = all;
            filter.Action = Block;
            ulong id;
            Check(FwpmFilterAdd0(engine, ref filter, IntPtr.Zero, out id));
        }
        static void Delete(IntPtr engine) {
            for (int at = 0; at < FilterKeys.Length; at++) {
                Check(FwpmFilterDeleteByKey0(engine, ref FilterKeys[at]), NoFilter);
            }
        }
        static IntPtr Open() {
            IntPtr engine;
            Check(FwpmEngineOpen0(null, 10, IntPtr.Zero, IntPtr.Zero, out engine));
            return engine;
        }

        // The account `sid` starts nothing towards the networks given, nor towards any port of this
        // machine below the ones Windows hands out by itself, where what the machine offers listens.
        public static void Raise(string sid, string[] networks) {
            IntPtr engine = Open();
            List<IntPtr> kept = new List<IntPtr>();
            try {
                Provider provider = new Provider();
                provider.Key = ProviderKey;
                provider.Display.Name = "anarchy-bot";
                provider.Flags = Persistent;
                Check(FwpmProviderAdd0(engine, ref provider, IntPtr.Zero), Exists);
                Sublayer sublayer = new Sublayer();
                sublayer.Key = SublayerKey;
                sublayer.Display.Name = "anarchy-bot";
                sublayer.Flags = Persistent;
                sublayer.Weight = 0x8000;
                Check(FwpmSubLayerAdd0(engine, ref sublayer, IntPtr.Zero), Exists);
                Delete(engine);

                RawSecurityDescriptor only = new RawSecurityDescriptor("D:(A;;CC;;;" + sid + ")");
                byte[] bytes = new byte[only.BinaryLength];
                only.GetBinaryForm(bytes, 0);
                Blob blob = new Blob();
                blob.Size = (uint)bytes.Length;
                blob.Data = Kept(kept, bytes.Length);
                Marshal.Copy(bytes, 0, blob.Data, bytes.Length);
                IntPtr account = Kept(kept, Marshal.SizeOf(typeof(Blob)));
                Marshal.StructureToPtr(blob, account, false);
                Condition who = Of(User, Equal, Descriptor, account);

                Guid[] layers = { ConnectV4, ConnectV6 };
                for (int family = 0; family < 2; family++) {
                    List<Condition> here = new List<Condition>();
                    here.Add(who);
                    // The loopback, which takes in every address of this machine.
                    here.Add(Of(Flags, AllSet, Uint32, new IntPtr(1)));
                    here.Add(Of(RemotePort, Less, Uint16, new IntPtr(49152)));
                    Add(engine, kept, family, layers[family], here);

                    List<Condition> near = new List<Condition>();
                    near.Add(who);
                    foreach (string network in networks) {
                        if (network.Contains(":") == (family == 1)) { near.Add(Network(kept, network)); }
                    }
                    Add(engine, kept, 2 + family, layers[family], near);
                }
            } finally {
                foreach (IntPtr at in kept) { Marshal.FreeHGlobal(at); }
                FwpmEngineClose0(engine);
            }
        }
        public static void Lower() {
            IntPtr engine = Open();
            try {
                Delete(engine);
                Check(FwpmSubLayerDeleteByKey0(engine, ref SublayerKey), NoSublayer);
                Check(FwpmProviderDeleteByKey0(engine, ref ProviderKey), NoProvider);
            } finally { FwpmEngineClose0(engine); }
        }
    }
}
'@
    }

    # A script block that starts something in the account of the bots, from a folder it may open.
    function InBots([scriptblock]$do) {
        $ErrorActionPreference = 'Continue'
        Push-Location $bots
        try { & $do } finally { Pop-Location }
    }

    # Copies of the program named after what each stands for, as one file under many names.
    function Links {
        $null = New-Item -ItemType Directory -Force $agent
        Remove-Item (Join-Path $agent '*.old') -Force -ErrorAction SilentlyContinue
        foreach ($each in 'hands', 'claude', 'codex', 'run', 'chromium', 'look', 'shell') {
            $link = Join-Path $agent "$each.exe"
            # One that runs cannot be removed, but it can be renamed.
            if (Test-Path $link) { Rename-Item $link "$([guid]::NewGuid()).old" }
            $null = New-Item -ItemType HardLink -Path $link -Value (Join-Path $programs "$name.exe")
        }
    }

    # Whether the service of the bots answers, and from their account.
    function StartBots {
        try { Start-Service $hands } catch { return $false }
        $said = InBots { "$(& (Join-Path $agent 'run.exe') whoami.exe 2>&1)" }
        $said -match "\\$botsUser$"
    }

    function Random64 {
        $bytes = New-Object byte[] 32
        [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
        ($bytes | ForEach-Object { $_.ToString('x2') }) -join ''
    }

    function SidOf([string]$account) {
        (New-Object Security.Principal.NTAccount($account)).Translate([Security.Principal.SecurityIdentifier]).Value
    }

    # Makes the account, or gives it a new password, which nobody sees: it goes to Windows alone,
    # for the service, and is forgotten here.
    function BotsAccount {
        $about = 'Runs the bots of anarchy-bot'
        $there = Get-LocalUser -Name $botsUser -ErrorAction SilentlyContinue
        if ($there -and $there.Description -ne $about) {
            throw (T "there is already an account called $botsUser on this machine, made by someone else: remove it and run the installation again" `
                    "j&aacute; existe uma conta chamada $botsUser nesta m&aacute;quina, criada por outra pessoa. Remova essa conta e execute a instala&ccedil;&atilde;o novamente")
        }
        # The ending is for the rules of Windows about what a password holds.
        $password = ConvertTo-SecureString "$(Random64)aA1!" -AsPlainText -Force
        if ($there) {
            Set-LocalUser -Name $botsUser -Password $password
        } else {
            $null = New-LocalUser -Name $botsUser -Password $password -Description $about `
                -PasswordNeverExpires -AccountNeverExpires -UserMayNotChangePassword
        }
        $sid = (Get-LocalUser -Name $botsUser).SID.Value
        Native
        [AnarchyBot.Account]::Give($sid, [string[]]('SeServiceLogonRight', 'SeDenyInteractiveLogonRight',
                'SeDenyRemoteInteractiveLogonRight', 'SeDenyNetworkLogonRight', 'SeDenyBatchLogonRight'))
        # Not offered on the screen where people sign in.
        $hidden = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\SpecialAccounts\UserList'
        if (-not (Test-Path $hidden)) { $null = New-Item $hidden -Force }
        $null = New-ItemProperty $hidden -Name $botsUser -Value 0 -PropertyType DWord -Force
        @{ sid = $sid; credential = New-Object Management.Automation.PSCredential(".\$botsUser", $password) }
    }

    # What the bots may open: their home and the projects, and of the data only the files sent to
    # them and the tools, which they read. Nothing is reset by following what they may have left:
    # `/L` takes a link for itself, and their own folders are not walked.
    function Folders([string]$sid) {
        $files = Join-Path $data 'files'
        $projects = Join-Path $state 'projects'
        foreach ($folder in $state, $data, $files, (Join-Path $data 'tools'), (Join-Path $data 'home'),
            (Join-Path $data 'tmp'), $projects, (Join-Path $projects 'assistant'), $bots) {
            $null = New-Item -ItemType Directory -Force $folder
        }
        # Only the system, who takes care of the machine and the service: nothing is inherited,
        # and nothing that was there before stays.
        icacls.exe $state /setowner '*S-1-5-32-544' /Q | Out-Null
        icacls.exe $state /reset /Q | Out-Null
        icacls.exe $state /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' "NT SERVICE\$($name):(OI)(CI)M" "*$($sid):(RX)" /Q |
            Out-Null
        if ($LASTEXITCODE -ne 0) { throw "icacls $state" }
        icacls.exe $data /reset /T /L /C /Q | Out-Null
        foreach ($folder in $projects, $bots) {
            icacls.exe $folder /reset /Q | Out-Null
            icacls.exe $folder /grant "*$($sid):(OI)(CI)M" /Q | Out-Null
            if ($LASTEXITCODE -ne 0) { throw "icacls $folder" }
        }
        # Passed through, not listed.
        $through = "*$($sid):(X,RA,REA,RC,S)"
        icacls.exe $data /grant $through /Q | Out-Null
        icacls.exe $files /grant $through "*$($sid):(OI)(CI)(IO)(RX)" /Q | Out-Null
        icacls.exe (Join-Path $data 'tools') /grant "*$($sid):(OI)(CI)(RX)" /Q | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "icacls $data" }
    }

    # The service of the bots, which has none of the powers of a service, and its settings, which
    # only the two accounts and who takes care of the machine read.
    function Hands($account) {
        StopService_
        Links
        $settings = Join-Path $agent 'hands.env'
        if (-not (Test-Path $settings)) {
            # Below the ports the bots reach on this machine.
            for ($port = 14317; Holder $port; $port++) { }
            [IO.File]::WriteAllLines($settings, [string[]]("PORT=$port", "KEY=$(Random64)", "HOME=$bots"))
        }
        icacls.exe $settings /inheritance:r /grant:r '*S-1-5-18:F' '*S-1-5-32-544:F' "*$(SidOf "NT SERVICE\$name"):R" "*$($account.sid):R" /Q |
            Out-Null
        if ($LASTEXITCODE -ne 0) { throw "icacls $settings" }

        $line = "`"$(Join-Path $agent 'hands.exe')`""
        $service = "HKLM:\SYSTEM\CurrentControlSet\Services\$hands"
        if (Get-Service $hands -ErrorAction SilentlyContinue) {
            Set-ItemProperty $service ImagePath $line
            # Not by a command, whose line other programs can read.
            $changed = Get-CimInstance Win32_Service -Filter "Name='$hands'" | Invoke-CimMethod -MethodName Change `
                -Arguments @{ StartName = ".\$botsUser"; StartPassword = $account.credential.GetNetworkCredential().Password }
            if ($changed.ReturnValue -ne 0) { throw "$hands could not be changed: $($changed.ReturnValue)" }
        } else {
            $null = New-Service $hands -BinaryPathName $line -DisplayName $hands -StartupType Automatic `
                -Credential $account.credential
        }
        sc.exe privs $hands SeChangeNotifyPrivilege | Out-Null
        sc.exe failure $hands reset= 60 actions= restart/2000/restart/5000/restart/10000 | Out-Null
        sc.exe failureflag $hands 1 | Out-Null
        $local = Join-Path $bots 'AppData\Local'
        $null = New-Item -ItemType Directory -Force (Join-Path $local 'Temp')
        Set-ItemProperty $service Environment -Type MultiString -Value ([string[]](
                "USERPROFILE=$bots", "HOME=$bots", "APPDATA=$bots\AppData\Roaming", "LOCALAPPDATA=$local",
                "TEMP=$local\Temp", "TMP=$local\Temp",
                "Path=$bots\.local\bin;$([Environment]::GetEnvironmentVariable('Path', 'Machine'))"
            ))
        if (-not (StartBots)) {
            throw (T 'the account of the bots did not start: run the installation again' `
                    'N&atilde;o foi poss&iacute;vel iniciar a conta dos bots. Execute a instala&ccedil;&atilde;o novamente')
        }
    }

    # What the bots do not reach: the machine itself and the networks it is in, the address where
    # hosting companies answer about it among them.
    function Wall([string]$sid) {
        Native
        [AnarchyBot.Wall]::Raise($sid, [string[]](
                '0.0.0.0/8', '10.0.0.0/8', '100.64.0.0/10', '169.254.0.0/16', '172.16.0.0/12',
                '192.168.0.0/16', '198.18.0.0/15', '224.0.0.0/3', '::/128', 'fc00::/7', 'fe80::/10', 'ff00::/8'))
    }

    # Puts the bots in their account, on a new server and on one of before, and points the server
    # at it. The server changes last: anything that fails before leaves it as it was.
    function Apart([switch]$tools) {
        $account = BotsAccount
        Folders $account.sid
        Wall $account.sid
        Hands $account
        if ($tools) { PutTools $bots @(Join-Path $agent 'run.exe') }
        # Projects made by the server, and by the service of before, are of another account.
        InBots { & (Join-Path $agent 'run.exe') git.exe config --global --replace-all safe.directory '*' 2>&1 | Out-Null }

        # The sign-in of Codex, which the service of before kept with the data. It stays there too,
        # for who goes back.
        $from = Join-Path $data 'codex'
        $to = Join-Path $bots '.codex'
        if ((Test-Path $from) -and -not (Test-Path (Join-Path $to 'auth.json'))) {
            $null = New-Item -ItemType Directory -Force $to
            # Not written through a link someone left there.
            if (-not ((Get-Item $to -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                Get-ChildItem $from -Force | Where-Object { -not (Test-Path (Join-Path $to $_.Name)) } |
                    ForEach-Object { Copy-Item $_.FullName $to -Recurse }
            }
        }

        $service = "HKLM:\SYSTEM\CurrentControlSet\Services\$name"
        $line = (Get-ItemProperty $service).ImagePath -replace ' --(claude|codex|run-tools-with|shell|find|browser) ("[^"]*"|\S+)'
        $words = @()
        foreach ($pair in @('claude', 'claude'), @('codex', 'codex'), @('run-tools-with', 'run'), @('shell', 'shell'), @('find', 'look')) {
            $words += "--$($pair[0])", (Join-Path $agent "$($pair[1]).exe")
        }
        # Where the machine has a browser, the bots use it from their account.
        $browsers = foreach ($root in $env:ProgramFiles, ${env:ProgramFiles(x86)}) {
            "$root\Google\Chrome\Application\chrome.exe", "$root\Microsoft\Edge\Application\msedge.exe"
        }
        if ($browsers | Where-Object { Test-Path $_ }) { $words += '--browser', (Join-Path $agent 'chromium.exe') }
        Set-ItemProperty $service ImagePath "$line $(($words | ForEach-Object { Quoted $_ }) -join ' ')"

        # The server looks for nothing where the bots write: not programs, not modules of
        # PowerShell, not temporary files.
        $home_ = Join-Path $data 'home'
        $environment = @(
            "USERPROFILE=$home_", "HOME=$home_", "APPDATA=$home_\AppData\Roaming", "LOCALAPPDATA=$home_\AppData\Local",
            "TEMP=$data\tmp", "TMP=$data\tmp", "Path=$([Environment]::GetEnvironmentVariable('Path', 'Machine'))"
        )
        # What was asked to stay off, now or a time before.
        $kept = (Get-ItemProperty $service).PSObject.Properties['Environment']
        $before = if ($kept) { @($kept.Value) } else { @() }
        foreach ($off in 'ANARCHY_NO_MAP', 'ANARCHY_NO_ACCOUNTS', 'ANARCHY_NO_REPORTS') {
            $value = [Environment]::GetEnvironmentVariable($off)
            if (-not $value) { $value = @($before -like "$off=*") -replace '^[^=]*=' | Select-Object -First 1 }
            if ($value) {
                $environment += "$off=$value"
                # The commands run here ask the server, which has to be told the same.
                Set-Item "env:$off" $value
            }
        }
        Set-ItemProperty $service Environment ([string[]]$environment) -Type MultiString
    }

    function RemoveBots {
        Native
        [AnarchyBot.Wall]::Lower()
        if (Get-Service $hands -ErrorAction SilentlyContinue) { sc.exe delete $hands | Out-Null }
        $there = Get-LocalUser -Name $botsUser -ErrorAction SilentlyContinue
        if (-not $there) { return }
        [AnarchyBot.Account]::Forget($there.SID.Value)
        # The folder Windows made for it the first time it ran.
        Get-CimInstance Win32_UserProfile -Filter "SID='$($there.SID.Value)'" | Remove-CimInstance -ErrorAction SilentlyContinue
        Remove-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\SpecialAccounts\UserList' `
            -Name $botsUser -ErrorAction SilentlyContinue
        Remove-LocalUser -Name $botsUser
    }

    function InstallServer {
        Stage 'internet'
        $had = Setting 'ADDRESS'
        $address = if ($options['domain']) { $options['domain'] } elseif ($had) { $had } else { PublicAddress }
        $address = $address.ToLowerInvariant()
        if (-not (Get-Service $name -ErrorAction SilentlyContinue) -and (Holder 443)) {
            Stage 'port'
            throw (T "port 443, where HTTPS answers, is taken by $(Holder 443). Stop it and run this again" `
                    "a porta 443, onde o HTTPS responde, est&aacute; com $(Holder 443). Pare esse programa e execute novamente")
        }
        CheckState
        CheckRoom 1500 $state
        $port = Setting 'PORT'
        if (-not $port) {
            for ($port = 4317; Holder $port; $port += 2) { }
        }
        CheckInternet
        if (-not (Test-Path (Join-Path $programs "$name.exe"))) {
            Stage 'program'
            PutProgram $(if ($options['unpacked']) { $options['unpacked'] } else { Unpack })
        }
        Stage 'service'
        StopService_

        $files = Join-Path $data 'files'
        $projects = Join-Path $state 'projects'
        $notes = @(
            'KIND=server', "DATA=$data", "FILES=$files", "PORT=$port", "ADDRESS=$address",
            "INSTALLER=$(Join-Path $programs 'install.ps1')", "TOOLS=$bots"
        )
        [IO.File]::WriteAllLines((Join-Path $programs 'install.env'), [string[]]$notes)

        $words = @(
            'service', '--data', $data, '--files', $files, '--port', "$port", '--domain', $address,
            '--project', $projects, '--assistant', (Join-Path $projects 'assistant'),
            '--accounts', (Join-Path $bots '.anarchy-accounts'), '--browser-data', (Join-Path $bots 'browser'),
            '--tools', (Join-Path $data 'tools'), '--managed'
        )
        foreach ($own in 'certificate', 'certificate-key') {
            if ($options[$own]) { $words += "--$own", "$((Resolve-Path $options[$own]).Path)" }
        }
        $line = (@("`"$(Join-Path $programs "$name.exe")`"") + ($words | ForEach-Object { Quoted $_ })) -join ' '
        if (Get-Service $name -ErrorAction SilentlyContinue) {
            Set-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Services\$name" ImagePath $line
        } else {
            $null = New-Service $name -BinaryPathName $line -DisplayName $name -StartupType Automatic
        }
        # An account of its own that exists for this service alone, with no password, and none of
        # the powers a service usually has.
        sc.exe config $name obj= "NT SERVICE\$name" | Out-Null
        sc.exe privs $name SeChangeNotifyPrivilege | Out-Null
        sc.exe failure $name reset= 60 actions= restart/2000/restart/5000/restart/10000 | Out-Null
        sc.exe failureflag $name 1 | Out-Null

        Apart -tools
        $path = [Environment]::GetEnvironmentVariable('Path', 'Machine')
        Updater
        if (($path -split ';') -notcontains $programs) {
            [Environment]::SetEnvironmentVariable('Path', "$path;$programs", 'Machine')
        }
        if (-not (Get-NetFirewallRule -DisplayName $name -ErrorAction SilentlyContinue)) {
            $null = New-NetFirewallRule -DisplayName $name -Direction Inbound -Protocol TCP -LocalPort 80, 443 `
                -Action Allow -Program (Join-Path $programs "$name.exe")
        }
        $fresh = -not (Test-Path (Join-Path $data 'anarchy.db'))
        Stage 'start'
        if (-not (StartService_)) {
            throw (T 'the server did not start correctly: see anarchy-bot logs' `
                    'o servidor n&atilde;o ficou de p&eacute;: veja anarchy-bot logs')
        }
        Step 'HTTPS on' 'HTTPS ligado'
        Step 'It comes back by itself after a restart' 'Volta sozinho se reiniciar'
        Stage 'entry'
        if ($options['window']) { HandEntry } else { & (Join-Path $programs "$name.exe") welcome | Out-Host }
        # What this server says by itself, and how to stop it, told once.
        if ($fresh) { & (Join-Path $programs "$name.exe") map --data $data | Out-Host }
    }

    # --- Asked by the button of a server ------------------------------------------------------

    # The server may not write its program: it leaves an empty file in its folder and runs a task,
    # which the system runs, and which is all the account of the service may do about it. Nothing
    # the file or the folder says is read. The task runs a script of its own, since the one beside
    # the program is changed with it.
    function Updater {
        $null = New-Item -ItemType Directory -Force (Join-Path $programs 'updates')
        $script = Join-Path $programs 'update.ps1'
        Copy-Item (Join-Path $programs 'install.ps1') "$script.new" -Force
        Move-Item "$script.new" $script -Force

        $service = "HKLM:\SYSTEM\CurrentControlSet\Services\$name"
        $line = (Get-ItemProperty $service).ImagePath
        if ($line -notmatch ' --updater ') {
            Set-ItemProperty $service ImagePath "$line --updater $(Quoted (Join-Path $programs 'updates'))"
        }

        $task = "$name-update"
        # Not registered again while it may be the one running this.
        if ($options.command -eq 'apply' -and (Get-ScheduledTask $task -ErrorAction SilentlyContinue)) { return }
        $action = New-ScheduledTaskAction -Execute 'powershell.exe' `
            -Argument "-NoProfile -ExecutionPolicy Bypass -File `"$script`" auto"
        $system = New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount -RunLevel Highest
        $settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
            -ExecutionTimeLimit ([TimeSpan]::Zero)
        # At startup too, to put right a change that was cut in the middle.
        $null = Register-ScheduledTask $task -Action $action -Principal $system -Settings $settings `
            -Trigger (New-ScheduledTaskTrigger -AtStartup) -Force
        $who = (New-Object Security.Principal.NTAccount("NT SERVICE\$name")).Translate(
            [Security.Principal.SecurityIdentifier]).Value
        $tasks = New-Object -ComObject Schedule.Service
        $tasks.Connect()
        $tasks.GetFolder('\').GetTask($task).SetSecurityDescriptor(
            "D:(A;;FA;;;SY)(A;;FA;;;BA)(A;;GRGX;;;$who)", 0)
    }

    # Written whole: the server reads it while it is written.
    function Answer([string]$line) {
        $file = Join-Path $programs 'updates\result'
        [IO.File]::WriteAllText("$file.new", $line)
        Move-Item "$file.new" $file -Force
    }

    # Whether the server left `$file` after what was last answered. It is in a folder the bots
    # write too, so it is looked at and never opened nor removed.
    function Asked([string]$file) {
        $path = Join-Path $data "update\$file"
        $answer = Join-Path $programs 'updates\result'
        (Test-Path -LiteralPath $path) -and (-not (Test-Path $answer) -or
            (Get-Item -LiteralPath $path -Force).LastWriteTimeUtc -ge (Get-Item $answer).LastWriteTimeUtc)
    }

    # The one of before, whose server puts the data back itself when it cannot read it.
    function PutBack {
        StopService_
        SetAside $programs
        Copy-Item (Join-Path $programs 'previous\*.exe'), (Join-Path $programs 'previous\install.ps1') $programs -Force
        # How the server was started, which the version that did not get well may have changed.
        $kept = Join-Path $programs 'previous\service.json'
        if (Test-Path $kept) {
            $was = Get-Content $kept -Raw | ConvertFrom-Json
            $service = "HKLM:\SYSTEM\CurrentControlSet\Services\$name"
            Set-ItemProperty $service ImagePath $was.line
            Set-ItemProperty $service Environment ([string[]]$was.environment) -Type MultiString
        }
        Answer 'back'
        Remove-Item (Join-Path $programs 'updates\unproven') -Force
        $null = StartService_
    }

    # The program that is installed looks for a newer one by the keys it carries, never a lower
    # one, and leaves it where only the system writes. It is put in its place once the server
    # says no bot is at work and the data is copied. Cut in the middle, it is run again and puts
    # right what was left.
    function AutoUpdate {
        # Asked by who removed the server on the screen, which erased what it kept before asking.
        # With a database still there it is a request left over, and nothing is removed.
        if ((Asked 'remove') -and -not (Test-Path (Join-Path $data 'anarchy.db'))) {
            $options['delete-data'] = $true
            RemoveServer
            return
        }
        $answers = Join-Path $programs 'updates'
        $unproven = Join-Path $answers 'unproven'
        if (Test-Path $unproven) {
            if (StartService_) { Remove-Item $unproven -Force } else { PutBack }
            return
        }
        $test = Asked 'wanted-test'
        if (-not $test -and -not (Asked 'wanted')) { return }
        Answer 'working'
        $fetched = Join-Path $answers 'fetched'
        if (Test-Path $fetched) { Remove-Item $fetched -Recurse -Force }
        $words = @('fetch-update') + @(if ($test) { '--test' }) + @('--into', $fetched)
        # What the program says by the way of errors is not an end of this script.
        $said = & { $ErrorActionPreference = 'Continue'; & (Join-Path $programs "$name.exe") @words } |
            Select-Object -Last 1
        if ("$said" -notmatch '^newer ') {
            Answer $(if ($said) { "$said" } else { 'failed unreachable' })
            return
        }
        $new = Join-Path $fetched 'new'
        try {
            Move-Item (Join-Path $fetched 'package') (Join-Path $fetched 'package.zip')
            Expand-Archive (Join-Path $fetched 'package.zip') $new
        } catch {
            Answer 'failed write'
            return
        }
        Answer 'ready'
        # A server that ended meanwhile waits for nothing.
        while (-not (Asked 'go')) {
            if ((Get-Service $name).Status -ne 'Running') {
                Answer 'failed write'
                return
            }
            # Asked again, as by a server started meanwhile: answered again, or it waits for nothing.
            if ((Asked 'wanted') -or (Asked 'wanted-test')) { Answer 'ready' }
            Start-Sleep -Seconds 1
        }
        $previous = Join-Path $programs 'previous'
        $null = New-Item -ItemType Directory -Force $previous
        Copy-Item (Join-Path $programs '*.exe'), (Join-Path $programs 'install.ps1') $previous -Force
        $service = Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Services\$name"
        @{ line = $service.ImagePath; environment = @($service.Environment) } | ConvertTo-Json |
            Set-Content (Join-Path $previous 'service.json') -Encoding UTF8
        Set-Content $unproven 'changing' -Encoding Ascii
        try {
            StopService_
            SetAside $programs
            PutProgram $new
            & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $programs 'install.ps1') apply
            $well = $LASTEXITCODE -eq 0 -and (StartService_)
        } catch {
            $well = $false
        }
        if ($well) {
            Remove-Item $unproven -Force
            Answer 'done'
        } else {
            PutBack
        }
    }

    function UpdateServer {
        $unpacked = Unpack
        $installed = (Get-FileHash (Join-Path $programs "$name.exe")).Hash
        if ((Get-FileHash (Join-Path $unpacked "$name.exe")).Hash -eq $installed) {
            Say (T 'Already up to date.' 'J&aacute; est&aacute; atualizado.')
            return
        }
        Update $programs @('--data', $data, '--files', (Join-Path $data 'files')) `
            { PutProgram $unpacked; $true } { StartService_ } { StopService_ }
        # The installer of the version just put says what else it needs.
        & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $programs 'install.ps1') apply
        if ($LASTEXITCODE -ne 0) { throw "install.ps1 apply" }
        StopService_
        $null = StartService_
    }

    function RemoveServer {
        StopService_
        if (Get-Service $name -ErrorAction SilentlyContinue) { sc.exe delete $name | Out-Null }
        RemoveBots
        Get-NetFirewallRule -DisplayName $name -ErrorAction SilentlyContinue | Remove-NetFirewallRule
        $path = [Environment]::GetEnvironmentVariable('Path', 'Machine') -split ';' | Where-Object { $_ -ne $programs }
        [Environment]::SetEnvironmentVariable('Path', $path -join ';', 'Machine')
        SetAside $programs
        Remove-Item $programs -Recurse -Force
        if ($options['delete-data']) { Remove-Item $state -Recurse -Force }
        # Last: it may be the one running this.
        Unregister-ScheduledTask "$name-update" -Confirm:$false -ErrorAction SilentlyContinue
    }

    # --- For the person at this computer -----------------------------------------------------------

    function RunSetup([string]$setup) {
        $code = RunToTheEnd $setup @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/TASKS=autostart')
        $code -eq 0
    }

    function InstallComputer {
        if (-not (Test-Path (Join-Path $mine "$name.exe"))) {
            CheckRoom 500 $mine
            CheckInternet
            if (-not (RunSetup (Fetch "$name-setup-x64.exe"))) {
                throw (T 'the setup did not finish' 'o instalador n&atilde;o terminou')
            }
        }
        $path = [Environment]::GetEnvironmentVariable('Path', 'User')
        if (($path -split ';') -notcontains $mine) {
            [Environment]::SetEnvironmentVariable('Path', "$path;$mine", 'User')
        }
        PutTools $env:USERPROFILE
        Step 'Icon in the Start menu' '&Iacute;cone no menu Iniciar'
        $screen = [Environment]::UserInteractive -and -not $options['yes']
        if ($screen) {
            Start-Process (Join-Path $mine "${name}w.exe") -ArgumentList 'open'
            Step 'Open' 'Aberto'
        } else {
            $null = RunToTheEnd (Join-Path $mine "${name}w.exe") @('start')
        }
        # `setup` ends saying where to sign in, with a screen too.
        if ($options.command -eq 'setup') { & (Join-Path $mine "$name.exe") welcome | Out-Host }
    }

    function UpdateComputer {
        $setup = Fetch "$name-setup-x64.exe"
        $program = Join-Path $mine "$name.exe"
        Update $mine @() `
            { RunSetup $setup } `
            { $null = RunToTheEnd (Join-Path $mine "${name}w.exe") @('start'); Healthy $mine @() } `
            { $null = RunToTheEnd $program @('stop') }
    }

    function RemoveComputer {
        $null = RunToTheEnd (Join-Path $mine "$name.exe") @('stop')
        SetAside $mine
        # The remover goes on in a copy of itself, which only `-Wait` waits for.
        $removed = Start-Process (Join-Path $mine 'unins000.exe') -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES' -PassThru -Wait
        if ($removed.ExitCode -ne 0) { throw (T 'it was not removed' 'n&atilde;o foi removido') }
        $path = [Environment]::GetEnvironmentVariable('Path', 'User') -split ';' | Where-Object { $_ -ne $mine }
        [Environment]::SetEnvironmentVariable('Path', $path -join ';', 'User')
        if ($options['delete-data']) { Remove-Item (Join-Path $env:LOCALAPPDATA $name) -Recurse -Force }
    }

    # --- What was asked ------------------------------------------------------------------------------

    function Explain([string]$kind) {
        if ($kind -eq 'computer') {
            Say (T 'I will install it for you, with an icon in the Start menu.' `
                    'Vou instalar s&oacute; para voc&ecirc;, com &iacute;cone no menu Iniciar.')
        } else {
            Say (T 'This machine is a server. It will stay on, with HTTPS.' `
                    'Aqui &eacute; um servidor. Vou deixar sempre ligado e com HTTPS.')
        }
        Say (T 'This will:' 'Isto vai:')
        if ($kind -eq 'computer') {
            Item (T "install anarchy-bot for you only, with an icon in the Start menu, starting with Windows" `
                    "instalar o anarchy-bot s&oacute; para voc&ecirc;, com &iacute;cone no menu Iniciar, iniciando com o Windows")
        } else {
            Item (T "install anarchy-bot in $programs as a service of Windows, with an account of its own" `
                    "instalar o anarchy-bot em $programs como servi&ccedil;o do Windows, com uma conta s&oacute; dele")
            Item (T 'open ports 80 and 443 in the firewall and answer by HTTPS, with a certificate from Let''s Encrypt, whose terms you accept with this' `
                    'abrir as portas 80 e 443 no firewall e responder por HTTPS, com um certificado do Let''s Encrypt, cujos termos voc&ecirc; aceita com isto')
            Item (T 'run the bots in a separate account, which cannot sign in to this machine nor read the database of the server or the key of the saved passwords' `
                    'executar os bots em uma conta separada, sem acesso &agrave; m&aacute;quina, ao banco de dados do servidor nem &agrave; chave das senhas salvas')
        }
        if (-not $options['no-tools']) {
            Item (T 'put Claude Code and Codex, by their official installers' `
                    'colocar o Claude Code e o Codex, pelos instaladores oficiais')
        }
    }

    $there = Existing
    $asked = if ($options['server']) { 'server' } elseif ($options['computer']) { 'computer' }
    if ($there -and $asked -and $asked -ne $there) {
        Stage 'here'
        throw (T "it is already installed here ($there): uninstall it first, which keeps the data" `
                "j&aacute; est&aacute; instalado aqui ($there): desinstale antes, o que guarda os dados")
    }
    if ($options.command -in 'install', 'setup') {
        if ($there) {
            $kind = $there
            Say (T 'anarchy-bot is already here: this puts right what is not.' `
                    'O anarchy-bot j&aacute; est&aacute; aqui: isto conserta o que n&atilde;o estiver certo.')
        } else {
            $onServer = (Get-CimInstance Win32_OperatingSystem).ProductType -ne 1
            $kind = if ($asked) { $asked } elseif ($onServer) { 'server' } else { 'computer' }
            while ($true) {
                Explain $kind
                $question = T 'Enter installs as recommended. M changes something, n stops' `
                    'Enter instala do jeito recomendado. M muda algo, n para'
                if ((Confirm $question) -eq 'yes') { break }
                $kind = if ($kind -eq 'server') { 'computer' } else { 'server' }
            }
        }
    } else {
        if (-not $there) { throw (T 'it is not installed' 'n&atilde;o est&aacute; instalado') }
        $kind = $there
    }
    if ($kind -eq 'server' -and $options.command -ne 'status' -and -not (IsAdministrator)) {
        throw (T 'a server needs a PowerShell opened as administrator: open one and run this again' `
                'um servidor precisa de um PowerShell aberto como administrador: abra um e execute novamente')
    }

    switch ($options.command) {
        { $_ -in 'install', 'setup' } { if ($kind -eq 'server') { InstallServer } else { InstallComputer } }
        'update' { if ($kind -eq 'server') { UpdateServer } else { UpdateComputer } }
        'apply' { if ($kind -eq 'server') { Apart; Updater } }
        'auto' { if ($kind -eq 'server') { AutoUpdate } }
        'status' { & (Join-Path $(if ($kind -eq 'server') { $programs } else { $mine }) "$name.exe") status }
        'uninstall' {
            Say $(if ($options['delete-data']) {
                    T 'This removes anarchy-bot and EVERYTHING it kept: conversations, files and backups.' `
                        'Isto remove o anarchy-bot e TUDO que ele guardou: conversas, arquivos e backups.'
                } else {
                    T 'This removes anarchy-bot and keeps its data for a new installation.' `
                        'Isto remove o anarchy-bot e guarda os dados para uma nova instala&ccedil;&atilde;o.'
                })
            if ((Confirm (T 'Enter goes on, n stops' 'Enter continua, n para')) -ne 'yes') { return }
            if ($kind -eq 'server') { RemoveServer } else { RemoveComputer }
            Say (T 'Removed.' 'Removido.') Green
        }
    }
}

try {
    Invoke-AnarchyInstall $args
} catch {
    Write-Host "anarchy-bot: $($_.Exception.Message)" -ForegroundColor Red
    # By `iex`, ending would close the window of the person.
    if ($PSCommandPath) { exit 1 }
}
