param(
    [Parameter(Mandatory)] [long] $Window,
    [Parameter(Mandatory)] [int] $GraphicsPid,
    [Parameter(Mandatory)] [string] $Title,
    [Parameter(Mandatory)] [string] $PipeName
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
$names = @{ play = 'Play together'; maps = 'Map library' }
$headings = @{ play = 'Play custom maps together'; maps = 'Map library' }
$root = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr] $Window)
$scope = [System.Windows.Automation.TreeScope]::Descendants
$controls = @{}
$tabs = @{}

function Find-Named($Name) {
    $property = [System.Windows.Automation.AutomationElement]::NameProperty
    $root.FindAll($scope, [System.Windows.Automation.PropertyCondition]::new($property, $Name))
}

function Select-Page($Page, $Measure) {
    if ($Measure) {
        $pattern = $controls[$Page]
        $start = [Diagnostics.Stopwatch]::GetTimestamp()
        $pattern.Toggle()
        $returned = [Diagnostics.Stopwatch]::GetTimestamp()
        return @{ start = $start; returned = $returned; frequency = [Diagnostics.Stopwatch]::Frequency }
    }
    if ($root.Current.ProcessId -ne $GraphicsPid -or $root.Current.Name -ne $Title) {
        throw 'Fixture window ownership changed'
    }
    $pattern = $null
    foreach ($item in (Find-Named $names[$Page])) {
        if ($item.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref] $pattern)) {
            $button = $item.Current.BoundingRectangle
            break
        }
    }
    if ($null -eq $pattern) { throw "Missing native tab for $Page" }
    $controls[$Page] = $pattern
    $tabs[$Page] = $item
    if ($pattern.Current.ToggleState -eq 'Off') {
        $pattern.Toggle()
    }
    $watch = [Diagnostics.Stopwatch]::StartNew()
    do {
        foreach ($label in (Find-Named $headings[$Page])) {
            $r = $label.Current.BoundingRectangle
            if ($r.Left -gt $button.Right -and $r.Width -gt 0 -and $r.Height -gt 0) {
                return @{ label = $headings[$Page]; tab_y = $button.Top
                          heading = @($r.Left, $r.Top, $r.Right, $r.Bottom) }
            }
        }
        Start-Sleep -Milliseconds 40
    } while ($watch.ElapsedMilliseconds -lt 6000)
    throw "Missing rendered main heading for $Page"
}

$pipe = [IO.Pipes.NamedPipeServerStream]::new($PipeName, [IO.Pipes.PipeDirection]::InOut)
try {
    $pipe.WaitForConnection()
    $reader = [IO.StreamReader]::new($pipe)
    $writer = [IO.StreamWriter]::new($pipe, [Text.UTF8Encoding]::new($false))
    $writer.AutoFlush = $true
    while ($null -ne ($line = $reader.ReadLine())) {
        if ($line -eq 'exit') { break }
        try {
            if ($line -notmatch '^(bounds|select|focus|await-focus) (play|maps)$') { throw 'Unknown fixture command' }
            if ($Matches[1] -in @('focus', 'await-focus')) {
                $tab = $tabs[$Matches[2]]
                if ($Matches[1] -eq 'focus') { $tab.SetFocus() }
                $watch = [Diagnostics.Stopwatch]::StartNew()
                while (!$tab.Current.HasKeyboardFocus -and $watch.ElapsedMilliseconds -lt 2000) {
                    Start-Sleep -Milliseconds 10
                }
                $result = @{ focus = $tab.Current.HasKeyboardFocus }
            } else {
                $result = Select-Page $Matches[2] ($Matches[1] -eq 'select')
            }
        } catch {
            $result = @{ error = $_.Exception.Message }
        }
        $writer.WriteLine(($result | ConvertTo-Json -Compress))
    }
} finally { $pipe.Dispose() }
