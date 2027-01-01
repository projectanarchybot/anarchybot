# Puts anarchy-bot on this Windows: for the person at this computer, or as a service of a server,
# which runs with nobody signed in and is reached through HTTPS. It says what it will do and waits
# for Enter; running it again fixes what is not right and goes on where it stopped.
#
#   irm https://github.com/projectanarchybot/anarchybot/releases/latest/download/install.ps1 | iex
#
#   powershell -File install.ps1 [install] [--computer|--server] [--domain team.example.com] [--yes]
#   powershell -File install.ps1 update | status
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
            { $_ -in 'install', 'setup', 'update', 'status', 'uninstall' } { $options.command = $_ }
            { $_ -in 'yes', 'computer', 'server', 'delete-data', 'no-tools' } { $options[$_] = $true }
            { $_ -in 'domain', 'from', 'version', 'certificate', 'certificate-key', 'unpacked', 'window' } {
                if ($at + 1 -ge $Words.Count) { throw (T "$word needs a value" "$word precisa de um valor") }
                $options[$word] = $Words[++$at]
            }
            default { throw (T "it does not know $word" "n&atilde;o conhe&ccedil;o $word") }
        }
    }

    if ($options['window']) { $null = Start-Transcript -Path (Join-Path $options['window'] 'log') }

    # How far this is, which is also what a failure stopped at.
    function Stage([string]$is) {
        if (-not $options['window']) { return }
        # Read at the same time: one word missed is not a reason to stop.
        try { [IO.File]::WriteAllText((Join-Path $options['window'] 'stage'), $is) } catch { }
    }

    # Where the person signs in, and the code that page shows, for the setup to open. Handed over and
    # never said: whoever opens it has the server.
    function HandEntry {
        $said = "$(& (Join-Path $programs "$name.exe") welcome)"
        $page = [regex]::Match($said, 'https?://\S+').Value
        if (-not $page) { throw (T 'there is no page to get in by' 'n&atilde;o h&aacute; p&aacute;gina de entrada') }
        $code = [regex]::Match($said, '(?<= )[2-9A-HJKMNP-Z]{6}(?=\.)').Value
        [IO.File]::WriteAllLines((Join-Path $options['window'] 'entry'), [string[]]@($page, $code))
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
                    'n&atilde;o deu para chegar ao github.com. Confira a internet desta m&aacute;quina e rode de novo')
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
                    "o disco est&aacute; cheio: $($drive.Name) tem $free MB livres e isto precisa de $megabytes MB. Libere espa&ccedil;o e rode de novo")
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
                'n&atilde;o deu para saber o endere&ccedil;o deste servidor: d&ecirc; --domain')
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
                catch { throw (T "could not get $url/$each" "n&atilde;o deu para baixar $url/$each") }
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
    # what it does to the folders of a person stays in it.
    function PutTools([string]$home_) {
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
            $null = New-Item -ItemType Directory -Force $local
            $script = "`$env:USERPROFILE='$home_'; `$env:HOME='$home_'; `$env:LOCALAPPDATA='$local'; " +
                "`$env:CODEX_INSTALL_DIR='$bin'; `$env:CODEX_NON_INTERACTIVE='1'; " +
                "[Net.ServicePointManager]::SecurityProtocol='Tls12'; irm $($tool.from) | iex"
            & powershell.exe -NoProfile -ExecutionPolicy Bypass -Command $script | Out-Host
            if (Test-Path (Join-Path $bin "$($tool.file).exe")) {
                Step "$($tool.name) installed" "$($tool.name) instalado"
            } else {
                Say (T "$($tool.name) did not get installed: run anarchy-bot setup again later." `
                        "$($tool.name) n&atilde;o foi instalado: rode anarchy-bot setup de novo mais tarde.") Yellow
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
        foreach ($each in "$name.exe", "${name}w.exe", 'anarchy-voice.exe') {
            $path = Join-Path $folder $each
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
            throw (T 'the one before did not get well either: see anarchy-bot logs' `
                    'a vers&atilde;o anterior tamb&eacute;m n&atilde;o ficou de p&eacute;: veja anarchy-bot logs')
        }
        throw (T 'the new one did not get well: the one before is back' `
                'a nova n&atilde;o ficou de p&eacute;: a anterior voltou')
    }

    # --- A server, as a service of Windows -------------------------------------------------------

    function StopService_ {
        if (Get-Service $name -ErrorAction SilentlyContinue) {
            Stop-Service $name -Force
            (Get-Service $name).WaitForStatus('Stopped', '00:00:30')
            # The process lets go of the program a moment after Windows calls it stopped.
            Start-Sleep -Seconds 1
        }
    }

    function StartService_ {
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
                    "$state foi criada por outra pessoa: apague e rode de novo")
        }
    }

    function Quoted([string]$text) { if ($text -match '\s') { "`"$text`"" } else { $text } }

    function InstallServer {
        Stage 'internet'
        $had = Setting 'ADDRESS'
        $address = if ($options['domain']) { $options['domain'] } elseif ($had) { $had } else { PublicAddress }
        $address = $address.ToLowerInvariant()
        if (-not (Get-Service $name -ErrorAction SilentlyContinue) -and (Holder 443)) {
            Stage 'port'
            throw (T "port 443, where HTTPS answers, is taken by $(Holder 443). Stop it and run this again" `
                    "a porta 443, onde o HTTPS responde, est&aacute; com $(Holder 443). Pare esse programa e rode de novo")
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

        foreach ($folder in $state, $data, $files, $projects, (Join-Path $projects 'assistant'), $bots) {
            $null = New-Item -ItemType Directory -Force $folder
        }
        # Only the system, who takes care of the machine and the service: nothing is inherited,
        # and nothing that was there before stays.
        icacls.exe $state /setowner '*S-1-5-32-544' /Q | Out-Null
        icacls.exe $state /reset /Q | Out-Null
        icacls.exe $state /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' "NT SERVICE\$($name):(OI)(CI)M" /Q |
            Out-Null
        if ($LASTEXITCODE -ne 0) { throw "icacls $state" }
        icacls.exe "$state\*" /reset /T /C /Q | Out-Null

        PutTools $bots

        $path = [Environment]::GetEnvironmentVariable('Path', 'Machine')
        $environment = @(
            "USERPROFILE=$bots", "HOME=$bots", "APPDATA=$bots\AppData\Roaming",
            "LOCALAPPDATA=$bots\AppData\Local", "Path=$bots\.local\bin;$path"
        )
        # What was asked to stay off, now or a time before.
        $service = "HKLM:\SYSTEM\CurrentControlSet\Services\$name"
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
            throw (T 'the server did not get well: see anarchy-bot logs' `
                    'o servidor n&atilde;o ficou de p&eacute;: veja anarchy-bot logs')
        }
        Step 'HTTPS on' 'HTTPS ligado'
        Step 'It comes back by itself after a restart' 'Volta sozinho se reiniciar'
        Stage 'entry'
        if ($options['window']) { HandEntry } else { & (Join-Path $programs "$name.exe") welcome | Out-Host }
        # What this server says by itself, and how to stop it, told once.
        if ($fresh) { & (Join-Path $programs "$name.exe") map --data $data | Out-Host }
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
    }

    function RemoveServer {
        StopService_
        if (Get-Service $name -ErrorAction SilentlyContinue) { sc.exe delete $name | Out-Null }
        Get-NetFirewallRule -DisplayName $name -ErrorAction SilentlyContinue | Remove-NetFirewallRule
        $path = [Environment]::GetEnvironmentVariable('Path', 'Machine') -split ';' | Where-Object { $_ -ne $programs }
        [Environment]::SetEnvironmentVariable('Path', $path -join ';', 'Machine')
        SetAside $programs
        Remove-Item $programs -Recurse -Force
        if ($options['delete-data']) { Remove-Item $state -Recurse -Force }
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
            Say (T 'This machine is a server. I will leave it always on, with HTTPS.' `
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
            Item (T 'run the bots under the same account as the server: on Windows they can read what it keeps, the key of the saved passwords too' `
                    'rodar os bots na mesma conta do servidor: no Windows eles conseguem ler o que ele guarda, inclusive a chave das senhas salvas')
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
                'um servidor precisa de um PowerShell aberto como administrador: abra um e rode de novo')
    }

    switch ($options.command) {
        { $_ -in 'install', 'setup' } { if ($kind -eq 'server') { InstallServer } else { InstallComputer } }
        'update' { if ($kind -eq 'server') { UpdateServer } else { UpdateComputer } }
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

# The setup of Windows is of 32 bits, and so is the PowerShell it starts, which looks for the
# programs in another folder: the one of the system goes on.
if ($PSCommandPath -and [Environment]::Is64BitOperatingSystem -and -not [Environment]::Is64BitProcess) {
    & "$env:SystemRoot\Sysnative\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass `
        -File $PSCommandPath @args
    exit $LASTEXITCODE
}

try {
    Invoke-AnarchyInstall $args
} catch {
    Write-Host "anarchy-bot: $($_.Exception.Message)" -ForegroundColor Red
    # By `iex`, ending would close the window of the person.
    if ($PSCommandPath) { exit 1 }
}
