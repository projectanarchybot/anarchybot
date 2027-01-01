# Opens the setup of Windows as a person sees it, goes to "Alterar opções" and pictures both pages,
# which an installation with no window never shows. Nothing is installed.
# `windows-setup-look.ps1 -Setup <setup> -Into <folder of the pictures>`
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Into)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing

Add-Type -Namespace Win32 -Name Screen -MemberDefinition @'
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
} finally {
    Get-Process 'anarchy-bot-setup*' -ErrorAction SilentlyContinue | Stop-Process -Force
}
