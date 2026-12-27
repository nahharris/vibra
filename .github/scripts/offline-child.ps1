[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Sid,
    [Parameter(Mandatory)][string]$Python
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$me = [Security.Principal.WindowsIdentity]::GetCurrent()
$principal = [Security.Principal.WindowsPrincipal]::new($me)
if ($me.User.Value -cne $Sid -or $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Expected the unprivileged account subject to the build firewall rule.'
}
$env:TEMP = (New-Item -ItemType Directory -Path 'scratch').FullName
$env:TMP = $env:TEMP
$env:TMPDIR = $env:TEMP
$env:PATH = "$PSHOME;$env:SystemRoot\System32;$env:SystemRoot"
Write-Output "Offline comparison identity $Sid"
foreach ($key in 'SystemRoot', 'ProgramData', 'ProgramFiles(x86)') {
    $value = [Environment]::GetEnvironmentVariable($key)
    if (!$value -or !(Test-Path -LiteralPath $value -PathType Container)) {
        throw "Offline comparison lacks $key"
    }
    Write-Output "$key=$value"
}
& $Python -I -B "$PSScriptRoot/reproduce.py" 'bin/vibra.exe' x86_64-pc-windows-msvc 'a' 'second checkout'
exit $LASTEXITCODE
