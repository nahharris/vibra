# Run only as the offline build user in the extracted trial directory.
#Requires -Version 7.5
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Sid)
. "$PSScriptRoot/examples/repair/common.ps1"
$me = [Security.Principal.WindowsIdentity]::GetCurrent()
$principal = [Security.Principal.WindowsPrincipal]::new($me)
if ($me.User.Value -cne $Sid -or $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Expected the unprivileged account subject to the outbound block.'
}
Write-Output "Installation and repair run as $Sid"
foreach ($key in 'SystemRoot', 'ProgramData', 'ProgramFiles(x86)') {
    $value = [Environment]::GetEnvironmentVariable($key)
    if (!$value -or !(Test-Path -LiteralPath $value -PathType Container)) {
        throw "Offline installation lacks $key"
    }
    Write-Output "$key=$value"
}
$env:TEMP = (New-Item -ItemType Directory -Path (Join-Path $PSScriptRoot 'scratch')).FullName
$env:TMP = $env:TEMP
if (Get-Command cargo.exe, rustc.exe, rustup.exe, vibra.exe -ErrorAction SilentlyContinue) {
    throw 'Found a preinstalled development tool.'
}
$bundles = @(Get-ChildItem -LiteralPath $PSScriptRoot -Directory -Filter 'vibra-*-x86_64-pc-windows-msvc')
if ($bundles.Count -ne 1) { throw 'Expected one Windows package.' }
$bundle = $bundles[0].FullName
$installer = Join-Path $bundle 'vibra-install.exe'
$destination = Join-Path $PSScriptRoot 'installed Vibra'
$requirements = Read-Text (Join-Path $bundle 'REQUIREMENTS.txt')
if (!$requirements.Contains('MSVC link.exe') -or !$requirements.Contains('Windows SDK')) {
    throw 'Missing Windows prerequisites.'
}

function Invoke-VibraInstaller([string]$Operand, [int]$ExpectedExit) {
    $ran = Invoke-Program -Program $installer -Arguments @($Operand) -Directory $PSScriptRoot -Seconds 90
    $output = $StrictUtf8.GetString($ran.Stdout)
    $errors = $StrictUtf8.GetString($ran.Stderr)
    Write-Host "vibra-install $Operand exit $($ran.Exit)"
    Write-Host $output
    if ($ran.TimedOut -or $ran.Exit -ne $ExpectedExit -or
        !$output.StartsWith($requirements, [StringComparison]::Ordinal)) {
        throw "Unexpected installer response. $errors"
    }
    if ($ExpectedExit -eq 0 -and $errors.Length) { throw $errors }
    if ($Operand -ceq '--requirements' -and $output -cne $requirements) {
        throw 'Packaged and installed requirements differ.'
    }
    if ($ExpectedExit -ne 0) {
        if (!$errors.Contains('no usable MSVC linker') -or (Test-Path -LiteralPath $destination)) {
            throw "Expected a missing linker before any write. $errors"
        }
        Write-Host $errors
    }
}

$original = [Environment]::GetEnvironmentVariable('ProgramFiles(x86)')
try {
    # Change only the locator in this process. Keep the Windows SDK intact.
    [Environment]::SetEnvironmentVariable('ProgramFiles(x86)', (Join-Path $PSScriptRoot 'absent'))
    Invoke-VibraInstaller '--requirements' 0
    Invoke-VibraInstaller $destination 1
} finally {
    [Environment]::SetEnvironmentVariable('ProgramFiles(x86)', $original)
}
Invoke-VibraInstaller $destination 0
$tools = 'vibra-toolchain/x86_64-pc-windows-msvc'
foreach ($member in 'vibra.exe','LICENSE',"$tools/archive.vibon","$tools/vibra_nexus_bridge.lib") {
    $before = (Get-FileHash -LiteralPath (Join-Path $bundle $member) -Algorithm SHA256).Hash
    $after = (Get-FileHash -LiteralPath (Join-Path $destination $member) -Algorithm SHA256).Hash
    if ($before -cne $after) { throw "Installed $member differs from the distribution." }
    Write-Output "$member $after"
}
$cli = Join-Path $destination 'vibra.exe'
$usage = Invoke-Program -Program $cli -Arguments @('--help') -Directory $PSScriptRoot -Seconds 30
if ($usage.TimedOut -or $usage.Exit -ne 0 -or $usage.Stderr.Length -or
    '  vibra [GLOBAL...] build [TARGET] [--target TRIPLE]' -cnotin ($StrictUtf8.GetString($usage.Stdout) -split "`n")) {
    throw 'Installed command inventory lacks build.'
}
& "$PSScriptRoot/repair.ps1" -InstalledCli $cli -Destination (Join-Path $PSScriptRoot 'trial')
