# Windows working set and private bytes after each full response. Run from pwsh 7.
param([string] $Exe, [string] $Fixture, [string] $Csv)
$ErrorActionPreference = 'Stop'
$root = Join-Path ([IO.Path]::GetTempPath()) ("vibra-edit-" + [guid]::NewGuid())
if (Test-Path $Csv) { throw "Output already exists" }
New-Item -ItemType Directory -Path $root | Out-Null
try {
    Copy-Item -Recurse (Join-Path $Fixture 'src') $root
    Copy-Item (Join-Path $Fixture 'project.vibon') $root
    $main = Join-Path $root 'src/app/main.vib'
    $source = [IO.File]::ReadAllText($main)
    if (-not $source.Contains('x 511u64')) { throw 'Expected tree511' }
    $info = [Diagnostics.ProcessStartInfo]::new((Resolve-Path $Exe).Path, '--session @app')
    $info.UseShellExecute = $false
    $info.WorkingDirectory = $root
    $info.RedirectStandardInput = $true
    $info.RedirectStandardOutput = $true
    $child = [Diagnostics.Process]::Start($info)
    try {
        $seen = [Collections.Generic.HashSet[string]]::new()
        $rows = foreach ($i in 0..1000) {
            $text = $source.Replace('x 511u64', ('x ' + (511 + $i) + 'u64'))
            [IO.File]::WriteAllText($main, $text)
            $child.StandardInput.WriteLine('interpret')
            $child.StandardInput.Flush()
            $r = $child.StandardOutput.ReadLine() | ConvertFrom-Json
            if (-not $r.ok -or $r.reused -or $r.exit -ne [int]($i -gt 0) -or
                -not $seen.Add($r.revision)) { throw "Unexpected response $i $r" }
            $child.Refresh()
            [pscustomobject]@{edit=$i;rss=$child.WorkingSet64;privateBytes=$child.PrivateMemorySize64;peakRss=$child.PeakWorkingSet64}
        }
        $rows | Export-Csv -Path $Csv -NoTypeInformation
    } finally {
        $child.StandardInput.Close()
        $child.WaitForExit()
        if ($child.ExitCode -ne 0) { throw "Session failed" }
    }
} finally {
    $full = (Resolve-Path $root).Path
    if ($full -eq [IO.Path]::GetFullPath($root) -and
        [IO.Path]::GetFileName($full) -match '^vibra-edit-[a-f0-9-]{36}$') {
        Remove-Item -LiteralPath $full -Recurse -Force
    }
}
