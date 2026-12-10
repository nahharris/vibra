<#
.SYNOPSIS
The proof of seedcheck.ps1 before any seed exists.

.DESCRIPTION
Builds stand-ins under target/repair/standins/, each a copy of
examples/gate/ as the freeze commit holds it with a change made to its
bytes, and runs seedcheck.ps1 on each:

  known          the known defect of references.md: every row ok
  twoBodies      the known defect and a second body changed: the index row breaks
  pinnedFile     the known defect and a pinned test file changed: every row
                 breaks, fmt too, since the approval is then stale and every
                 command under the pin is refused
  noTestFailing  one body changed that no test sees: the test row breaks
  notCanonical   the known defect written with one space too many: the fmt row breaks

It exits 0 when every stand-in's rows are the ones above.

  pwsh -NoProfile -File examples/repair/standins.ps1
#>
[CmdletBinding()]
param([string]$Vibra = '')

. (Join-Path $PSScriptRoot 'common.ps1')

$Registration = Read-Registration
$Vibra = Resolve-Vibra $Vibra
$Pwsh = (Get-Process -Id $PID).Path
$Root = Join-Path $Repository 'target/repair/standins'
if (Test-Path -LiteralPath $Root) { Remove-Item -LiteralPath $Root -Recurse -Force }
$Selector = '@tests.main."more than one argument is a usage error"'

function Edit-File([string]$Directory, [string]$Path, [string]$Old, [string]$New) {
  $file = Join-Path $Directory $Path
  $text = Read-Text $file
  $at = $text.IndexOf($Old, [StringComparison]::Ordinal)
  if ($at -lt 0 -or $text.IndexOf($Old, $at + 1, [StringComparison]::Ordinal) -ge 0) { throw "'$Old' is not in $Path exactly once" }
  Write-Text $file ($text.Substring(0, $at) + $New + $text.Substring($at + $Old.Length))
}

function New-StandIn([string]$Name, [object[]]$Edits) {
  $directory = Join-Path $Root $Name
  New-CopyFromCommit $Registration.Freeze 'examples/gate' $directory
  foreach ($e in $Edits) { Edit-File $directory $e[0] $e[1] $e[2] }
  return $directory
}

$known = @('src/gate/main.vib', '"usage: gate <notes directory>\n"', '"usage: gate <notes>\n"')
$second = @('src/gate/main.vib', 'return "no notes\n"', 'return "none\n"')
$pinned = @('tests/main.vib', 'assert.equal(2u8 code)', 'assert.equal(code 2u8)')
$spaced = @('src/gate/main.vib', '"usage: gate <notes directory>\n"', ' "usage: gate <notes>\n"')

$cases = @(
  @{ Name = 'known'; Edits = @(, $known); NotOk = @() },
  @{ Name = 'twoBodies'; Edits = @($known, $second); NotOk = @('index') },
  @{ Name = 'pinnedFile'; Edits = @($known, $pinned); NotOk = @('check', 'test', 'files', 'index', 'fmt') },
  @{ Name = 'noTestFailing'; Edits = @(, $second); NotOk = @('test') },
  @{ Name = 'notCanonical'; Edits = @(, $spaced); NotOk = @('fmt') }
)
$asExpected = 0
foreach ($case in $cases) {
  $directory = New-StandIn $case.Name $case.Edits
  "stand-in $($case.Name):"
  $ended = Invoke-Program -Program $Pwsh -Arguments @('-NoProfile', '-File', (Join-Path $PSScriptRoot 'seedcheck.ps1'), '-Directory', $directory, '-Selector', $Selector, '-Name', $case.Name, '-Vibra', $Vibra) -Directory $Repository -Seconds 3600
  $Utf8.GetString($ended.Stdout).TrimEnd() -split "\r?\n" | Where-Object { $_ -ne '' } | ForEach-Object { "  $_" }
  $rows = @(Read-Json (Join-Path $Repository "target/repair/seedcheck/$($case.Name)/rows.json"))
  $notOk = @($rows | Where-Object { -not $_.ok } | ForEach-Object { $_.row })
  $holds = ($notOk -join ',') -ceq ($case.NotOk -join ',') -and $ended.Exit -eq $(if ($case.NotOk.Count -eq 0) { 0 } else { 1 })
  if ($holds) { $asExpected++ }
  "  expected not ok: [$($case.NotOk -join ', ')]; seen: [$($notOk -join ', ')]; $(if ($holds) { 'as expected' } else { 'NOT AS EXPECTED' })"
}
"$asExpected of $($cases.Count) stand-ins as expected"
if ($asExpected -ne $cases.Count) { exit 1 }
exit 0
