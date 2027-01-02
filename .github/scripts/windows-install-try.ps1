# Installs what was built on this runner, as a person would, and says whether it starts, answers,
# updates, stops and leaves the data when removed.
param([Parameter(Mandatory)][string]$Setup)
$ErrorActionPreference = 'Stop'

$app = "$env:LOCALAPPDATA\Programs\anarchy-bot"
$data = "$env:LOCALAPPDATA\anarchy-bot"
$program = "$app\anarchy-bot.exe"
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$shortcuts = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\anarchy-bot"

function Check([bool]$good, [string]$what) {
    if (-not $good) { throw "not so: $what" }
    Write-Host "ok: $what"
}

# Waits for the program alone, not for what it leaves running, which `-Wait` would.
function Quietly([string]$file, [string[]]$arguments) {
    $process = Start-Process $file -ArgumentList $arguments -PassThru
    $null = $process.Handle
    Check ($process.WaitForExit(120000)) "$file ended"
    $process.ExitCode
}

function Install([string[]]$more) {
    $quiet = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART') + $more
    $code = Quietly $Setup $quiet
    Check ($code -eq 0) "installed $more, with $code"
}

function Healthy {
    & $program health 2>$null
    $LASTEXITCODE -eq 0
}

function AutoStarts { [bool](Get-ItemProperty $run -Name anarchy-bot -ErrorAction SilentlyContinue) }

# The addresses the port of the program is listened on.
function Listening {
    (Get-NetTCPConnection -LocalPort 4317 -State Listen -ErrorAction SilentlyContinue).LocalAddress
}

# What an older installation left: the shortcut of its name, and the one that showed a code in a
# window of a terminal.
$old = "$shortcuts\anarchy-bot.lnk", "$shortcuts\See the code of anarchy-bot.lnk"
$null = New-Item -ItemType Directory -Force $shortcuts
$old | ForEach-Object { Set-Content $_ 'old' }

Install @('/TASKS=autostart')
Check (Test-Path $program) 'the program is in the folder of the person'
Add-Type -Namespace Win32 -Name Icons -MemberDefinition '[DllImport("shell32.dll", CharSet = CharSet.Unicode)] public static extern uint ExtractIconEx(string file, int index, IntPtr[] large, IntPtr[] small, uint count);'
foreach ($carrier in $program, "$app\anarchy-botw.exe") {
    Check ([Win32.Icons]::ExtractIconEx($carrier, -1, $null, $null, 0) -gt 0) "$carrier carries the icon"
}
Check (Test-Path "$shortcuts\Open anarchy.lnk") 'there is a shortcut that opens it'
Check (-not ($old | Where-Object { Test-Path $_ })) 'and those of before are gone'
$said = (Get-ItemProperty $run -Name anarchy-bot).'anarchy-bot'
Check ($said -eq "`"$app\anarchy-botw.exe`" start") 'it starts with Windows, as asked, with no window'

$clock = [Diagnostics.Stopwatch]::StartNew()
& $program start
Check ($LASTEXITCODE -eq 0) 'it started'
Write-Host "from start to healthy, the first time: $($clock.ElapsedMilliseconds) ms"
Check (Healthy) 'it is well'
Check ((@(Listening) -join ' ') -eq '127.0.0.1') 'only this computer reaches it'
$page = curl.exe --fail --silent http://127.0.0.1:4317/
Check ("$page" -match '<title>') 'the screen is inside the program'
$link = & $program link --data $data
$entered = curl.exe --silent --output NUL --write-out '%{http_code}' $link
Check ($entered -eq '303') 'a link enters once'
Check ("$(& $program code)" -match '^\d{6}$') 'its code is shown with no window'
Check (@(Get-ChildItem "$shortcuts\*.lnk").Count -eq 2) 'the menu opens it and stops it, and shows no code'
Check (Test-Path "$data\anarchy.db") 'the data is in the folder of the person'
Check (Test-Path "$env:USERPROFILE\anarchy-bot") 'the agents have a folder of their own'
Set-Content "$data\kept" 'mine'

Install @()
for ($i = 0; $i -lt 100 -and -not (Healthy); $i++) { Start-Sleep -Milliseconds 200 }
Check (Healthy) 'an update starts again what was running'
Check (AutoStarts) 'an update keeps the start with Windows'
Check ((Get-Content "$data\kept") -eq 'mine') 'an update keeps the data'

# Turned off and on as the screen of the program does, an update keeps it so.
& $program autostart off
Check ($LASTEXITCODE -eq 0 -and -not (AutoStarts)) 'the program no longer starts with Windows'
# At once, with the server of the last update perhaps still starting.
Install @()
Check (-not (AutoStarts)) 'an update leaves it off'
& $program autostart on
Check ($LASTEXITCODE -eq 0 -and (AutoStarts)) 'the program starts with Windows again'
$said = (Get-ItemProperty $run -Name anarchy-bot).'anarchy-bot'
Check ($said -eq "`"$app\anarchy-botw.exe`" start") 'with the line the installer writes'
Install @()
Check (AutoStarts) 'an update leaves it on'
for ($i = 0; $i -lt 100 -and -not (Healthy); $i++) { Start-Sleep -Milliseconds 200 }
Check (Healthy) 'it is well again'

& $program stop
Check ($LASTEXITCODE -eq 0) 'it stopped'
Check (-not (Healthy)) 'nothing answers'
Check (-not (Get-Process anarchy-bot -ErrorAction SilentlyContinue)) 'no process is left'
& $program stop
Check ($LASTEXITCODE -eq 2) 'there was nothing left to stop'

$clock.Restart()
# As Windows itself starts it: handed a pipe, the server would keep it open and the script waiting.
Start-Process "$app\anarchy-botw.exe" -ArgumentList 'start'
for ($i = 0; $i -lt 300 -and -not (Healthy); $i++) { Start-Sleep -Milliseconds 100 }
Check (Healthy) 'the start with no window works'
Write-Host "from start to healthy, with data: $($clock.ElapsedMilliseconds) ms"

# Serving the other machines is a choice the person writes down.
& $program stop
Check ($LASTEXITCODE -eq 0) 'it stopped'
Set-Content "$data\options.txt" '# the house', '--listen', '0.0.0.0', '--address', "http://$($env:COMPUTERNAME):4317"
& $program start
Check ($LASTEXITCODE -eq 0 -and (Healthy)) 'it started with what was written'
Check (@(Listening) -contains '0.0.0.0') 'the other computers reach it'
$page = curl.exe --silent --resolve "$($env:COMPUTERNAME):4317:127.0.0.1" "http://$($env:COMPUTERNAME):4317/"
Check ("$page" -match '<title>') 'it answers by the name of the computer'

# A server left running is ended by the removal.
$removed = Start-Process "$app\unins000.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES' -Wait -PassThru
Check ($removed.ExitCode -eq 0) 'removed'
Check (-not (Test-Path $program)) 'the program is gone'
Check (-not (Test-Path $shortcuts)) 'the shortcuts are gone'
Check (-not (AutoStarts)) 'it no longer starts with Windows'
Check (-not (Get-Process anarchy-bot -ErrorAction SilentlyContinue) -and -not (Listening)) 'nothing is left running'
Check ((Get-Content "$data\kept") -eq 'mine') 'the data stays'
Check (Test-Path "$data\anarchy.db") 'the database stays'

# A new install, with nothing said, starts with Windows, as the first page of the setup chooses.
Install @()
Check (AutoStarts) 'a new install starts with Windows'
$removed = Start-Process "$app\unins000.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES' -Wait -PassThru
Check ($removed.ExitCode -eq 0 -and -not (Test-Path $program)) 'removed again'
Check ((Get-Content "$data\kept") -eq 'mine') 'the data still stays'
