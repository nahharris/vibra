# The install and distribution jobs have their own disposable runner VMs.
# Run once before unpacking anything, with the image's original PATH.
#Requires -Version 7.5
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows -or $env:GITHUB_ACTIONS -ne 'true' -or
    $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows' -or
    $env:GITHUB_JOB -notin 'install-clean','run-distribution') {
    throw 'This step is only for the disposable Windows package jobs.'
}
Write-Output "Job $env:GITHUB_JOB image $env:ImageOS $env:ImageVersion revision $env:GITHUB_SHA"
foreach ($name in '.git','Cargo.toml','crates','target') {
    if (Test-Path -LiteralPath (Join-Path $env:GITHUB_WORKSPACE $name)) {
        throw "Unexpected checkout entry $name"
    }
}
# Remove the invoking account's installation on the disposable image.
# Do not infer absence from a restricted PATH in the child.
$manager = Get-Command rustup.exe -CommandType Application -ErrorAction SilentlyContinue
if ($manager) {
    $managerPath = $manager.Source
    $homePath = & $manager.Source show home
    if ($LASTEXITCODE -ne 0 -or !$homePath) { throw 'Cannot identify preinstalled Rust.' }
    $tools = Join-Path $homePath 'toolchains'
    Write-Output "Removing the runner's preinstalled Rust toolchains at $tools"
    & $manager.Source self uninstall -y
    if ($LASTEXITCODE -ne 0) { throw 'Cannot remove Rust from this image.' }
    # On Windows a helper finishes removing the manager after it exits.
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    while (Test-Path -LiteralPath $managerPath) {
        if ($deadline.Elapsed.TotalSeconds -ge 15) { throw "rustup remains at $managerPath" }
        Start-Sleep -Milliseconds 200
    }
    if ((Test-Path -LiteralPath $tools) -and (Get-ChildItem -LiteralPath $tools -Force)) {
        throw 'The runner still has Rust toolchains.'
    }
}
$profiles = Join-Path $env:SystemDrive 'Users'
# The image also provisions Rust in the template used to create accounts.
# Remove only its two tool directories before the offline account exists.
# Reject redirects and unexpected roots, and leave other profiles alone.
if ($profiles -ine 'C:\Users') { throw "Unexpected profile root $profiles" }
foreach ($tools in 'C:\Users\Default\.cargo\bin', 'C:\Users\Default\.rustup\toolchains') {
    if (!(Test-Path -LiteralPath $tools)) { continue }
    $directory = Get-Item -LiteralPath $tools -Force
    if (!$directory.PSIsContainer -or $directory.FullName -ine $tools) {
        throw "Unexpected Default profile location $tools"
    }
    for ($part = $directory; $null -ne $part; $part = $part.Parent) {
        if ($part.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw "Refusing a redirected profile path $($part.FullName)"
        }
    }
    Write-Output "Removing disposable image tools at $tools"
    Remove-Item -LiteralPath $tools -Recurse -Force
    if (Test-Path -LiteralPath $tools) { throw "Tools remain at $tools" }
}
foreach ($folder in Get-ChildItem -LiteralPath $profiles -Directory -Force) {
    # Skip Windows profile aliases such as "Default User" pointing at "Default".
    if ($folder.Attributes -band [IO.FileAttributes]::ReparsePoint) { continue }
    foreach ($relative in '.cargo\bin', '.rustup\toolchains') {
        $location = Join-Path $folder.FullName $relative
        if ((Test-Path -LiteralPath $location) -and (Get-ChildItem -LiteralPath $location -Force)) {
            throw "Clean Windows image required. Found files under $location."
        }
    }
}
foreach ($exe in 'rustc.exe','cargo.exe','rustup.exe','vibra.exe') {
    if (Get-Command $exe -CommandType Application -All -ErrorAction SilentlyContinue) {
        throw "Unexpected $exe in the image."
    }
}
Write-Output 'No checkout, no profile toolchains and no rustc, Cargo, rustup or Vibra on the original PATH.'
