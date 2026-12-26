# Opens the setup of Windows as a person sees it, goes to "Mudar algo" and pictures both pages,
# which an installation with no window never shows. Nothing is installed.
# `windows-setup-look.ps1 -Setup <setup> -Into <folder of the pictures>`
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Into)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing

$null = New-Item -ItemType Directory -Force $Into

function Named($within, [string]$name, [string]$scope) {
    $by = New-Object Windows.Automation.PropertyCondition(
        [Windows.Automation.AutomationElement]::NameProperty, $name)
    for ($i = 0; $i -lt 100; $i++) {
        $found = $within.FindFirst([Windows.Automation.TreeScope]$scope, $by)
        if ($found) { return $found }
        Start-Sleep -Milliseconds 200
    }
    throw "not on the screen: $name"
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
    $window = Named ([Windows.Automation.AutomationElement]::RootElement) 'anarchy-bot - Instalador' 'Children'
    $window.SetFocus()
    $change = Named $window 'Mudar algo' 'Descendants'
    Picture $window 'setup-first'
    $change.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    $null = Named $window 'Neste computador' 'Descendants'
    Picture $window 'setup-change'
    Write-Host 'ok: the first page has its button, and the other what may be changed'
} finally {
    Get-Process 'anarchy-bot-setup*' -ErrorAction SilentlyContinue | Stop-Process -Force
}
