param(
    [Parameter(Mandatory)] [string] $Bin,
    [Parameter(Mandatory)] [string] $Profile,
    [Parameter(Mandatory)] [string] $JobId
)
$ErrorActionPreference = 'Stop'
$binRoot = (Resolve-Path -LiteralPath $Bin).Path
$profileRoot = (Resolve-Path -LiteralPath $Profile).Path
$title = 'RL LAN Companion — ' + (Split-Path -Leaf $profileRoot)

# A WGPU process can own several top-level windows. Find the painted window by
# both its process and its title, including when it is minimized.
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class CompanionWindowObservation {
    delegate bool Enumerate(IntPtr hwnd, IntPtr context);
    [DllImport("user32.dll")] static extern bool EnumWindows(Enumerate visit, IntPtr context);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder title, int length);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint process);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Rect bounds);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out Rect bounds);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr h, uint flags);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern bool GetMonitorInfo(IntPtr h, ref Info info);
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] struct Info { public uint Size; public Rect Monitor, Work; public uint Flags; }
    public static IntPtr Find(uint pid, string title) {
        IntPtr match = IntPtr.Zero;
        EnumWindows(delegate(IntPtr h, IntPtr unused) {
            uint owner;
            GetWindowThreadProcessId(h, out owner);
            if (owner != pid) return true;
            var caption = new StringBuilder(256);
            GetWindowText(h, caption, caption.Capacity);
            if (caption.ToString() != title) return true;
            match = h;
            return false;
        }, IntPtr.Zero);
        return match;
    }
    public static Rect Outer(IntPtr h) { Rect r; GetWindowRect(h, out r); return r; }
    public static Rect Client(IntPtr h) { Rect r; GetClientRect(h, out r); return r; }
    public static Rect Work(IntPtr h) {
        var info = new Info { Size = (uint)Marshal.SizeOf(typeof(Info)) };
        if (!GetMonitorInfo(MonitorFromWindow(h, 2), ref info)) throw new InvalidOperationException("Monitor not available");
        return info.Work;
    }
}
'@

$rows = foreach ($p in Get-CimInstance Win32_Process -Filter "Name = 'rl-engine.exe' OR Name = 'rl-desktop.exe'") {
    if (-not $p.ExecutablePath -or (Split-Path $p.ExecutablePath) -ne $binRoot -or
        -not $p.CommandLine.Contains($profileRoot)) { continue }
    $process = Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue
    if (-not $process) { continue }
    $role = if ($p.Name -eq 'rl-engine.exe') { 'engine' } elseif ($p.CommandLine -match '--window') { 'graphics' } else { 'shell' }
    $handle = [CompanionWindowObservation]::Find($p.ProcessId, $title)
    $window = if ($handle -ne [IntPtr]::Zero) {
        [ordered]@{ handle = $handle.ToInt64(); title = $title; minimized = [CompanionWindowObservation]::IsIconic($handle)
            maximized = [CompanionWindowObservation]::IsZoomed($handle); outer = [CompanionWindowObservation]::Outer($handle)
            client = [CompanionWindowObservation]::Client($handle); work_area = [CompanionWindowObservation]::Work($handle) }
    }
    [ordered]@{ role = $role; pid = $p.ProcessId; working_set_bytes = $process.WorkingSet64
        private_bytes = $process.PrivateMemorySize64; window = $window }
}
$cli = Join-Path $binRoot 'rl-cli.exe'
$status = & $cli --profile $profileRoot status | ConvertFrom-Json
$job = if ($status.running) { & $cli --profile $profileRoot get_job (@{id=$JobId} | ConvertTo-Json -Compress) | ConvertFrom-Json }
[ordered]@{ observed_utc = [datetime]::UtcNow.ToString('o'); processes = @($rows); running = $status.running
    job = $job.id; state = $job.state; draft = $job.result.draft_id } | ConvertTo-Json -Depth 6
