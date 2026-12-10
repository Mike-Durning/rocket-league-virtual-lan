param(
    [Parameter(Mandatory)] [int] $ShellPid,
    [Parameter(Mandatory)] [string] $ExpectedLabel,
    [string] $ButtonId = '',
    [ValidateSet('Read','Open','Exit')] [string] $Action = 'Read'
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes,WindowsBase
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class TrayProbe {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int left, top, right, bottom; }
    [StructLayout(LayoutKind.Sequential)] public struct Point { public int x, y; }
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(
        IntPtr parent, IntPtr after, string windowClass, string title);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out int owner);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr hwnd, uint message, UIntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern IntPtr SendMessageTimeoutW(IntPtr hwnd, uint message, UIntPtr w, IntPtr l,
        uint flags, uint milliseconds, out IntPtr result);
    [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr menu);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetMenuString(IntPtr menu, uint item,
        StringBuilder label, int max, uint flags);
    [DllImport("user32.dll")] static extern bool GetMenuItemRect(IntPtr owner, IntPtr menu, uint item, out Rect rect);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out Point point);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point point);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr hwnd, uint flags);
    public static IntPtr SurfaceAt(int x, int y) {
        return GetAncestor(WindowFromPoint(new Point {x=x, y=y}), 2);
    }
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
    public static IntPtr OwnedWindow(int pid, string windowClass) {
        IntPtr hwnd = IntPtr.Zero;
        while ((hwnd = FindWindowEx(IntPtr.Zero, hwnd, windowClass, null)) != IntPtr.Zero) {
            int owner; GetWindowThreadProcessId(hwnd, out owner);
            if (owner == pid) return hwnd;
        }
        return IntPtr.Zero;
    }
    public static void CancelMenu(int pid) {
        IntPtr owner = OwnedWindow(pid, "tray_icon_app");
        if (owner != IntPtr.Zero && OwnedWindow(pid, "#32768") != IntPtr.Zero)
            PostMessage(owner, 0x001f, UIntPtr.Zero, IntPtr.Zero);
    }
    public static string SelectMenuItem(int pid, string requested) {
        IntPtr popup = OwnedWindow(pid, "#32768"), menu;
        // MN_GETHMENU retrieves the displayed native popup. Click its labelled item on screen.
        if (popup == IntPtr.Zero || SendMessageTimeoutW(popup, 0x01e1, UIntPtr.Zero, IntPtr.Zero,
            2, 500, out menu) == IntPtr.Zero || menu == IntPtr.Zero) return null;
        for (uint i = 0; i < GetMenuItemCount(menu); i++) {
            var text = new StringBuilder(128);
            GetMenuString(menu, i, text, text.Capacity, 0x400); // MF_BYPOSITION
            if (text.ToString().Replace("&", "") != requested) continue;
            Rect r;
            if (!GetMenuItemRect(IntPtr.Zero, menu, i, out r)) return null;
            int x = (r.left + r.right) / 2, y = (r.top + r.bottom) / 2;
            if (SurfaceAt(x, y) != popup || !SetCursorPos(x, y) || SurfaceAt(x, y) != popup) return null;
            mouse_event(2, 0, 0, 0, UIntPtr.Zero);
            mouse_event(4, 0, 0, 0, UIntPtr.Zero);
            return text.ToString();
        }
        return null;
    }
}
'@
$null = [TrayProbe]::SetThreadDpiAwarenessContext([IntPtr](-4))
$root = [System.Windows.Automation.AutomationElement]::RootElement
$element = [System.Windows.Automation.AutomationElement]
$scope = [System.Windows.Automation.TreeScope]
$invoke = [System.Windows.Automation.InvokePattern]::Pattern

function By-Property($Property, $Value) {
    [System.Windows.Automation.PropertyCondition]::new($Property, $Value)
}
$bar = $root.FindFirst($scope::Children, (By-Property $element::ClassNameProperty 'Shell_TrayWnd'))
if (-not $bar) { throw 'Explorer taskbar not found' }
$explorer = $bar.Current.ProcessId
$openedOverflow = $false
$labelPattern = '^(?:RL LAN Companion\s+)?' + [regex]::Escape($ExpectedLabel) + '$'
$button = $null
$watch = [Diagnostics.Stopwatch]::StartNew()
do {
    $overflow = $root.FindFirst($scope::Children, (By-Property $element::ClassNameProperty 'TopLevelWindowForOverflowXamlIsland'))
    $found = @(foreach ($surface in @($bar, $overflow)) {
        if ($surface -and $surface.Current.ProcessId -eq $explorer) {
            foreach ($node in $surface.FindAll($scope::Descendants, (By-Property $element::AutomationIdProperty 'NotifyItemIcon'))) {
                if ($node.Current.Name -match $labelPattern -and -not $node.Current.IsOffscreen -and
                    (-not $ButtonId -or ($node.GetRuntimeId() -join '.') -eq $ButtonId)) {
                    [pscustomobject]@{button=$node; surface=$surface.Current.NativeWindowHandle}
                }
            }
        }
    })
    if ($found.Count -eq 1) {
        $button = $found[0].button
        $surfaceHandle = [IntPtr]$found[0].surface
        break
    }
    if ($found.Count -gt 1) { throw 'More than one Explorer icon matched the fixture' }
    if (-not $overflow -and -not $openedOverflow) {
        $chevron = $bar.FindFirst($scope::Descendants, (By-Property $element::NameProperty 'Show Hidden Icons'))
        if ($chevron) { $chevron.GetCurrentPattern($invoke).Invoke(); $openedOverflow = $true }
    }
    Start-Sleep -Milliseconds 100
} while ($watch.Elapsed.TotalSeconds -lt 8)
if (-not $button -or $button.Current.Name -notmatch $labelPattern -or $button.Current.ProcessId -ne $explorer) {
    $visibleLabels = @(foreach ($surface in @($bar,$overflow)) {
        if ($surface) {
            $surface.FindAll($scope::Descendants, (By-Property $element::AutomationIdProperty 'NotifyItemIcon')) |
                ForEach-Object { if ($_.Current.Name -like '*RL LAN*') { $_.Current.Name } }
        }
    })
    throw "Expected '$ExpectedLabel' in Explorer. Companion labels: [$($visibleLabels -join ', ')]. Opened overflow: $openedOverflow."
}
$rect = $button.Current.BoundingRectangle
$x, $y = [int]($rect.Left + $rect.Width / 2), [int]($rect.Top + $rect.Height / 2)
$id = $button.GetRuntimeId() -join '.'
if ([TrayProbe]::SurfaceAt($x, $y) -ne $surfaceHandle) { throw 'The Explorer icon is obscured' }
$observed = @{label=$button.Current.Name; explorer_pid=$explorer; shell_pid=$ShellPid; button_id=$id
              bounds=@([int]$rect.Left,[int]$rect.Top,[int]$rect.Right,[int]$rect.Bottom); opened_overflow=$openedOverflow}
if ($Action -ne 'Read') {
    $cursor = [TrayProbe+Point]::new()
    if (-not [TrayProbe]::GetCursorPos([ref]$cursor)) { throw 'Cursor position unavailable' }
    $selected = $false
    try {
        if (-not [TrayProbe]::SetCursorPos($x, $y)) { throw 'Could not point at the fixture icon' }
        if ([TrayProbe]::SurfaceAt($x, $y) -ne $surfaceHandle -or $button.Current.Name -notmatch $labelPattern -or
            -not $button.Current.BoundingRectangle.Contains([System.Windows.Point]::new($x,$y))) {
            throw 'Fixture icon moved before the context menu request'
        }
        [TrayProbe]::mouse_event(8, 0, 0, 0, [UIntPtr]::Zero)
        [TrayProbe]::mouse_event(16, 0, 0, 0, [UIntPtr]::Zero)
        $menuLabel = "$Action companion"
        $watch.Restart()
        do {
            $item = [TrayProbe]::SelectMenuItem($ShellPid, $menuLabel)
            if ($item) { break }
            Start-Sleep -Milliseconds 80
        } while ($watch.Elapsed.TotalSeconds -lt 7)
        if (-not $item) { throw "Could not select the displayed fixture menu item '$menuLabel'" }
        $observed.menu_item = $item
        $selected = $true
    } finally {
        if (-not $selected) { [TrayProbe]::CancelMenu($ShellPid) }
        $null = [TrayProbe]::SetCursorPos($cursor.x, $cursor.y)
    }
}
$observed | ConvertTo-Json -Compress
