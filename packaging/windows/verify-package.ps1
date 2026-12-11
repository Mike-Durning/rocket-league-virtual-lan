#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$Msi,
    [Parameter(Mandatory)][string]$Payload,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$Thumbprint,
    [Parameter(Mandatory)][string]$SignTool,
    [Parameter(Mandatory)][string]$Wix,
    [Parameter(Mandatory)][string]$Inspection,
    [switch]$Online,
    [switch]$PrivateTestWithoutTimestamp
)

$ErrorActionPreference = 'Stop'
$Msi = (Resolve-Path -LiteralPath $Msi).Path
$Payload = (Resolve-Path -LiteralPath $Payload).Path
$expectedClients = 'rl-desktop.exe','rl-engine.exe','rl-cli.exe','rl-launcher.exe','rl-broker.exe','rl-setup.exe'
function Get-Digest([string]$Path) {
    (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}
function Confirm-Signed([string]$Path) {
    $verify = @('verify','/pa','/all')
    if (!$PrivateTestWithoutTimestamp) { $verify += '/tw' }
    & $SignTool @verify $Path | Out-Host
    if ($LASTEXITCODE -ne 0) { throw "Signature or timestamp verification failed for $Path." }
    $signature = Get-AuthenticodeSignature -LiteralPath $Path
    if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Thumbprint -ne $Thumbprint) {
        throw "Unexpected signing identity or trust status for $Path."
    }
}

Confirm-Signed $Msi
& "$PSScriptRoot/../../tests/architecture/msi_contract.ps1" -Msi $Msi -ExpectedVersion $Version -ProductionIdentity | Out-Host
$null = New-Item -ItemType Directory -Path $Inspection
$cabinet = Join-Path $Inspection 'cabinet'
$wxs = Join-Path $Inspection 'payload.wxs'
& $Wix msi decompile $Msi -o $wxs -x $cabinet -intermediateFolder (Join-Path $Inspection 'wix') | Out-Host
if ($LASTEXITCODE -ne 0) { throw 'WiX could not extract the MSI payload.' }

$expected = @{}
foreach ($name in ($expectedClients + @('LICENSE-APACHE','LICENSE-MIT','THIRD-PARTY-NOTICES.md','release.json','dependencies.json'))) {
    $expected[$name] = Get-Digest (Join-Path $Payload $name)
}
foreach ($folder in 'driver','driver-source','dependency-licenses') {
    $files = @(Get-ChildItem -LiteralPath (Join-Path $Payload $folder) -Recurse -File -Force)
    if (!$files.Count) { throw "Required payload directory $folder is empty." }
    foreach ($file in $files) {
        $relative = [IO.Path]::GetRelativePath($Payload, $file.FullName)
        $expected[$relative] = Get-Digest $file.FullName
    }
}

[xml]$xml = Get-Content -LiteralPath $wxs -Raw
$extracted = @{}
foreach ($file in $xml.SelectNodes("//*[local-name()='File']")) {
    $directory = $file.ParentNode.ParentNode
    $relative = $file.GetAttribute('Name')
    while ($directory.LocalName -eq 'Directory' -and $directory.GetAttribute('Id') -ne 'INSTALLFOLDER') {
        $relative = Join-Path ($directory.GetAttribute('Name')) $relative
        $directory = $directory.ParentNode
    }
    $source = $file.GetAttribute('Source')
    if ($directory.GetAttribute('Id') -ne 'INSTALLFOLDER' -or !$expected.ContainsKey($relative) -or
        $extracted.ContainsKey($relative) -or $source -notmatch '^SourceDir\\File\\[a-z0-9_.]+$') {
        throw "Unexpected or duplicate installer file $relative."
    }
    $path = Join-Path $cabinet $source.Substring('SourceDir\'.Length)
    if ((Get-Digest $path) -ne $expected[$relative]) { throw "Cabinet hash mismatch for $relative." }
    $extracted[$relative] = $path
}
if ($extracted.Count -ne $expected.Count) { throw 'The MSI payload is incomplete.' }

# xtask verified the envelope signature before authoring. The cabinet check above
# pins those exact envelope bytes and the complete driver, source and notice trees.
$envelope = Get-Content -LiteralPath $extracted['release.json'] -Raw | ConvertFrom-Json -AsHashtable
$manifest = $envelope.payload | ConvertFrom-Json -AsHashtable
if ($manifest.version -ne $Version -or $manifest.files.Count -ne $expectedClients.Count) {
    throw 'The embedded release manifest has the wrong version or component count.'
}
$checkedClients = @{}
foreach ($file in $manifest.files) {
    $name = $file.name
    if ($name -cnotin $expectedClients -or $checkedClients.ContainsKey($name) -or
        $file.sha256 -cne $expected[$name] -or $file.size -ne (Get-Item -LiteralPath $extracted[$name]).Length -or
        [bool]$Online -ne $file.Contains('url')) {
        throw "The signed manifest and embedded payload disagree for $name."
    }
    Confirm-Signed $extracted[$name]
    $checkedClients[$name] = @{ sha256 = $file.sha256; bytes = $file.size }
}

$inf = 'driver\OemVista.inf'
if (!$extracted.ContainsKey($inf)) { throw 'The signed TAP package must contain driver/OemVista.inf.' }
$catalogs = @($extracted.Keys | Where-Object { $_ -like 'driver\*.cat' })
$drivers = @($extracted.Keys | Where-Object { $_ -like 'driver\*.sys' })
if (!$catalogs.Count -or !$drivers.Count) { throw 'The TAP package is missing its catalog or driver.' }
$catalogVerified = $false
foreach ($catalog in $catalogs) {
    & $SignTool verify /kp /c $extracted[$catalog] $extracted[$inf] 2>&1 | Out-Host
    if ($LASTEXITCODE -ne 0) { continue }
    $catalogVerified = $true
    foreach ($driver in $drivers) {
        & $SignTool verify /kp /c $extracted[$catalog] $extracted[$driver] 2>&1 | Out-Host
        if ($LASTEXITCODE -ne 0) { $catalogVerified = $false; break }
    }
    if ($catalogVerified) { break }
}
if (!$catalogVerified) { throw 'Could not verify the embedded TAP INF and SYS against a kernel-trusted catalog.' }

@{
    version = $Version
    sequence = $manifest.sequence
    expiresAt = $manifest.expires_at
    asset = [IO.Path]::GetFileName($Msi)
    msiSha256 = Get-Digest $Msi
    clients = $checkedClients
    payloadSha256 = $expected
}
