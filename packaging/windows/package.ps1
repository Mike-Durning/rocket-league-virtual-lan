#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$ReleaseInputs,
    [string]$QualificationEvidence,
    [switch]$Qualification,
    [switch]$PrivateTest,
    [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{40}$')][string]$SigningCertificateThumbprint,
    [uri]$TimestampUrl,
    [string]$SignTool = 'signtool.exe',
    [string]$Wix = $(if ($env:RLLAN_WIX) { $env:RLLAN_WIX } else { 'wix' }),
    [switch]$MachineCertificateStore,
    [switch]$Offline,
    [string]$UpdateUrl
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath "$PSScriptRoot/../..").Path
$ReleaseInputs = (Resolve-Path -LiteralPath $ReleaseInputs).Path
if ($PrivateTest -and ($Qualification -or $UpdateUrl -or $QualificationEvidence)) {
    throw 'Private test packaging uses manual delivery and separate output.'
}
if (!$Qualification -and !$PrivateTest) {
    if (!$QualificationEvidence) { throw 'Supply -QualificationEvidence for a production package.' }
    $QualificationEvidence = (Resolve-Path -LiteralPath $QualificationEvidence).Path
}
if ((!$PrivateTest -or $TimestampUrl) -and $TimestampUrl.Scheme -notin 'http','https') {
    throw 'Supply an RFC 3161 timestamp server URL.'
}
if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64') {
    throw 'Run packaging on Windows x64.'
}
$certificateStore = if ($MachineCertificateStore) { 'LocalMachine' } else { 'CurrentUser' }
$cert = Get-Item -LiteralPath "Cert:\$certificateStore\My\$SigningCertificateThumbprint"
if (!$cert.HasPrivateKey) { throw 'The selected signing certificate has no accessible private key.' }
if (($Qualification -or $PrivateTest) -ne ($cert.Subject -eq $cert.Issuer)) {
    throw 'Select a self-signed test certificate or a CA-issued production identity.'
}
$SignTool = (Get-Command $SignTool -CommandType Application).Source
$Wix = (Get-Command $Wix -CommandType Application).Source
$key = $env:RLLAN_PUBLISHER_KEY
$keyFile = $env:RLLAN_SIGNING_KEY_FILE
if ($Qualification) {
    $key = $env:RLLAN_QUALIFICATION_PUBLISHER_KEY
    $keyFile = $env:RLLAN_QUALIFICATION_SIGNING_KEY_FILE
}
if ($key -cnotmatch '^[0-9a-f]{64}$' -or !$keyFile) {
    throw 'Set the selected mode Ed25519 public key and protected signing seed file.'
}
if ($env:RLLAN_QUALIFICATION_PUBLISHER_KEY -and
    $env:RLLAN_QUALIFICATION_PUBLISHER_KEY -eq $env:RLLAN_PUBLISHER_KEY) {
    throw 'Qualification and production require separate Ed25519 keys.'
}
$keyFile = (Resolve-Path -LiteralPath $keyFile).Path
$clients = 'rl-desktop','rl-engine','rl-cli','rl-launcher','rl-broker','rl-setup'
$mode = if ($PrivateTest) { 'private-test' } elseif ($Qualification) { 'qualification' } else { 'distribution' }
$label = if ($PrivateTest) { 'private-test' } elseif ($Qualification) { 'qualification' } else { 'release' }

function Invoke-Checked([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments | Out-Host
    if ($LASTEXITCODE -ne 0) { throw "$Program exited with code $LASTEXITCODE." }
}

$commit = & git -C $root rev-parse --verify HEAD
if ($LASTEXITCODE -ne 0) { throw 'Could not resolve the source commit.' }
$changes = & git -C $root status --porcelain=v1 --untracked-files=all
if ($LASTEXITCODE -ne 0 -or $changes) { throw 'Package from a clean checkout of the intended commit.' }
$work = Join-Path $root ('.local/p-' + [guid]::NewGuid().ToString('N').Substring(0, 12))
$source = Join-Path $work 'src'
$staged = Join-Path $work 'bin'
$package = Join-Path $work 'verified'
$payload = Join-Path $work 'payload'
$archive = Join-Path $work 'source.tar'
$cache = Join-Path $root ".local/packaging-target/$mode"
$null = New-Item -ItemType Directory -Force -Path $cache
$lease = [IO.File]::Open((Join-Path $cache 'package.lock'), 'OpenOrCreate', 'ReadWrite', 'None')
$null = New-Item -ItemType Directory -Path $source,$staged,$package
$previous = @{}
foreach ($name in 'CARGO_TARGET_DIR','CARGO_NET_OFFLINE','RLLAN_WIX','RLLAN_PUBLISHER_KEY','RLLAN_UPDATE_URL','RLLAN_SIGNING_KEY_FILE') {
    $previous[$name] = [Environment]::GetEnvironmentVariable($name)
}

Push-Location $source
try {
    Invoke-Checked git @('-C', $root, 'archive', '--format=tar', "--output=$archive", $commit)
    Invoke-Checked tar @('-xf', $archive)
    if ($Offline) { $env:CARGO_NET_OFFLINE = 'true' }
    $env:CARGO_TARGET_DIR = $cache
    $env:RLLAN_WIX = $Wix
    $env:RLLAN_PUBLISHER_KEY = $key
    $env:RLLAN_UPDATE_URL = if ($UpdateUrl) { $UpdateUrl } else { $null }
    $env:RLLAN_SIGNING_KEY_FILE = $keyFile
    $metadataText = & cargo metadata --locked --no-deps --format-version=1
    if ($LASTEXITCODE -ne 0) { throw 'Could not read the locked workspace version.' }
    $metadata = $metadataText | ConvertFrom-Json
    $version = ($metadata.packages | Where-Object name -eq 'rl-launcher').version
    if (!$version -or ($metadata.packages | Where-Object { $_.version -ne $version })) {
        throw 'The workspace must use a single stable release version.'
    }
    if ($PrivateTest -and [version]$version -ge [version]'0.1.0') {
        throw 'Use a package version below 0.1.0 so the first production MSI can supersede the private test.'
    }
    $final = Join-Path $root ".local/packages/$mode/$version/verified"
    if (Test-Path -LiteralPath $final) { throw "A verified package already exists at $final." }

    $target = 'x86_64-pc-windows-msvc'
    $selection = foreach ($client in $clients) {
        '-p'
        if ($client -eq 'rl-engine') { 'rl-engine-worker' } else { $client }
    }
    Invoke-Checked cargo (@('build','--release','--locked','--target',$target) + $selection)
    $bin = Join-Path $env:CARGO_TARGET_DIR "$target/release"
    $sign = @('sign','/sha1',$SigningCertificateThumbprint,'/fd','SHA256')
    if ($TimestampUrl) { $sign += @('/tr',$TimestampUrl.AbsoluteUri,'/td','SHA256') }
    if ($MachineCertificateStore) { $sign += '/sm' }
    foreach ($client in $clients) {
        $path = Join-Path $staged "$client.exe"
        Copy-Item -LiteralPath (Join-Path $bin "$client.exe") -Destination $path
        Invoke-Checked $SignTool ($sign + $path)
    }

    $xtask = @('run','-p','xtask','--release','--locked','--')
    $release = @('release','--inputs',$ReleaseInputs,'--signed-bin',$staged,'--output',$payload)
    $msi = @('msi','--payload',$payload,'--output-dir',$package)
    if ($Qualification -or $PrivateTest) {
        $release += '--qualification'
        $msi += '--qualification'
    } else {
        $release += @('--evidence',$QualificationEvidence)
    }
    Invoke-Checked cargo ($xtask + $release)
    Invoke-Checked cargo ($xtask + $msi)
    $basename = "RL-LAN-Companion-$version-x64-$label.msi"
    $asset = Join-Path $package $basename
    if ($PrivateTest) {
        [IO.File]::Move((Join-Path $package "RL-LAN-Companion-$version-x64-qualification.msi"), $asset)
    }
    Invoke-Checked $SignTool ($sign + $asset)
    $inspect = @{
        Msi = $asset; Payload = $payload; Version = $version; Thumbprint = $SigningCertificateThumbprint
        SignTool = $SignTool; Wix = $Wix; Inspection = (Join-Path $work 'inspection'); Online = [bool]$UpdateUrl
        PrivateTestWithoutTimestamp = [bool]($PrivateTest -and !$TimestampUrl)
    }
    $record = & "$source/packaging/windows/verify-package.ps1" @inspect
    $checksum = Join-Path $package 'SHA256SUMS.txt'
    "$($record.msiSha256)  $basename" | Set-Content -LiteralPath $checksum -Encoding ascii
    $record.sourceCommit = $commit
    $record.mode = $mode
    $record.timestamped = [bool]$TimestampUrl
    $record.signer = $cert.Subject
    $record.thumbprint = $cert.Thumbprint
    $record.checksumSha256 = (Get-FileHash -LiteralPath $checksum).Hash.ToLowerInvariant()
    $record | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $package 'build-record.json')
    $symbols = New-Item -ItemType Directory -Path (Join-Path $package 'symbols')
    foreach ($client in $clients) {
        Copy-Item -LiteralPath (Join-Path $bin ($client.Replace('-','_') + '.pdb')) -Destination $symbols.FullName
    }
    $null = New-Item -ItemType Directory -Force -Path (Split-Path -Parent $final)
    [IO.Directory]::Move($package, $final)
    Write-Output $final
} finally {
    Pop-Location
    foreach ($name in $previous.Keys) {
        [Environment]::SetEnvironmentVariable($name, $previous[$name])
    }
    $lease.Dispose()
    $resolved = (Resolve-Path -LiteralPath $work).Path
    $local = (Resolve-Path -LiteralPath (Join-Path $root '.local')).Path
    if ([IO.Path]::GetDirectoryName($resolved) -eq $local) {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
