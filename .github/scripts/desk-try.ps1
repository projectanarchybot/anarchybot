# The window of the program and the icon by the clock, as a person of Windows has them: opens it,
# opens it again, measures the icon at rest and stops it all. Takes pictures of the screen.
param([Parameter(Mandatory)][string]$Program, [Parameter(Mandatory)][string]$Web, [Parameter(Mandatory)][string]$Pictures)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes

$data = "$env:RUNNER_TEMP\desk data"
$options = @('--data', $data, '--web', $Web, '--project', "$env:RUNNER_TEMP\desk project")
New-Item -ItemType Directory -Force $Pictures, "$env:RUNNER_TEMP\desk project" | Out-Null

function Check([bool]$good, [string]$what) {
    if (-not $good) { Picture 'failed'; throw "not so: $what" }
    Write-Host "ok: $what"
}

function Picture([string]$name) {
    $screen = [System.Windows.Forms.SystemInformation]::VirtualScreen
    $image = New-Object System.Drawing.Bitmap $screen.Width, $screen.Height
    $drawing = [System.Drawing.Graphics]::FromImage($image)
    $drawing.CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
    $image.Save("$Pictures\$name.png")
}

# One alone comes out of a function without its list, and has no count: `@( )` where it is used.
function Running([string]$pattern) {
    @(Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -like $pattern })
}
function Companions { Running '*anarchy-bot*.exe* icon *' }
# The browsers of the window, and not the processes each one starts.
function Browsers { @(Running "*--user-data-dir=$data\window*" | Where-Object { $_.CommandLine -notlike '*--type=*' }) }
function Windows {
    @(Browsers | ForEach-Object { Get-Process -Id $_.ProcessId } | Where-Object { $_.MainWindowHandle -ne 0 })
}

function Wait([scriptblock]$ask, [string]$what) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (-not (& $ask)) {
        if ($clock.Elapsed.TotalSeconds -gt 60) { Check $false $what }
        Start-Sleep -Milliseconds 100
    }
}

# Waits for the program alone, and hands it nothing of this shell: what it leaves running would
# otherwise keep this waiting for its output.
function Ran([string[]]$words) {
    $quoted = $words | ForEach-Object { "`"$_`"" }
    $process = Start-Process $Program -ArgumentList $quoted -WindowStyle Hidden -PassThru
    $null = $process.Handle
    if (-not $process.WaitForExit(120000)) { Check $false "$words ended" }
    $process.ExitCode
}

function Opened {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    Check ((Ran (@('open') + $options)) -eq 0) 'open ended well'
    Wait { @(Windows).Count -gt 0 } 'a window'
    $clock.ElapsedMilliseconds
}

try {
    Write-Host "cold, from the start of the server to the window: $(Opened) ms"
    Wait { @(Browsers).Count -eq 1 } 'one browser'
    Wait { @(Companions).Count -eq 1 } 'the program of the icon'
    Start-Sleep 5
    Picture 'windows-first'
    $first = @(Windows)[0].Id

    Check ((Ran (@('open') + $options)) -eq 0) 'open again ended well'
    Start-Sleep 2
    Check (@(Browsers).Count -eq 1 -and @(Windows)[0].Id -eq $first) 'the same window came back'

    $null = @(Windows)[0].CloseMainWindow()
    Wait { @(Browsers).Count -eq 0 } 'the window closed, and its browser'
    & $Program health
    Check ($LASTEXITCODE -eq 0) 'closing the window did not stop the bots'
    Check (@(Companions).Count -eq 1) 'the icon stays'

    Write-Host "from the touch to the window, with the server up: $(Opened) ms"
    $null = @(Windows)[0].CloseMainWindow()
    Wait { @(Browsers).Count -eq 0 } 'the window closed again'

    $icon = Get-Process -Id (@(Companions)[0].ProcessId)
    Start-Sleep 5
    $icon.Refresh()
    $before = $icon.TotalProcessorTime.TotalMilliseconds
    Start-Sleep 60
    $icon.Refresh()
    $spent = $icon.TotalProcessorTime.TotalMilliseconds - $before
    Write-Host "the icon at rest: private $([int]($icon.PrivateMemorySize64 / 1KB)) kB, working set $([int]($icon.WorkingSet64 / 1KB)) kB"
    Write-Host "in 60 s at rest: $spent ms of processor"
    Check ($spent -le 100) 'the icon at rest takes no processor'

    # The menu, for a picture: where Windows puts the icon is its own affair, so this may not find it.
    try {
        $root = [System.Windows.Automation.AutomationElement]::RootElement
        $all = [System.Windows.Automation.Condition]::TrueCondition
        $buttons = { $root.FindAll('Descendants', $all) | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Button' } }
        $hidden = & $buttons | Where-Object { $_.Current.Name -like '*Hidden Icons*' } | Select-Object -First 1
        if ($hidden) {
            $hidden.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
            Start-Sleep 2
        }
        $ours = & $buttons | Where-Object { $_.Current.Name -match '^(On|Ligado|Encendido)' } | Select-Object -First 1
        if ($ours) {
            $at = $ours.Current.BoundingRectangle
            [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ([int]($at.X + $at.Width / 2)), ([int]($at.Y + $at.Height / 2))
            Add-Type -Namespace Win32 -Name Mouse -MemberDefinition '[DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, uint data, System.UIntPtr extra);'
            [Win32.Mouse]::mouse_event(0x8, 0, 0, 0, [UIntPtr]::Zero)
            [Win32.Mouse]::mouse_event(0x10, 0, 0, 0, [UIntPtr]::Zero)
            Start-Sleep 2
            Picture 'windows-menu'
            [System.Windows.Forms.SendKeys]::SendWait('{ESC}')
        } else {
            Write-Host 'the icon was not found on the taskbar, so there is no picture of its menu'
            Picture 'windows-taskbar'
        }
    } catch {
        Write-Host "no picture of the menu: $_"
    }

    Check ((Ran (@('stop') + $options)) -eq 0) 'stop ended well'
    Check (@(Companions).Count -eq 0 -and @(Browsers).Count -eq 0) 'stop left nothing running'
} finally {
    $null = Ran @('stop', '--data', $data)
    foreach ($log in 'server.log', 'desk.log') {
        if (Test-Path "$data\$log") { Write-Host "--- $log"; Get-Content "$data\$log" -Tail 60 }
    }
}
