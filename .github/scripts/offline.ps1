# Run on the disposable Windows runner, after installing the pinned CLI.
# Keep Actions online. Only the new, unprivileged build account is offline.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Installation)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or
    $env:RUNNER_OS -ne 'Windows') {
    throw 'This check requires a GitHub-hosted Windows runner.'
}

$revision = git rev-parse HEAD
if ($LASTEXITCODE -ne 0) { throw 'Cannot identify the commit.' }
$id = [guid]::NewGuid().ToString('N')
$root = Join-Path $env:RUNNER_TEMP "repro-$($id.Substring(0, 8))"
$null = New-Item -ItemType Directory -Path $root
Add-Content -LiteralPath $env:GITHUB_OUTPUT -Value "pairs=$root\compared-pairs" -Encoding utf8
Write-Output "commit=$revision image=$env:ImageOS $env:ImageVersion root=$root"
foreach ($name in 'a', 'second checkout') {
    $tree = Join-Path $root $name
    git clone --quiet --local --no-hardlinks --no-checkout . $tree
    if ($LASTEXITCODE -ne 0) { throw 'Cannot clone the checkout.' }
    git -C $tree checkout --quiet --detach $revision
    if ($LASTEXITCODE -ne 0) { throw 'Cannot check out the release candidate.' }
    $actual = git -C $tree rev-parse HEAD
    if ($LASTEXITCODE -ne 0 -or $revision -cne $actual) { throw "Wrong commit at $tree" }
    $changes = git -C $tree status --porcelain --untracked-files=all
    if ($LASTEXITCODE -ne 0 -or $changes) { throw "Unclean checkout at $tree" }
}
$bin = New-Item -ItemType Directory -Path (Join-Path $root 'bin')
Copy-Item -LiteralPath (Join-Path $Installation 'vibra.exe') -Destination $bin.FullName
Copy-Item -LiteralPath (Join-Path $Installation 'vibra-toolchain') -Destination $bin.FullName -Recurse
$python = (Get-Command python.exe -CommandType Application | Select-Object -First 1).Source
foreach ($file in 'offline-child.ps1','reproduce.py','compare-pe.ps1') {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot $file) -Destination $root
}
& "$PSScriptRoot/offline-user.ps1" -Root $root -ScriptName 'offline-child.ps1' -Python $python
