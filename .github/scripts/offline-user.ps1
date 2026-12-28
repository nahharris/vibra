# Run one job in a fresh user account with no outbound network.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Root,
    [Parameter(Mandatory)][ValidateSet('install-child.ps1','offline-child.ps1')][string]$ScriptName,
    [string]$Python
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or
    $env:RUNNER_OS -ne 'Windows') {
    throw 'This check requires a GitHub-hosted Windows runner.'
}
$root = (Get-Item -LiteralPath $Root).FullName
$temp = (Get-Item -LiteralPath $env:RUNNER_TEMP).FullName
if ((Split-Path -Parent $root) -ne $temp -or (Get-Item -LiteralPath $root).LinkType) {
    throw 'Expected a fresh working directory directly under RUNNER_TEMP.'
}
$id = [guid]::NewGuid().ToString('N')
$pwsh = Join-Path $PSHOME 'pwsh.exe'

# The build driver passes just SystemRoot and ProgramData to vswhere.
# Preserve those and its lookup root without inheriting the runner's PATH.
$discovery = @{}
foreach ($key in 'SystemRoot', 'ProgramData', 'ProgramFiles(x86)') {
    $value = [Environment]::GetEnvironmentVariable($key)
    if (!$value -or !(Test-Path -LiteralPath $value -PathType Container)) {
        throw "Missing discovery directory for $key"
    }
    $discovery[$key] = $value
}

# Refuse a disabled firewall instead of changing the host's existing policy.
$profiles = @(Get-NetFirewallProfile -PolicyStore ActiveStore)
if (!$profiles.Count -or ($profiles | Where-Object { $_.Enabled -ne 'True' })) {
    throw 'The offline gate requires active Windows Firewall profiles.'
}
$account = "vibra$($id.Substring(0, 12))"
$secret = ConvertTo-SecureString ("A1!" + [guid]::NewGuid().ToString('N')) -AsPlainText -Force
$user = New-LocalUser -Name $account -Password $secret
try {
    $sid = $user.SID.Value
    $ruleName = "VibraOffline-$id"
    $block = New-NetFirewallRule -Name $ruleName -DisplayName $ruleName -Enabled True `
        -Direction Outbound -Action Block -Profile Any -LocalUser "D:(A;;CC;;;$sid)"
    try {
        $active = Get-NetFirewallRule -PolicyStore ActiveStore -Name $ruleName
        $filter = $active | Get-NetFirewallSecurityFilter
        if ($active.Enabled -ne 'True' -or $active.Action -ne 'Block' -or
            $active.Direction -ne 'Outbound' -or !$filter.LocalUser.Contains($sid)) {
            throw 'No effective outbound block for the temporary account.'
        }
        Write-Output "Outbound block active for $sid on $($active.Profile)"
        $acl = Get-Acl -LiteralPath $root
        $grant = [Security.AccessControl.FileSystemAccessRule]::new(
            $user.SID, 'Modify', 'ContainerInherit, ObjectInherit', 'None', 'Allow')
        $acl.AddAccessRule($grant)
        Set-Acl -LiteralPath $root -AclObject $acl
        $identity = [pscredential]::new("$env:COMPUTERNAME\$account", $secret)
        $entry = (Get-Item -LiteralPath (Join-Path $Root $ScriptName)).FullName
        $argsForChild = "-NoProfile -NonInteractive -File `"$entry`" -Sid $sid"
        if ($Python) { $argsForChild += " -Python `"$Python`"" }
        $job = Start-Process -FilePath $pwsh -ArgumentList $argsForChild `
            -WorkingDirectory $root -Credential $identity -UseNewEnvironment -Environment $discovery `
            -WindowStyle Hidden `
            -RedirectStandardOutput "$root/stdout.log" -RedirectStandardError "$root/stderr.log" `
            -PassThru -Wait
        Get-Content -LiteralPath "$root/stdout.log", "$root/stderr.log"
        if ($job.ExitCode -ne 0) { throw "Offline job failed with exit $($job.ExitCode)" }
    } finally {
        $block | Remove-NetFirewallRule
    }
} finally {
    Remove-LocalUser -SID $user.SID
    $secret.Dispose()
}
