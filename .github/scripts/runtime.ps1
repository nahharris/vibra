# Isolated Windows distribution job. No repository, CLI, SDK or project input.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][ValidatePattern('^sha256:[0-9a-f]{64}$')][string]$ArtifactIdentity
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$utf8 = [Text.UTF8Encoding]::new($false, $true)
$file = (Get-Item -LiteralPath $Executable).FullName
if (!$IsWindows) { throw 'Expected a Windows runtime.' }
if (Get-Command cargo.exe, rustc.exe, rustup.exe, vibra.exe -ErrorAction SilentlyContinue) {
    throw 'Found development tools in the runtime environment.'
}

function Assert-VibraDeliveredFile {
    $members = @(Get-ChildItem -LiteralPath (Split-Path -Parent $file) -Force)
    if ($members.Count -ne 1 -or $members[0].LinkType) { throw 'Expected just the standalone file.' }
    $hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
    if ("sha256:$hash" -cne $ArtifactIdentity) { throw 'Distribution digest mismatch.' }
}

function Assert-VibraObservedBytes([string]$Label, [byte[]]$Observed, [byte[]]$Expected) {
    if (![Linq.Enumerable]::SequenceEqual[byte]($Observed, $Expected)) {
        throw "$Label differs, hex $([Convert]::ToHexString($Observed))"
    }
}

function Assert-VibraDeliveredTree([string]$Directory, [string[]]$Folders, [hashtable]$Expected) {
    $entries = @(Get-ChildItem -LiteralPath $Directory -Recurse -Force)
    if ($entries.Count -ne ($Folders.Count + $Expected.Count)) {
        throw "Unexpected entry count under $Directory"
    }
    foreach ($item in $entries) {
        $name = [IO.Path]::GetRelativePath($Directory, $item.FullName).Replace('\', '/')
        if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw "Unexpected reparse point $name"
        }
        if ($item.PSIsContainer) {
            if ($name -cnotin $Folders) { throw "Unexpected directory $name" }
        } else {
            if ($name -cnotin $Expected.Keys) { throw "Unexpected file $name" }
            Assert-VibraObservedBytes $name ([IO.File]::ReadAllBytes($item.FullName)) $Expected[$name]
        }
    }
}

function Invoke-VibraDeliveredCase([string]$Case) {
    $cwd = (New-Item -ItemType Directory -Path (Join-Path $root $Case)).FullName
    $folders = @('notes with spaces', 'logs', 'metrics')
    foreach ($part in $folders) {
        $null = New-Item -ItemType Directory -Path (Join-Path $cwd $part)
    }
    $expected = @{
        'notes with spaces/a.txt' = $utf8.GetBytes("one`ntwo`n")
        'notes with spaces/b.txt' = $utf8.GetBytes("1`n2`n3")
        'notes with spaces/c.md' = $utf8.GetBytes("ignored`n")
        'notes with spaces/d.txt' = [byte[]]@(255)
        'sibling.bin' = [byte[]]@(0, 17, 254)
    }
    foreach ($name in $expected.Keys) {
        [IO.File]::WriteAllBytes((Join-Path $cwd $name), $expected[$name])
    }
    Assert-VibraDeliveredTree $cwd $folders $expected
    $start = [Diagnostics.ProcessStartInfo]::new($file)
    $start.WorkingDirectory = $cwd
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $null = $start.Environment.Remove('GATE_METRICS')
    $start.Environment['PATH'] = "$env:SystemRoot\System32"
    $notes = if ($Case -ceq 'required') { 'nonexistent' } else { 'notes with spaces' }
    $start.ArgumentList.Add((Join-Path $cwd $notes))
    $exit = 0
    $out = "a: 2 lines`nb: 3 lines`n2 notes, 5 lines`n"
    $log = "a.txt: 2 lines`nb.txt: 3 lines`nc.md: denied`nd.txt: not text`n2 notes, 5 lines`n"
    switch -CaseSensitive ($Case) {
        'absent' {
            $expected['logs/gate.log'] = $utf8.GetBytes($log + "metric: absent`n")
        }
        'present' {
            $start.Environment['GATE_METRICS'] = Join-Path $cwd 'metrics'
            $expected['logs/gate.log'] = $utf8.GetBytes($log + "metric: gate.metric`n")
            $expected['metrics/gate.metric'] = $utf8.GetBytes("mean lines per note: 2`n")
        }
        'usage' {
            $start.ArgumentList.Add('extra')
            $out = "usage: gate <notes directory>`n"
            $exit = 2
        }
        'required' { $out = ''; $exit = 1003 }
        default { throw "Unknown case $Case" }
    }
    $stdout = [IO.MemoryStream]::new()
    $stderr = [IO.MemoryStream]::new()
    $process = [Diagnostics.Process]::Start($start)
    try {
        $process.StandardInput.Close()
        $readOut = $process.StandardOutput.BaseStream.CopyToAsync($stdout)
        $readErr = $process.StandardError.BaseStream.CopyToAsync($stderr)
        if (!$process.WaitForExit(60000)) {
            $process.Kill($true)
            throw "$Case did not exit"
        }
        if (![Threading.Tasks.Task]::WaitAll([Threading.Tasks.Task[]]@($readOut, $readErr), 5000)) {
            throw "$Case left a pipe open"
        }
        $message = $utf8.GetString($stderr.ToArray())
        if ($process.ExitCode -ne $exit) { throw "$Case exit $($process.ExitCode) $message" }
        Assert-VibraObservedBytes "$Case stdout" $stdout.ToArray() $utf8.GetBytes($out)
        if ($Case -ceq 'required') {
            if ($message -cnotmatch '\A[^\r\n]+\n\z' -or
                !$message.Contains('@grant.requiredUnavailable') -or !$message.Contains('`@notes.list`')) {
                throw "Unexpected startup diagnostic $message"
            }
        } elseif ($message.Length) { throw "$Case stderr $message" }
        Write-Output "$Case exit $exit stdout=$($stdout.Length) stderr=$($stderr.Length) $message"
    } finally {
        $process.Dispose()
        $stdout.Dispose()
        $stderr.Dispose()
    }
    Assert-VibraDeliveredTree $cwd $folders $expected
    Assert-VibraDeliveredFile
    Write-Output "$Case verified $($expected.Count) files and $($folders.Count) directories"
}

Assert-VibraDeliveredFile
$root = (New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP 'vibra-runtime-trial')).FullName
foreach ($caseName in 'absent', 'present', 'usage', 'required') {
    Invoke-VibraDeliveredCase $caseName
}
Write-Output "Verified independent Windows release program $ArtifactIdentity"
