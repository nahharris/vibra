# Paired cold-process timing of two builds. Each sample is one new process,
# timed from spawn until its output is read and it has exited. Within a block
# the order of the two builds alternates. Block 0 warms the file cache and is
# written but left out of the summary. Run with pwsh 7.
#
#   pwsh -File pairs.ps1 -Base BASE -Treat TREAT -Projects DIR -Out pairs.csv
#
# BASE and TREAT are directories that hold `release/vibra.exe` and
# `release/examples/libimg_probe.exe`; DIR holds the projects.
param(
    [Parameter(Mandatory)] [string] $Base,
    [Parameter(Mandatory)] [string] $Treat,
    [Parameter(Mandatory)] [string] $Projects,
    [Parameter(Mandatory)] [string] $Out,
    [int] $Blocks = 31
)
$ErrorActionPreference = 'Stop'
# A decimal point in the recorded rows, whatever the host's locale.
[Threading.Thread]::CurrentThread.CurrentCulture = [Globalization.CultureInfo]::InvariantCulture
if (Test-Path $Out) { throw "$Out exists" }
$roots = @{ base = (Resolve-Path $Base).Path; treat = (Resolve-Path $Treat).Path }
$projectRoot = (Resolve-Path $Projects).Path

function Measure-Process($Exe, [string[]] $Arguments) {
    $info = [Diagnostics.ProcessStartInfo]::new($Exe)
    foreach ($argument in $Arguments) { $info.ArgumentList.Add($argument) }
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $info.UseShellExecute = $false
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $process = [Diagnostics.Process]::Start($info)
    $errorText = $process.StandardError.ReadToEndAsync()
    $text = $process.StandardOutput.ReadToEnd()
    $process.WaitForExit()
    $clock.Stop()
    $null = $errorText.Result
    [pscustomobject]@{
        Ms = $clock.Elapsed.TotalMilliseconds
        Exit = $process.ExitCode
        Output = $text
    }
}

$cases = @(
    @{ name = 'probe-load'; exe = 'release\examples\libimg_probe.exe'; args = @('load') }
    @{ name = 'probe-check-empty'; exe = 'release\examples\libimg_probe.exe'; args = @('check') }
)
foreach ($project in 'hello', 'tree31', 'tree511') {
    $cases += @{
        name = "cli-check-$project"
        exe = 'release\vibra.exe'
        args = @('--format', 'json', '--workspace', (Join-Path $projectRoot $project), 'check')
    }
}

$rows = [Collections.Generic.List[object]]::new()
foreach ($block in 0..($Blocks - 1)) {
    foreach ($case in $cases) {
        $order = if ($block % 2) { 'treat', 'base' } else { 'base', 'treat' }
        $outputs = @{}
        $position = 0
        foreach ($arm in $order) {
            $sample = Measure-Process (Join-Path $roots[$arm] $case.exe) $case.args
            # The probe prints its own time inside the process first.
            $inner = ''
            $output = $sample.Output.Trim()
            if ($case.name -like 'probe-*') {
                $parts = $output -split ' '
                $inner = [math]::Round([double]$parts[0] / 1e6, 3)
                $output = $parts[1]
            }
            $outputs[$arm] = "$($sample.Exit) $output"
            $rows.Add([pscustomobject]@{
                    block = $block
                    case = $case.name
                    arm = $arm
                    position = $position
                    process_ms = [math]::Round($sample.Ms, 3)
                    inner_ms = $inner
                    exit = $sample.Exit
                })
            $position++
        }
        if ($outputs.base -cne $outputs.treat) { throw "outputs differ: $($case.name)" }
    }
}
$rows | Export-Csv -NoTypeInformation -Path $Out
