param(
    [Parameter(Mandatory)][string]$Msi,
    [switch]$RegisterFixture,
    [switch]$ProductionIdentity,
    [string]$ExpectedVersion
)
$ErrorActionPreference = 'Stop'
$package = (Resolve-Path -LiteralPath $Msi).Path
$installer = New-Object -ComObject WindowsInstaller.Installer
$db = $installer.OpenDatabase($package, 0)
function Read-Column([string]$Sql) {
    $view = $db.OpenView($Sql)
    try {
        $null = $view.Execute()
        while ($row = $view.Fetch()) { $row.StringData(1) }
    } finally { $null = $view.Close() }
}
# Single-quoted SQL retains the Windows Installer identifier delimiters.
$properties = @{}
$view = $db.OpenView('SELECT `Property`, `Value` FROM `Property`')
$null = $view.Execute()
while ($row = $view.Fetch()) { $properties[$row.StringData(1)] = $row.StringData(2) }
$null = $view.Close()
$architecture = $db.SummaryInformation(0).Property(7)
if ($architecture -notlike 'x64;*') { throw "Unexpected MSI architecture $architecture" }
if ($ExpectedVersion -and $properties['ProductVersion'] -ne $ExpectedVersion) { throw 'Unexpected MSI version' }
if ($properties['ALLUSERS'] -eq '1' -or ($properties['ALLUSERS'] -eq '2' -and $properties['MSIINSTALLPERUSER'] -ne '1')) { throw 'Expected a current-user package' }
$family = $properties['UpgradeCode']
if ($ProductionIdentity -and ($family -ne '{02B7BEB7-E6E5-4C9F-90DF-731005243B1B}' -or
    $properties['ProductName'] -ne 'RL LAN Companion')) { throw 'Unexpected production MSI identity' }
if (!$family -or !(Read-Column 'SELECT `UpgradeCode` FROM `Upgrade`' | Where-Object { $_ -eq $family })) {
    throw 'The package is missing its upgrade family rule'
}
$files = @(Read-Column 'SELECT `FileName` FROM `File`' | ForEach-Object { ($_ -split '\|')[-1] })
foreach ($exe in 'rl-desktop.exe','rl-engine.exe','rl-launcher.exe','rl-cli.exe','rl-broker.exe','rl-setup.exe') {
    if ($files -notcontains $exe) { throw "Missing $exe" }
}
$tables = @(Read-Column 'SELECT `Name` FROM `_Tables`')
if ($tables | Where-Object { $_ -in 'ServiceInstall','ServiceControl','MsiDriverPackages' }) {
    throw 'Unexpected service or driver installation in current-user installer'
}
if ($tables -contains 'CustomAction') {
    $actions = $db.OpenView('SELECT `Action`, `Type`, `Source`, `Target` FROM `CustomAction`')
    try {
        $null = $actions.Execute()
        while ($row = $actions.Fetch()) {
            if ($row.StringData(1) -ne 'SetARPINSTALLLOCATION' -or $row.IntegerData(2) -ne 51 -or
                $row.StringData(3) -ne 'ARPINSTALLLOCATION' -or $row.StringData(4) -ne '[INSTALLFOLDER]') {
                throw 'Unexpected program or custom action in current-user installer'
            }
        }
    } finally { $null = $actions.Close() }
}
Write-Output 'PASS Windows x64 current-user MSI version, upgrade family, client components and passive action tables'
if (-not $RegisterFixture) { return }
$family = '{71513EBD-365A-4E97-9DB3-A5F08C19DAA7}'
if ($properties['UpgradeCode'] -ne $family -or $properties['ProductName'] -ne 'RL LAN Companion Qualification') {
    throw 'Registration tests only accept the isolated qualification product'
}
if (@($installer.RelatedProducts($family)).Count -or (Test-Path 'HKCU:\Software\Classes\rllan-qualification') -or
    (Test-Path 'HKCU:\Software\RLLanCompanionQualification') -or (Test-Path ([IO.Path]::Combine([Environment]::GetFolderPath('Programs'),'RL LAN Companion Qualification.lnk')))) {
    throw 'A prior qualification installation or registration exists'
}
$product = $properties['ProductCode']
Add-Type -TypeDefinition @'
using System.Runtime.InteropServices;
using System.Text;
public static class QualifiedProduct {
    [DllImport("msi.dll", CharSet=CharSet.Unicode, ExactSpelling=true)]
    public static extern uint MsiGetProductInfoExW(string product, string sid, uint context,
        string property, StringBuilder value, ref uint chars);
}
'@
$testFolder = Join-Path ([IO.Path]::GetTempPath()) ('rl-msi-qual-' + [Guid]::NewGuid())
$destination = Join-Path $testFolder 'Client'
$null = New-Item -ItemType Directory -Path $testFolder
$msiexec = Join-Path $env:SystemRoot 'System32\msiexec.exe'
try {
    $log = Join-Path $testFolder 'install.log'
    $install = Start-Process $msiexec -ArgumentList @('/i',('"' + $package + '"'),'/qn','/norestart',('INSTALLFOLDER="' + $destination + '"'),'/l*v',('"' + $log + '"')) -WindowStyle Hidden -Wait -PassThru
    if ($install.ExitCode -ne 0) { throw "Fixture registration failed ($($install.ExitCode)). See $log" }
    # Use the exact Windows Installer call and current-user unmanaged context used by the runtime.
    $location = New-Object Text.StringBuilder 32768
    [uint32]$length = $location.Capacity
    $result = [QualifiedProduct]::MsiGetProductInfoExW($product, [NullString]::Value, 2, 'InstallLocation', $location, [ref]$length)
    if ($result -ne 0) { throw "Windows Installer current-user registration lookup failed ($result)" }
    $registered = $location.ToString()
    if ([IO.Path]::GetFullPath($registered).TrimEnd('\') -ne [IO.Path]::GetFullPath($destination)) { throw 'Registered client directory differs from the selected test folder' }
    $path = Join-Path $registered 'rl-cli.exe'
    $list = & $path list | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0 -or $list -notcontains 'stage_import') { throw 'Registered CLI did not expose the shared API' }
    $invitation = Get-Item -LiteralPath 'HKCU:\Software\Classes\rllan-qualification\shell\open\command'
    $launcher = Join-Path $registered 'rl-launcher.exe'
    if ($invitation.GetValue('') -ne ('"' + $launcher + '" --invite "%1"')) { throw 'Invitation points to a different launcher' }
    $shortcut = [IO.Path]::Combine([Environment]::GetFolderPath('Programs'),'RL LAN Companion Qualification.lnk')
    if ((New-Object -ComObject WScript.Shell).CreateShortcut($shortcut).TargetPath -ne $launcher) {
        throw 'Start menu shortcut points to a different launcher'
    }
    Write-Output 'PASS current-user registration, executable discovery, invite handler and Start menu shortcut'
    $expectedHash = (Get-FileHash -LiteralPath $path).Hash
    Remove-Item -LiteralPath $path
    $repairLog = Join-Path $testFolder 'repair.log'
    $repair = Start-Process $msiexec -ArgumentList @('/fa',$product,'/qn','/norestart','/l*v',('"' + $repairLog + '"')) -WindowStyle Hidden -Wait -PassThru
    if ($repair.ExitCode -ne 0 -or !(Test-Path -LiteralPath $path) -or
        (Get-FileHash -LiteralPath $path).Hash -ne $expectedHash) { throw "Fixture repair failed. See $repairLog" }
    Write-Output 'PASS repair restored the exact client executable'
} catch {
    Write-Output ("Qualification check failed: " + $_.Exception.Message)
    throw
} finally {
    if (@($installer.RelatedProducts($family)) -contains $product) {
        $uninstallLog = Join-Path $testFolder 'uninstall.log'
        $remove = Start-Process $msiexec -ArgumentList @('/x',$product,'/qn','/norestart','/l*v',('"' + $uninstallLog + '"')) -WindowStyle Hidden -Wait -PassThru
        if ($remove.ExitCode -ne 0) { throw "Qualification removal failed ($($remove.ExitCode))" }
        if (@($installer.RelatedProducts($family)) -contains $product) { throw 'Qualification registration was retained' }
        if ((Test-Path 'HKCU:\Software\Classes\rllan-qualification') -or
            (Test-Path ([IO.Path]::Combine([Environment]::GetFolderPath('Programs'),'RL LAN Companion Qualification.lnk'))) -or
            (Test-Path (Join-Path $destination 'rl-cli.exe'))) { throw 'Qualification files or registrations remained after removal' }
        Write-Output 'PASS qualification product removed'
    }
}
