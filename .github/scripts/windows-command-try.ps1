# Puts what was built on this runner on a Windows by the installer of the terminal, as a person
# would: on a computer, and as the service of a server, which runs with nobody signed in. The
# server is entered by HTTPS, ended, updated, made to fail an update and removed.
# `windows-command-try.ps1 -Setup <setup> -Zip <packed program>`, run as administrator from the
# root of the project.
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Zip)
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
function Installer([string[]]$words) {
    $said = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$work\install.ps1" @words 6>&1
    $said | Out-Host
    "$said"
}

# The key of this try, written into the installer as the packaging writes ours.
$key = & $bash release/sign.sh keys (Slashed "$work\key")
$text = [IO.File]::ReadAllText("$PWD\windows\install.ps1") -replace "(?m)^    \`$keys = '[^']*'", "    `$keys = '$key'"
[IO.File]::WriteAllText("$work\install.ps1", $text)
Check ($text.Contains($key)) 'the installer has the key of this try'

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
function ServerRelease([string]$folder, [scriptblock]$change) {
    $files = "$work\$folder-files"
    Expand-Archive $Zip $files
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

$given = @('--domain', $name, '--certificate', 'C:\certificate\chain.pem', '--certificate-key', 'C:\certificate\key.pem', '--no-tools')
$said = Installer (@('--server', '--yes', '--from', $first) + $given)
Check ($said -match 'HTTPS on') 'installed as a service'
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
$link = [regex]::Match($said, "https://$name/enter\?once=[0-9a-f]+").Value
$headers = "$(Https @('--output', 'NUL', '--dump-header', '-', $link))"
$cookie = [regex]::Match($headers, '(?i)set-cookie: ([^;]*)').Groups[1].Value
Check ([bool]$cookie) 'entered by HTTPS'
function In { "$(Https @('--output', 'NUL', '--write-out', '%{http_code}', '--header', "cookie: $cookie", "https://$name/session"))" -eq '204' }
Check (In) 'still in'

Stop-Process -Id $service.ProcessId -Force
Start-Sleep -Seconds 5
Check (In) 'back after the server fell'

$command = "$programs\anarchy-bot.exe"
$said = "$(& $command)"
Check ($said -match "https://$name") 'anarchy-bot says how it stands'
$said = "$(& $command update --from $second 6>&1)"
Write-Host $said
Check ($said -match 'Updated') 'updated by its own command'
Check (In) 'still in after the update'
$said = "$(& $command update --from $broken 6>&1)"
Write-Host $said
Check ($said -match 'the one before is back') 'went back from one that does not start'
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

& $command uninstall --yes | Out-Host
Check (-not (Get-Service anarchy-bot -ErrorAction SilentlyContinue)) 'the service is gone'
Check (-not (Test-Path $programs)) 'the program is gone'
Check (-not (Get-ScheduledTask anarchy-bot-update -ErrorAction SilentlyContinue)) 'the task is gone'
Check (-not (Get-NetFirewallRule -DisplayName anarchy-bot -ErrorAction SilentlyContinue)) 'the firewall is closed again'
Check (Test-Path "$state\data\anarchy.db") 'the data stays'

# As the setup of Windows puts a server, with the files it brought.
$said = Installer (@('--server', '--yes', '--unpacked', "$work\first-files") + $given)
Check (In) 'installed again over the data'
$said = Installer @('uninstall', '--delete-data', '--yes')
Check (-not (Test-Path $state)) 'removed with the data'
