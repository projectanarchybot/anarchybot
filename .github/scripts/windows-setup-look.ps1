# Opens the setup of Windows as a person sees it, goes to "Alterar opções" and pictures both pages,
# which an installation with no window never shows. Then asks for a server while this script holds
# the port of the web: the installation runs unseen, says why it stopped, is tried again and closed.
# Nothing is installed. Run as administrator.
# `windows-setup-look.ps1 -Setup <setup> -Into <folder of the pictures>`
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Into)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing

# Should anything go further than it is to, it stays away from the services of who makes anarchy.
$env:ANARCHY_NO_ACCOUNTS = '1'
$env:ANARCHY_NO_REPORTS = '1'
$env:ANARCHY_NO_MAP = '1'

Add-Type -Namespace Win32 -Name Screen -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr first, IntPtr second);
[DllImport("user32.dll")] public static extern bool RedrawWindow(IntPtr window, IntPtr area, IntPtr region, uint flags);
[DllImport("dwmapi.dll")] public static extern int DwmFlush();
'@

$null = New-Item -ItemType Directory -Force $Into

function Named($within, [string]$name) {
    $by = New-Object Windows.Automation.PropertyCondition(
        [Windows.Automation.AutomationElement]::NameProperty, $name)
    $within.FindFirst([Windows.Automation.TreeScope]::Descendants, $by)
}

# The window of the setup, which is that of a program it unpacks, found by what it shows.
function Shown([string]$button) {
    $all = [Windows.Automation.Condition]::TrueCondition
    $seen = @()
    for ($i = 0; $i -lt 150; $i++) {
        $ours = @(Get-Process 'anarchy-bot-setup*' -ErrorAction SilentlyContinue).Id
        $windows = [Windows.Automation.AutomationElement]::RootElement.FindAll(
            [Windows.Automation.TreeScope]::Children, $all)
        foreach ($window in $windows) {
            if ($window.Current.ProcessId -notin $ours) { continue }
            if (Named $window $button) { return $window }
            $seen = @($window.FindAll([Windows.Automation.TreeScope]::Descendants, $all) |
                    ForEach-Object { $_.Current.Name } | Where-Object { $_ })
        }
        Start-Sleep -Milliseconds 200
    }
    throw "not on the screen: $button; what is there: $($seen -join ' | ')"
}

# A person who opens the setup goes on with Enter: one of its controls has the keyboard. The window
# itself is not one that takes it.
function Keyboard {
    $with = 'nothing'
    for ($i = 0; $i -lt 150; $i++) {
        $ours = @(Get-Process 'anarchy-bot-setup*' -ErrorAction SilentlyContinue).Id
        $focused = [Windows.Automation.AutomationElement]::FocusedElement
        if ($focused) {
            if ($focused.Current.ProcessId -in $ours) { return $focused.Current.Name }
            $with = "$($focused.Current.Name) of $((Get-Process -Id $focused.Current.ProcessId).ProcessName)"
        }
        Start-Sleep -Milliseconds 200
    }
    throw "the setup does not have the keyboard, which is with: $with"
}

function Picture($window, [string]$name) {
    # What was just shown is drawn now (RDW_UPDATENOW and RDW_ALLCHILDREN), and put on the screen.
    $handle = [IntPtr]$window.Current.NativeWindowHandle
    $null = [Win32.Screen]::RedrawWindow($handle, [IntPtr]::Zero, [IntPtr]::Zero, 0x180)
    $null = [Win32.Screen]::DwmFlush()
    $at = $window.Current.BoundingRectangle
    $picture = New-Object Drawing.Bitmap ([int]$at.Width), ([int]$at.Height)
    $drawing = [Drawing.Graphics]::FromImage($picture)
    $drawing.CopyFromScreen([int]$at.X, [int]$at.Y, 0, 0, $picture.Size)
    $picture.Save("$Into\$name.png")
    $drawing.Dispose()
    $picture.Dispose()
}

function Check([bool]$good, [string]$what) {
    if (-not $good) { throw "not so: $what" }
    Write-Host "ok: $what"
}

# Posted (BM_CLICK), so that this goes on looking while what the button does takes its time.
function Press($window, [string]$button) {
    $handle = [IntPtr](Named $window $button).Current.NativeWindowHandle
    $null = [Win32.Screen]::PostMessage($handle, 0xF5, [IntPtr]::Zero, [IntPtr]::Zero)
}

# The windows of a terminal that are on the screen, of the old console or of the new one.
function Terminals {
    $all = [Windows.Automation.Condition]::TrueCondition
    [Windows.Automation.AutomationElement]::RootElement.FindAll([Windows.Automation.TreeScope]::Children, $all) |
        Where-Object {
            $_.Current.ClassName -in 'ConsoleWindowClass', 'CASCADIA_HOSTING_WINDOW_CLASS' -and
            -not $_.Current.IsOffscreen
        } | ForEach-Object { $_.Current.NativeWindowHandle }
}

# Waits for the page of a failure, which is written to the log, seeing that no terminal shows.
function Failure([string]$log, $already) {
    for ($i = 0; $i -lt 1200; $i++) {
        $new = @(Terminals | Where-Object { $_ -notin $already })
        if ($new) { throw 'a window of a terminal showed' }
        if ((Test-Path $log) -and (Get-Process 'anarchy-bot-setup*' -ErrorAction SilentlyContinue)) {
            return Shown 'Tentar novamente'
        }
        Start-Sleep -Milliseconds 100
    }
    throw 'the installation of the server did not end'
}

$log = "$env:LOCALAPPDATA\anarchy-bot-setup.log"
Remove-Item $log -ErrorAction SilentlyContinue
$taken = $null
$null = Start-Process $Setup -ArgumentList '/LANG=pt'
try {
    $window = Shown 'Alterar opções'
    Write-Host "ok: it opens with the keyboard, on: $(Keyboard)"
    Picture $window 'setup-first'
    $change = Named $window 'Alterar opções'
    $change.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    $null = Shown 'Neste computador'
    Picture $window 'setup-change'
    Write-Host 'ok: the first page has its button, and the other what may be changed'

    $taken = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Any, 443)
    $taken.Start()
    $already = @(Terminals)
    Press $window 'Em um servidor sem tela'
    Press $window 'Instalar'
    $window = Failure $log $already
    $all = [Windows.Automation.Condition]::TrueCondition
    $said = @($window.FindAll([Windows.Automation.TreeScope]::Descendants, $all) |
            ForEach-Object { $_.Current.Name }) -join ' | '
    Check ($said -match 'Outro programa') "it says why it stopped: $said"
    Check ((Get-Content $log -Raw) -notmatch 'once=') 'the log has no way in'
    Picture $window 'setup-failed'

    Remove-Item $log
    Press $window 'Tentar novamente'
    $window = Failure $log $already
    Write-Host 'ok: tried again, with no window of a terminal'

    Press $window 'Fechar'
    $left = Get-Process 'anarchy-bot-setup*' -ErrorAction SilentlyContinue
    if ($left) { $null = $left | Wait-Process -Timeout 30 -ErrorAction SilentlyContinue }
    Check (-not (Get-Process 'anarchy-bot-setup*' -ErrorAction SilentlyContinue)) 'closed by its button'
    Check (-not (Get-Service anarchy-bot -ErrorAction SilentlyContinue)) 'no service was left'
    Check (-not (Test-Path "$env:ProgramFiles\anarchy-bot\install.env")) 'nor a server half installed'
} finally {
    if ($taken) { $taken.Stop() }
    Get-Process 'anarchy-bot-setup*' -ErrorAction SilentlyContinue | Stop-Process -Force
}
