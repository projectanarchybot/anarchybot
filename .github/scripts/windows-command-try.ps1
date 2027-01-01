# Puts what was built on this runner on a Windows by the installer of the terminal, as a person
# would: on a computer, and as the service of a server, which runs with nobody signed in. The
# server is entered by HTTPS, ended, updated, made to fail an update and removed. Its bots are tried
# in their account: what they are refused, a turn, a command and the browser. Then a server of the
# version before is updated.
# `windows-command-try.ps1 -Setup <setup> -Zip <packed program> -Before <packed program of the
# version before> -Fake <fake tool>`, run as administrator from the root of the project.
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Zip,
    [Parameter(Mandatory)][string]$Before, [Parameter(Mandatory)][string]$Fake)
$ErrorActionPreference = 'Stop'
# A test never talks to the real service of accounts, nor to who makes anarchy.
$env:ANARCHY_NO_ACCOUNTS = '1'
$env:ANARCHY_NO_REPORTS = '1'
$env:ANARCHY_NO_MAP = '1'

$name = 'team.localhost'
$work = Join-Path ([IO.Path]::GetTempPath()) "try-$([guid]::NewGuid())"
$null = New-Item -ItemType Directory $work
$programs = "$env:ProgramFiles\anarchy-bot"
$state = "$env:ProgramData\anarchy-bot"
$mine = "$env:LOCALAPPDATA\Programs\anarchy-bot"
$bash = "$env:ProgramFiles\Git\bin\bash.exe"
$openssl = "$env:ProgramFiles\Git\usr\bin\openssl.exe"

function Check([bool]$good, [string]$what) {
    if (-not $good) { throw "not so: $what" }
    Write-Host "ok: $what"
}
function Slashed([string]$path) { $path -replace '\\', '/' }

# Runs the installer in a PowerShell of its own, as a person does, and returns what it said.
function Installer([string[]]$words, [string]$script = "$work\install.ps1") {
    $said = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $script @words 6>&1
    $said | Out-Host
    "$said"
}

# The key of this try, written into the installer as the packaging writes ours.
$key = & $bash release/sign.sh keys (Slashed "$work\key")
function Keyed([string]$from, [string]$to) {
    $text = [IO.File]::ReadAllText($from) -replace "(?m)^    \`$keys = '[^']*'", "    `$keys = '$key'"
    [IO.File]::WriteAllText($to, $text)
    Check ($text.Contains($key)) 'the installer has the key of this try'
}
Keyed "$PWD\windows\install.ps1" "$work\install.ps1"

# A release: a folder with the files, their sums and the signature of the sums.
function Release([string]$folder, [string]$file) {
    $sum = (Get-FileHash "$folder\$file" -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText("$folder\SHA256SUMS", "$sum  $file`n")
    # Shown, or what it says would be part of what a function that calls this returns.
    & $bash release/sign.sh sign (Slashed "$work\key") (Slashed "$folder\SHA256SUMS") | Out-Host
    Check ($LASTEXITCODE -eq 0) "signed $folder"
}

# --- On a computer ----------------------------------------------------------------------------

$null = New-Item -ItemType Directory "$work\setup"
Copy-Item $Setup "$work\setup\anarchy-bot-setup-x64.exe"
Release "$work\setup" 'anarchy-bot-setup-x64.exe'
$fromSetup = "$work\setup\anarchy-bot-setup-x64.exe"

$said = Installer @('--computer', '--yes', '--no-tools', '--from', $fromSetup)
Check ($said -match 'Icon in the Start menu') 'installed for the person'
Copy-Item "$work\install.ps1" "$mine\install.ps1" -Force
Check ((Get-Content "$mine\install.env") -contains 'KIND=computer') 'it knows how it was installed'
$said = "$(& "$mine\anarchy-bot.exe")"
Check ($said -match '127\.0\.0\.1') 'anarchy-bot says how it stands'
$said = "$(& "$mine\anarchy-bot.exe" setup --yes --no-tools 6>&1)"
Write-Host $said
Check ($said -match 'enter\?once=') 'setup puts right what is not and ends saying how to get in'
& "$mine\anarchy-bot.exe" update --from $fromSetup | Out-Host
Check ($LASTEXITCODE -eq 0) 'updated by its own command'
& "$mine\anarchy-bot.exe" health
Check ($LASTEXITCODE -eq 0) 'it is well after the update'
& "$mine\anarchy-bot.exe" uninstall --yes | Out-Host
Check ($LASTEXITCODE -eq 0 -and -not (Test-Path "$mine\anarchy-bot.exe")) 'removed'
Check (Test-Path "$env:LOCALAPPDATA\anarchy-bot\anarchy.db") 'the data stays'

# Removed from the screen: what it kept is erased, and its installer takes the program away.
$said = Installer @('--computer', '--yes', '--no-tools', '--from', $fromSetup)
Copy-Item "$work\install.ps1" "$mine\install.ps1" -Force
$link = [regex]::Match("$(& "$mine\anarchy-bot.exe" link)", 'http://127\.0\.0\.1:\d+/enter\?once=[0-9a-f]+').Value
$headers = "$(curl.exe --silent --output NUL --dump-header - $link)"
$cookie = [regex]::Match($headers, '(?i)set-cookie: ([^;]*)').Groups[1].Value
$said = "$(node .github/scripts/remove-from-screen.mjs ($link -replace '/enter.*') $cookie)"
Check ($said -match 'the program goes too') 'removed from the screen'
foreach ($i in 1..60) {
    if (-not (Test-Path "$mine\anarchy-bot.exe") -and -not (Test-Path "$env:LOCALAPPDATA\anarchy-bot")) { break }
    Start-Sleep -Seconds 1
}
Check (-not (Test-Path "$mine\anarchy-bot.exe")) 'the program is gone'
Check (-not (Test-Path "$env:LOCALAPPDATA\anarchy-bot\anarchy.db")) 'and what it kept'

# --- On a server ------------------------------------------------------------------------------

# A certificate of the person, from an authority of this try.
& $openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj /CN=try -keyout "$work\authority.key" -out "$work\root.crt" 2>$null
& $openssl req -newkey rsa:2048 -nodes -subj "/CN=$name" -keyout "$work\key.pem" -out "$work\asked.csr" 2>$null
[IO.File]::WriteAllText("$work\names", "subjectAltName=DNS:$name`n")
& $openssl x509 -req -in "$work\asked.csr" -CA "$work\root.crt" -CAkey "$work\authority.key" -days 2 -set_serial 1 -extfile "$work\names" -out "$work\chain.pem" 2>$null
Check (Test-Path "$work\chain.pem") 'there is a certificate'
# Read by the account of the service.
$null = New-Item -ItemType Directory -Force 'C:\certificate'
Copy-Item "$work\chain.pem", "$work\key.pem" 'C:\certificate'

# Three releases: the one built, another of it and one that does not start.
function ServerRelease([string]$folder, [scriptblock]$change, [string]$from = $Zip) {
    $files = "$work\$folder-files"
    Expand-Archive $from $files
    Copy-Item "$work\install.ps1" "$files\install.ps1" -Force
    & $change $files
    $null = New-Item -ItemType Directory "$work\$folder"
    Compress-Archive "$files\*" "$work\$folder\anarchy-bot-windows-x64.zip"
    Release "$work\$folder" 'anarchy-bot-windows-x64.zip'
    "$work\$folder\anarchy-bot-windows-x64.zip"
}
$first = ServerRelease 'first' { }
# What follows a program in its file is not read by Windows, and makes it another file.
$second = ServerRelease 'second' { param($files) Add-Content "$files\anarchy-bot.exe" 'again' }
$broken = ServerRelease 'broken' { param($files) Copy-Item "$env:SystemRoot\System32\where.exe" "$files\anarchy-bot.exe" -Force }

Expand-Archive $Before "$work\of-before"
Keyed "$work\of-before\install.ps1" "$work\of-before\keyed.ps1"
$old = ServerRelease 'old' { param($files) Copy-Item "$work\of-before\keyed.ps1" "$files\install.ps1" -Force } $Before

$given = @('--domain', $name, '--certificate', 'C:\certificate\chain.pem', '--certificate-key', 'C:\certificate\key.pem', '--no-tools')
# As the setup of Windows runs it: what it hands over is in a folder, the way in included.
$window = "$work\window"
$null = New-Item -ItemType Directory $window
$said = Installer (@('--server', '--yes', '--from', $first, '--window', $window) + $given)
Check ($said -match 'HTTPS on') 'installed as a service'
Check ((Get-Content "$window\stage") -eq 'entry') 'it says where it is'
Check ($said -notmatch 'once=' -and (Get-Content "$window\log" -Raw) -notmatch 'once=') 'the way in is neither said nor logged'
# The window of the setup opens it on this computer, where nothing is asked to get in.
$here = "$(Get-Content "$window\entry" -Raw)"
Check ($here -match '^http://127\.0\.0\.1:\d+/enter\?once=[0-9a-f]+$') 'it hands a way in of this computer'
$headers = "$(curl.exe --silent --output NUL --dump-header - $here)"
Check ($headers -match '(?i)set-cookie: ') 'which gets in'
$service = Get-CimInstance Win32_Service -Filter "Name='anarchy-bot'"
Check ($service.StartName -eq 'NT SERVICE\anarchy-bot') 'with an account of its own'
Check ($service.StartMode -eq 'Auto') 'which starts with Windows'
$process = Get-CimInstance Win32_Process -Filter "ProcessId=$($service.ProcessId)"
Check ($process.SessionId -eq 0) 'and runs with nobody signed in'
$owner = Invoke-CimMethod $process -MethodName GetOwner
Check ($owner.User -eq 'anarchy-bot') "as that account, not $($owner.Domain)\$($owner.User)"
$told = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Services\anarchy-bot' Environment).Environment
Check ($told -contains 'ANARCHY_NO_ACCOUNTS=1') 'what was asked to stay off is kept for the server'
$privileges = "$(sc.exe qprivs anarchy-bot)"
Check ($privileges -notmatch 'SeImpersonatePrivilege') 'which has none of the powers of a service'
$who = (Get-Acl "$state\data").Access.IdentityReference.Value
Check (-not ($who -match 'Users|Everyone')) "what it keeps is closed to others: $who"
Check ([bool](Get-NetFirewallRule -DisplayName anarchy-bot -ErrorAction SilentlyContinue)) 'the firewall lets HTTPS in'

function Https([string[]]$words) {
    curl.exe --silent --show-error --cacert "$work\root.crt" --ssl-no-revoke --resolve "$($name):443:127.0.0.1" --retry 30 --retry-all-errors --retry-delay 1 @words
}
$link = [regex]::Match("$(& "$programs\anarchy-bot.exe" link)", "https://$name/enter\?once=[0-9a-f]+").Value
$headers = "$(Https @('--output', 'NUL', '--dump-header', '-', $link))"
$cookie = [regex]::Match($headers, '(?i)set-cookie: ([^;]*)').Groups[1].Value
Check ([bool]$cookie) 'entered by HTTPS'
function In { "$(Https @('--output', 'NUL', '--write-out', '%{http_code}', '--header', "cookie: $cookie", "https://$name/session"))" -eq '204' }
Check (In) 'still in'

Stop-Process -Id $service.ProcessId -Force
Start-Sleep -Seconds 5
Check (In) 'back after the server fell'

# --- The account of the bots ------------------------------------------------------------------

$bots = "$state\bots"
$agent = "$programs\agent"
# The turn of a bot is asked by the name of the certificate.
Add-Content "$env:SystemRoot\System32\drivers\etc\hosts" "`n127.0.0.1 $name"
$env:NODE_EXTRA_CA_CERTS = "$work\root.crt"

# Runs a program in the account of the bots, by the copy the server uses, and returns what it said
# and how it ended.
function AsBots([string[]]$words) {
    Push-Location $bots
    $ErrorActionPreference = 'Continue'
    try { $said = "$(& "$agent\run.exe" @words 2>&1)" } finally { Pop-Location }
    @{ said = $said; code = $LASTEXITCODE }
}
function Refused([string]$what, [string[]]$words) {
    $ran = AsBots (@('cmd.exe', '/d', '/c') + $words)
    Check ($ran.code -ne 0 -and $ran.said -match 'Access is denied') "the bots are refused $what`: $($ran.said)"
}
# What curl ends with: 7 is a connection that was not made.
function Reached([string]$url) { (AsBots @('curl.exe', '--silent', '--insecure', '--max-time', '5', $url)).code }

# The tool that answers in the turns, signed in, where the bots have theirs.
function PutFake {
    $null = New-Item -ItemType Directory -Force "$bots\.local\bin", "$bots\.claude"
    Copy-Item $Fake "$bots\.local\bin\claude.exe" -Force
    foreach ($mark in "$bots\.local\bin\claude.signed-in", "$bots\.claude\signed-in") { $null = New-Item -Force $mark }
    Restart-Service anarchy-bot
}

# A turn, asked of the server as a tab asks, and the browser, driven as the server drives it.
function Turn {
    Check (In) 'the server answers before the turn'
    node .github/scripts/windows-bots-turn.mjs $name $cookie "$agent\chromium.exe" "$bots\browser-try"
    Check ($LASTEXITCODE -eq 0) 'a turn of a bot and the browser work'
    $answering = @(Get-CimInstance Win32_Process -Filter "Name='claude.exe'" | Where-Object { $_.ExecutablePath -like "$bots\*" })
    Check ($answering.Count -gt 0) 'the tool of the turn is still there'
    foreach ($one in $answering) {
        Check ((Invoke-CimMethod $one -MethodName GetOwner).User -eq 'anarchy-bots') 'in the account of the bots'
    }
}

function BotsAreApart {
    $hands = Get-CimInstance Win32_Service -Filter "Name='anarchy-bot-bots'"
    Check ($hands.StartName -match '\\anarchy-bots$') "a second service, in the account of the bots: $($hands.StartName)"
    Check ($hands.StartMode -eq 'Auto') 'which starts with Windows'
    # Not by `Get-LocalGroupMember`, which fails on a group with a member that no longer exists.
    $admins = net.exe localgroup Administrators
    Check (-not ($admins -match 'anarchy-bots')) 'the account does not take care of the machine'
    $ran = AsBots @('whoami.exe')
    Check ($ran.code -eq 0 -and $ran.said -match '\\anarchy-bots$') "a command runs as the bots: $($ran.said)"
    $powers = [regex]::Matches((AsBots @('whoami.exe', '/priv')).said, 'Se\w+Privilege').Value
    Check (($powers -join ',') -eq 'SeChangeNotifyPrivilege') "with no power of its own: $powers"

    # Each is there, or being refused it would say nothing.
    $null = New-Item -ItemType Directory -Force "$state\data\backups"
    foreach ($one in "$state\data\backups\copy", "$env:USERPROFILE\of-another") { Set-Content $one 'private' }
    foreach ($one in "$state\data\anarchy.db", "$state\data\vault.key", "$state\data\backups\copy", "$env:USERPROFILE\of-another") {
        Check (Test-Path $one) "there is $one"
        Refused "to read $one" @('type', $one)
    }
    # They go through it to what is theirs inside, and `dir` calls a list it is refused an empty one.
    $ran = AsBots @('cmd.exe', '/d', '/c', 'dir', "$state\data")
    Check ($ran.code -ne 0 -and $ran.said -notmatch 'anarchy\.db') "the bots see nothing of what the server keeps: $($ran.said)"
    Refused 'to write beside the program' @('copy', 'nul', "$programs\of-the-bots")
    Refused 'to write in what the server keeps' @('copy', 'nul', "$state\data\of-the-bots")
    $ran = AsBots @('cmd.exe', '/d', '/c', 'copy', 'nul', "$state\projects\of-the-bots")
    Check ($ran.code -eq 0) "they write in the projects: $($ran.said)"

    # Something of the machine listening, on each of its addresses, and one of the ports the bots
    # reach: a server they start themselves. Windows picks that one, for it keeps some to itself.
    $here = (Get-NetIPAddress -AddressFamily IPv4 | Where-Object { $_.IPAddress -notmatch '^(127|169)\.' } | Select-Object -First 1).IPAddress
    $listening = foreach ($at in @('127.0.0.1', 7777), @('::1', 7777), @($here, 7778), @('127.0.0.1', 0)) {
        $one = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Parse($at[0])), $at[1]
        $one.Start()
        $one
    }
    try {
        curl.exe --silent --max-time 2 http://127.0.0.1:7777
        Check ($LASTEXITCODE -ne 7) 'who takes care of the machine reaches its port'
        foreach ($url in 'http://127.0.0.1:7777', 'http://[::1]:7777', "http://$($here):7778", 'https://127.0.0.1:443', 'http://169.254.169.254') {
            Check ((Reached $url) -eq 7) "the bots do not reach $url"
        }
        Check ((Reached "http://127.0.0.1:$($listening[-1].LocalEndpoint.Port)") -ne 7) 'they reach what they start above the ports of the machine'
    } finally {
        foreach ($one in $listening) { $one.Stop() }
    }
    Check ((Reached 'https://github.com') -eq 0) 'and the internet'

    PutFake
    Turn
}

function NothingOfTheBots {
    Check (-not (Get-Service anarchy-bot-bots -ErrorAction SilentlyContinue)) 'the service of the bots is gone'
    Check (-not (Get-LocalUser -Name anarchy-bots -ErrorAction SilentlyContinue)) 'and their account'
    netsh.exe wfp show filters "file=$work\filters.xml" | Out-Null
    Check (-not (Select-String -Quiet -Path "$work\filters.xml" -Pattern 'What the bots do not reach')) 'and their filters'
}

$command = "$programs\anarchy-bot.exe"
BotsAreApart

$said = "$(& $command)"
Check ($said -match "https://$name") 'anarchy-bot says how it stands'
$said = "$(& $command update --from $second 6>&1)"
Write-Host $said
Check ($said -match 'Updated') 'updated by its own command'
Check (In) 'still in after the update'
$said = "$(& $command update --from $broken 6>&1)"
Write-Host $said
Check ($said -match 'the previous one was restored') 'went back from one that does not start'
Check (In) 'still in after going back'

# The button of the page: the server, which may not write its program, asks the task of the system,
# which looks in the releases named beside the program.
$third = ServerRelease 'third' { param($files) Add-Content "$files\anarchy-bot.exe" 'third' }
$served = "$work\served"
$null = New-Item -ItemType Directory "$served\latest\download", "$served\download\v999.0.0"
Copy-Item $third "$served\download\v999.0.0\anarchy-bot-windows-x64.zip"
$sum = (Get-FileHash $third -Algorithm SHA256).Hash.ToLowerInvariant()
$told = '{"channel":"stable","version":"999.0.0","serial":0,"share":100,"stopped":[],' +
    '"changes":{"pt":"Teste","en":"Try"},"packages":[{"name":"anarchy-bot-windows-x64.zip",' +
    "`"size`":$((Get-Item $third).Length),`"sha256`":`"$sum`"}]}"
[IO.File]::WriteAllText("$served\latest\download\stable.json", $told)
& $bash release/sign.sh sign (Slashed "$work\key") (Slashed "$served\latest\download\stable.json") | Out-Host
Check ($LASTEXITCODE -eq 0) 'signed what the release says'
$web = Start-Process python -ArgumentList '-m', 'http.server', '8200', '--bind', '127.0.0.1', '--directory', "`"$served`"" -PassThru -WindowStyle Hidden
[IO.File]::WriteAllText("$programs\test-releases", "http://127.0.0.1:8200`n$key`n")
Restart-Service anarchy-bot
Check (In) 'reads where to look'
Https @('--request', 'POST', '--fail', '--header', "cookie: $cookie", '--header', "origin: https://$name", "https://$name/program/update")
Check ($LASTEXITCODE -eq 0) 'the button was pressed'
$result = "$programs\updates\result"
for ($i = 0; $i -lt 240 -and "$(Get-Content $result -ErrorAction SilentlyContinue)" -ne 'done'; $i++) { Start-Sleep -Seconds 1 }
Get-ScheduledTaskInfo anarchy-bot-update | Out-Host
Check ("$(Get-Content $result -ErrorAction SilentlyContinue)" -eq 'done') "updated by the button: $(Get-Content $result -ErrorAction SilentlyContinue)"
Check ((Get-FileHash $command).Hash -eq (Get-FileHash "$work\third-files\anarchy-bot.exe").Hash) 'by the program that was published'
Check (In) 'still in after the button'
Stop-Process -Id $web.Id
# The task of the system, not a person, ran the installer of the new version.
Check ((AsBots @('whoami.exe')).said -match '\\anarchy-bots$') 'the bots are still in their account'
Refused 'to read the key after the button' @('type', "$state\data\vault.key")
Turn

& $command uninstall --yes | Out-Host
Check (-not (Get-Service anarchy-bot -ErrorAction SilentlyContinue)) 'the service is gone'
Check (-not (Test-Path $programs)) 'the program is gone'
Check (-not (Get-ScheduledTask anarchy-bot-update -ErrorAction SilentlyContinue)) 'the task is gone'
Check (-not (Get-NetFirewallRule -DisplayName anarchy-bot -ErrorAction SilentlyContinue)) 'the firewall is closed again'
NothingOfTheBots
Check (Test-Path "$state\data\anarchy.db") 'the data stays'

# As the setup of Windows puts a server, with the files it brought.
$again = "$work\window-again"
$null = New-Item -ItemType Directory $again
$said = Installer (@('--server', '--yes', '--unpacked', "$work\first-files", '--window', $again) + $given)
Check (In) 'installed again over the data'

# Removed from the screen: the server erases what it kept, and the system takes the program, the
# services, the account of the bots and the rules of the firewall away, with nothing typed.
$here = "$(Get-Content "$again\entry" -Raw)"
$headers = "$(curl.exe --silent --output NUL --dump-header - $here)"
$owner = [regex]::Match($headers, '(?i)set-cookie: ([^;]*)').Groups[1].Value
# With no account, that it is the owner is proven by a code good once, left beside the server.
$proof = '123456'
$sum = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($proof)))
$null = New-Item -ItemType Directory -Force "$state\data\links"
$null = New-Item "$state\data\links\code-$($sum.ToLowerInvariant())"
$said = "$(node .github/scripts/remove-from-screen.mjs ($here -replace '/enter.*') $owner $proof)"
Check ($said -match 'the program goes too') 'removed from the screen of a server'
foreach ($i in 1..120) {
    if (-not (Test-Path $programs) -and -not (Test-Path $state) -and
        -not (Get-ScheduledTask anarchy-bot-update -ErrorAction SilentlyContinue)) { break }
    Start-Sleep -Seconds 1
}
Check (-not (Get-Service anarchy-bot -ErrorAction SilentlyContinue)) 'the service is gone'
Check (-not (Test-Path $programs)) 'the program is gone'
Check (-not (Test-Path $state)) 'and what it kept'
Check (-not (Get-ScheduledTask anarchy-bot-update -ErrorAction SilentlyContinue)) 'the task is gone'
Check (-not (Get-NetFirewallRule -DisplayName anarchy-bot -ErrorAction SilentlyContinue)) 'the firewall is closed again'
NothingOfTheBots

# --- A server of the version before, updated --------------------------------------------------

$said = Installer (@('--server', '--yes', '--from', $old) + $given) "$work\of-before\keyed.ps1"
Check (-not (Get-Service anarchy-bot-bots -ErrorAction SilentlyContinue)) 'the version before has one account'
$link = [regex]::Match($said, "https://$name/enter\?once=[0-9a-f]+").Value
$headers = "$(Https @('--output', 'NUL', '--dump-header', '-', $link))"
$cookie = [regex]::Match($headers, '(?i)set-cookie: ([^;]*)').Groups[1].Value
Check (In) 'entered the server of before'
# The sign-in of Codex, which it keeps with the data, and that of Claude, with the bots.
$null = New-Item -ItemType Directory -Force "$state\data\codex", "$bots\.claude"
Set-Content "$state\data\codex\auth.json" 'of codex'
Set-Content "$bots\.claude\.credentials.json" 'of claude'

# By the installer of the new version, as whoever downloads it does: the one of before changes the
# program and knows nothing of the account of the bots.
$said = Installer @('update', '--from', $second)
Check ($said -match 'Updated') 'updated from the version before'
Check (In) 'still in'
Check ((Get-Content "$bots\.codex\auth.json") -eq 'of codex') 'Codex is still signed in'
Check ((Get-Content "$bots\.claude\.credentials.json") -eq 'of claude') 'and Claude'
BotsAreApart
$said = Installer @('uninstall', '--delete-data', '--yes')
Check (-not (Test-Path $state)) 'removed with the data'
NothingOfTheBots
