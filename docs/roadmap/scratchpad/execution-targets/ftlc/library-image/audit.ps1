# Checks the recorded pairs and recomputes the table of README.md. The paired
# saving is taken within each block before the median. Block 0 is left out.
#
#   pwsh -File audit.ps1 [pairs.csv]
param([string] $Csv = (Join-Path $PSScriptRoot 'pairs.csv'))
$ErrorActionPreference = 'Stop'
[Threading.Thread]::CurrentThread.CurrentCulture = [Globalization.CultureInfo]::InvariantCulture

function Get-Median([double[]] $Values) {
    $sorted = $Values | Sort-Object
    $middle = [int][math]::Floor($sorted.Count / 2)
    if ($sorted.Count % 2) { return $sorted[$middle] }
    ($sorted[$middle - 1] + $sorted[$middle]) / 2
}

$rows = Import-Csv $Csv
$blocks = @($rows.block | Sort-Object -Unique).Count
foreach ($group in $rows | Group-Object case) {
    if ($group.Count -ne 2 * $blocks) { throw "missing rows: $($group.Name)" }
    foreach ($column in 'process_ms', 'inner_ms') {
        if ($column -eq 'inner_ms' -and -not $group.Group[0].inner_ms) { continue }
        $base = @(); $treat = @(); $saving = @(); $percent = @(); $wins = 0
        foreach ($block in $group.Group | Where-Object block -ne '0' | Group-Object block) {
            $b = [double]($block.Group | Where-Object arm -eq 'base').$column
            $t = [double]($block.Group | Where-Object arm -eq 'treat').$column
            $base += $b; $treat += $t; $saving += $b - $t
            $percent += 100 * ($b - $t) / $b
            if ($t -lt $b) { $wins++ }
        }
        '{0} {1}: base {2:F2} treat {3:F2} saving {4:F2} ms {5:F1}% wins {6}/{7}' -f
        $group.Name, $column, (Get-Median $base), (Get-Median $treat),
        (Get-Median $saving), (Get-Median $percent), $wins, $base.Count
    }
}
