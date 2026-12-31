# Opens the setup of Windows as a person sees it, goes to "Mudar algo" and pictures both pages,
# which an installation with no window never shows. Nothing is installed.
# `windows-setup-look.ps1 -Setup <setup> -Into <folder of the pictures>`
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Into)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing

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

function Picture($window, [string]$name) {
    # Time to draw what was just shown.
    Start-Sleep -Seconds 1
    $at = $window.Current.BoundingRectangle
    $picture = New-Object Drawing.Bitmap ([int]$at.Width), ([int]$at.Height)
    $drawing = [Drawing.Graphics]::FromImage($picture)
    $drawing.CopyFromScreen([int]$at.X, [int]$at.Y, 0, 0, $picture.Size)
    $picture.Save("$Into\$name.png")
    $drawing.Dispose()
    $picture.Dispose()
}

$null = Start-Process $Setup -ArgumentList '/LANG=pt'
try {
    $window = Shown 'Mudar algo'
    $window.SetFocus()
    Picture $window 'setup-first'
    $change = Named $window 'Mudar algo'
    $change.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    $null = Shown 'Neste computador'
    Picture $window 'setup-change'
    Write-Host 'ok: the first page has its button, and the other what may be changed'
} finally {
    Get-Process 'anarchy-bot-setup*' -ErrorAction SilentlyContinue | Stop-Process -Force
}
