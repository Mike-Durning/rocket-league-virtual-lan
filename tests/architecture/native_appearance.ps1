param(
    [Parameter(Mandatory)] [long] $Window,
    [Parameter(Mandatory)] [int] $GraphicsPid,
    [Parameter(Mandatory)] [string] $Title,
    [Parameter(Mandatory)] [ValidateSet('read', 'light', 'dark', 'reset', 'move-first-down')] [string] $Action,
    [Parameter(Mandatory)] [ValidateSet('running', 'stopped', 'either')] [string] $Engine,
    [Parameter(Mandatory)] [string] $ResultFile
)
$ErrorActionPreference = 'Stop'
try {
    Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
    $root = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr] $Window)
    if ($root.Current.ProcessId -ne $GraphicsPid -or $root.Current.Name -ne $Title) {
        throw 'Fixture window ownership changed'
    }
    $descendants = [System.Windows.Automation.TreeScope]::Descendants
    $invoke = [System.Windows.Automation.InvokePattern]::Pattern
    $toggle = [System.Windows.Automation.TogglePattern]::Pattern
    $disclosure = [System.Windows.Automation.ExpandCollapsePattern]::Pattern

    function Find-Control([string] $Name) {
        $matchName = [System.Windows.Automation.PropertyCondition]::new(
            [System.Windows.Automation.AutomationElement]::NameProperty, $Name)
        foreach ($item in $root.FindAll($descendants, $matchName)) {
            $patterns = $item.GetSupportedPatterns()
            if ($patterns -contains $invoke -or $patterns -contains $toggle -or $patterns -contains $disclosure) { return $item }
        }
    }
    function Wait-Control([string] $Name) {
        $watch = [Diagnostics.Stopwatch]::StartNew()
        do {
            $item = Find-Control $Name
            if ($null -ne $item) { return $item }
            Start-Sleep -Milliseconds 80
        } until ($watch.ElapsedMilliseconds -gt 4500)
        throw "Missing accessible control '$Name' in the fixture window"
    }
    function Select-Control($Item) {
        $pattern = $null
        if ($Item.TryGetCurrentPattern($invoke, [ref] $pattern)) { $pattern.Invoke() }
        elseif ($Item.TryGetCurrentPattern($disclosure, [ref] $pattern)) { $pattern.Expand() }
        else { $Item.GetCurrentPattern($toggle).Toggle() }
    }
    function Read-Navigation {
        $keys = @{
            'Play together' = 'play'; 'Map library' = 'maps'; 'Community rooms' = 'rooms'
            'Friends' = 'friends'; 'Settings & repair' = 'settings'
        }
        $selector = [System.Windows.Automation.PropertyCondition]::new(
            [System.Windows.Automation.AutomationElement]::IsTogglePatternAvailableProperty, $true)
        $watchRows = [Diagnostics.Stopwatch]::StartNew()
        do {
            $rows = @(foreach ($item in $root.FindAll($descendants, $selector)) {
                $name = $item.Current.Name
                $bounds = $item.Current.BoundingRectangle
                if ($keys.ContainsKey($name) -and $bounds.Width -gt 0 -and $bounds.Height -gt 0) {
                    [pscustomobject]@{ top = $bounds.Top; key = $keys[$name] }
                }
            })
            if (@($rows.key | Sort-Object -Unique).Count -eq 5 -and $rows.Count -eq 5 -and
                @($rows.top | Sort-Object -Unique).Count -eq 5) { return ($rows | Sort-Object top).key }
            Start-Sleep -Milliseconds 80
        } until ($watchRows.ElapsedMilliseconds -gt 4500)
        throw "Could not resolve five distinct sidebar toggle rows: $($rows | ConvertTo-Json -Compress)"
    }
    if ($null -eq (Find-Control 'Light')) {
        Select-Control (Wait-Control 'Settings & repair')
    }
    $null = Wait-Control 'Light'
    if ($Action -eq 'light' -or $Action -eq 'dark') {
        $expected = [Globalization.CultureInfo]::InvariantCulture.TextInfo.ToTitleCase($Action)
        Select-Control (Wait-Control $expected)
    } elseif ($Action -eq 'reset') {
        Select-Control (Wait-Control 'Reset window size and position')
    } elseif ($Action -eq 'move-first-down') {
        $before = @(Read-Navigation)
        if ($null -eq (Find-Control 'Move down')) { Select-Control (Wait-Control 'Page order') }
        Select-Control (Wait-Control 'Move down')
        $watchOrder = [Diagnostics.Stopwatch]::StartNew()
        do {
            $navigation = @(Read-Navigation)
            if ($navigation[0] -eq $before[1] -and $navigation[1] -eq $before[0]) { break }
            Start-Sleep -Milliseconds 80
        } until ($watchOrder.ElapsedMilliseconds -gt 4500)
        if ($navigation[0] -ne $before[1] -or $navigation[1] -ne $before[0]) { throw 'First page did not move down' }
        (Wait-Control 'Page order').GetCurrentPattern($disclosure).Collapse()
        $watchOrder.Restart()
        do {
            $orderPanel = (Wait-Control 'Page order').GetCurrentPattern($disclosure)
            if ($orderPanel.Current.ExpandCollapseState -eq 'Collapsed' -and $null -eq (Find-Control 'Move down')) { break }
            Start-Sleep -Milliseconds 80
        } until ($watchOrder.ElapsedMilliseconds -gt 4500)
        if ($orderPanel.Current.ExpandCollapseState -ne 'Collapsed' -or $null -ne (Find-Control 'Move down')) {
            throw 'Page order did not collapse'
        }
    }
    $watch = [Diagnostics.Stopwatch]::StartNew()
    do {
        $selected = @(foreach ($label in @('Light','Dark','System')) {
            $item = Wait-Control $label
            if ($item.GetCurrentPattern($toggle).Current.ToggleState -eq 'On') { $label.ToLowerInvariant() }
        })
        if ($selected.Count -eq 1 -and ($Action -notin @('light','dark') -or $selected[0] -eq $Action)) { break }
        Start-Sleep -Milliseconds 80
    } until ($watch.ElapsedMilliseconds -gt 4500)
    if ($selected.Count -ne 1 -or ($Action -in @('light','dark') -and $selected[0] -ne $Action)) {
        throw 'The native theme controls did not reflect the requested state'
    }
    $watch.Restart()
    do {
        $connected = $null -eq (Find-Control 'Start engine')
        if ($Engine -eq 'either' -or $connected -eq ($Engine -eq 'running')) { break }
        Start-Sleep -Milliseconds 80
    } until ($watch.ElapsedMilliseconds -gt 5000)
    if ($Engine -ne 'either' -and $connected -ne ($Engine -eq 'running')) {
        throw "Native connection control did not report engine $Engine"
    }
    $result = @{ theme = $selected[0]; graphics_pid = $GraphicsPid; connected = $connected; navigation = @(Read-Navigation) }
} catch {
    $result = @{ error = $_.Exception.Message }
}
[IO.File]::WriteAllText($ResultFile, ($result | ConvertTo-Json -Compress))
if ($result.ContainsKey('error')) { exit 1 }
