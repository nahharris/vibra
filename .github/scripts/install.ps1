# Use the downloaded package and the standalone repair kit only.
#Requires -Version 7.5
[CmdletBinding()]
param([Parameter(Mandatory)][string]$PackageDirectory)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
& "$PSScriptRoot/clean-host.ps1"
$root = (New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP 'vibra-install-trial')).FullName
$assets = @(Get-ChildItem -LiteralPath $PackageDirectory -Filter 'vibra-*-x86_64-pc-windows-msvc.zip' -File)
if ($assets.Count -ne 1) { throw 'Expected one Windows bundle.' }
$asset = $assets[0]
$checksum = [IO.File]::ReadAllText($asset.FullName + '.sha256')
$actual = (Get-FileHash -LiteralPath $asset.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
if ($checksum -cne "$actual  $($asset.Name)`n") { throw 'Package checksum differs.' }
Write-Output "Verified $($asset.Name) $actual"
Expand-Archive -LiteralPath $asset.FullName -DestinationPath $root
$package = Join-Path $root $asset.BaseName
if (!(Test-Path -LiteralPath (Join-Path $package 'vibra-install.exe') -PathType Leaf)) {
    throw 'Bundle does not include the installer.'
}
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'install-child.ps1') -Destination $root
foreach ($item in 'examples','oracle','repair.ps1') {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot $item) -Destination $root -Recurse
}
& "$PSScriptRoot/offline-user.ps1" -Root $root -ScriptName 'install-child.ps1'
$trial = Join-Path $root 'trial'
$digest = [IO.File]::ReadAllText((Join-Path $trial 'evidence/artifact.txt'))
if ($digest -cnotmatch '^sha256:[0-9a-f]{64}$') { throw 'Expected the build digest.' }
$program = Join-Path $trial 'distribution/gate.exe'
$observed = (Get-FileHash -LiteralPath $program -Algorithm SHA256).Hash.ToLowerInvariant()
if ("sha256:$observed" -cne $digest) { throw 'Distribution file changed after the build.' }
"identity=$digest" | Out-File -FilePath $env:GITHUB_OUTPUT -Append -Encoding utf8
"trial=$trial" | Out-File -FilePath $env:GITHUB_OUTPUT -Append -Encoding utf8
