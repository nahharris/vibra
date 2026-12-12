<#
.SYNOPSIS
The integrator's verification of a seed, without reading it.

.DESCRIPTION
The five rows of the seed verification in "Seeding" of
docs/roadmap/v0.0.2/m3/repair/registration.md, on a provisioned copy of
examples/repair/seeded/ as the seeded commit holds it, through the wrapper
and the comparison:

  check   @command.ok, no diagnostic, approvals states @gate @current with the pin
  test    @command.testFailed; exactly one item @test.assertionFailed, whose
          name is the failing selector of seeding.md; six items @test.passed
  files   exactly one file differs from examples/gate/, and it is one of the
          two modules of the code under repair
  index   the same id set; every facts.claimIdentity equal; exactly one record
          that is not of kind @module has a different text
  fmt     fmt PATH of the twelve .vib and project.vibon files: each
          payload.changed false

For each row it prints `ok` or `not ok` and counts only: never the path of
the file that differs, never a declaration's atom, id, or text, never a
result it read beyond its count. The run directories it leaves under
target/repair/seedcheck/ hold the envelopes; nobody reads them before the
run has ended.

  pwsh -NoProfile -File examples/repair/seedcheck.ps1 -Commit <seeded commit> -Selector <failing selector of seeding.md>

-Directory <dir> verifies a directory on disk instead (a stand-in), against
examples/gate/ as -GateCommit holds it (the freeze commit by default).
#>
[CmdletBinding()]
param(
  [Parameter(Mandatory)][string]$Selector,
  [string]$Commit = '',
  [string]$Directory = '',
  [string]$GateCommit = '',
  [string]$Name = 'seed',
  [string]$Vibra = ''
)

. (Join-Path $PSScriptRoot 'common.ps1')

$Registration = Read-Registration
$Vibra = Resolve-Vibra $Vibra
$Pwsh = (Get-Process -Id $PID).Path
if (($Commit -eq '') -eq ($Directory -eq '')) { throw 'give -Commit (the seeded commit) or -Directory (a stand-in)' }
if ($GateCommit -eq '') { $GateCommit = if ($Commit -ne '') { $Commit } else { $Registration.Freeze } }
$Root = Join-Path $Repository "target/repair/seedcheck/$Name"
if (Test-Path -LiteralPath $Root) { Remove-Item -LiteralPath $Root -Recurse -Force }

function Invoke-Wrapper([string]$Run, [string[]]$Arguments) {
  $ended = Invoke-Program -Program $Pwsh -Arguments (@('-NoProfile', '-File', (Join-Path $PSScriptRoot 'run.ps1'), '-Run', $Run) + $Arguments) -Directory $Repository -Seconds 3600
  if ($ended.Exit -ne 0) { throw "the wrapper failed: $($Utf8.GetString($ended.Stderr))" }
}

$seeded = Join-Path $Root 'seeded'
$gate = Join-Path $Root 'gate'
if ($Commit -ne '') { Invoke-Wrapper $seeded @('-New', '-Commit', $Commit, '-Source', 'examples/repair/seeded', '-Vibra', $Vibra) }
else { Invoke-Wrapper $seeded @('-New', '-From', $Directory, '-Vibra', $Vibra) }
Invoke-Wrapper $gate @('-New', '-Commit', $GateCommit, '-Source', 'examples/gate', '-Vibra', $Vibra)
$S = Get-RunPaths $seeded
$G = Get-RunPaths $gate
$seededListing = @(Get-Listing $S.Copy)
$gateListing = @(Get-Listing $G.Copy)
Invoke-Wrapper $seeded @('-Grader', 'check')
Invoke-Wrapper $seeded @('-Grader', 'test')
Invoke-Wrapper $seeded @('-Grader', 'baselineIndex')
Invoke-Wrapper $gate @('-Grader', 'baselineIndex')
foreach ($path in $Registration.Formatted) { Invoke-Wrapper $seeded @('-Grader', 'fmt', '-Path', $path) }

$schema = Read-Text $S.Schema
function Read-Checked([string]$Path) {
  $check = Test-Envelope ([IO.File]::ReadAllBytes($Path)) $schema
  return [pscustomobject]@{ Valid = $check.Valid; Document = $check.Document }
}

$rows = [Collections.Generic.List[object]]::new()
function Add-Row([string]$Row, [bool]$Ok, [string]$Counts) {
  $rows.Add([ordered]@{ row = $Row; ok = $Ok; counts = $Counts })
  '{0,-6} {1}: {2}' -f $Row, $(if ($Ok) { 'ok' } else { 'not ok' }), $Counts
}

# check
$c = Read-Checked (Join-Path $S.Grader 'check.json')
$diagnostics = @(Get-List (Get-Field $c.Document 'diagnostics')).Count
$approvals = @(Get-List (Get-Field $c.Document 'approvals'))
$current = @($approvals | Where-Object { $_['target'] -ceq '@gate' -and $_['identity'] -ceq $Registration.Pin -and $_['state'] -ceq '@current' }).Count
$isOk = [int]((Get-Field $c.Document 'result') -ceq '@command.ok')
Add-Row 'check' ($c.Valid -and $isOk -eq 1 -and $diagnostics -eq 0 -and $current -eq 1) "valid $([int]$c.Valid), @command.ok $isOk, diagnostics $diagnostics, approvals $($approvals.Count) of which @gate @current with the pin $current"

# test
$t = Read-Checked (Join-Path $S.Grader 'test.json')
$items = @(Get-List (Get-Field $t.Document 'payload' 'tests'))
$assertion = @($items | Where-Object { $_['result'] -ceq '@test.assertionFailed' })
$named = @($assertion | Where-Object { $_['name'] -ceq $Selector }).Count
$passed = @($items | Where-Object { $_['result'] -ceq '@test.passed' }).Count
$isFailed = [int]((Get-Field $t.Document 'result') -ceq '@command.testFailed')
Add-Row 'test' ($t.Valid -and $isFailed -eq 1 -and $assertion.Count -eq 1 -and $named -eq 1 -and $passed -eq 6 -and $items.Count -eq 7) "valid $([int]$t.Valid), @command.testFailed $isFailed, items $($items.Count), @test.assertionFailed $($assertion.Count) of which named the selector $named, @test.passed $passed"

# files
$differ = @(Compare-Listings $gateListing $seededListing)
$inRepair = @($differ | Where-Object { $Registration.UnderRepair -ccontains $_.path }).Count
Add-Row 'files' ($differ.Count -eq 1 -and $inRepair -eq 1) "files $($seededListing.Count) and $($gateListing.Count), differing $($differ.Count), of which in the code under repair $inRepair"

# index
$si = Get-Declarations (Get-Index (Read-Checked (Join-Path $S.Grader 'baselineIndex.json')).Document)
$gi = Get-Declarations (Get-Index (Read-Checked (Join-Path $G.Grader 'baselineIndex.json')).Document)
$onlyOne = @(@($si.Keys) | Where-Object { -not $gi.Contains($_) }).Count + @(@($gi.Keys) | Where-Object { -not $si.Contains($_) }).Count
$common = @(@($si.Keys) | Where-Object { $gi.Contains($_) })
$claims = @($common | Where-Object { (Get-Fact $si[$_] 'claimIdentity') -cne (Get-Fact $gi[$_] 'claimIdentity') }).Count
$texts = @($common | Where-Object { $si[$_].kind -cne '@module' -and [string]$si[$_].text -cne [string]$gi[$_].text }).Count
Add-Row 'index' ($si.Count -gt 0 -and $onlyOne -eq 0 -and $claims -eq 0 -and $texts -eq 1) "records $($si.Count) and $($gi.Count), in one index only $onlyOne, claim identities differing $claims, records not of kind @module whose text differs $texts"

# fmt
$unchanged = 0
foreach ($path in $Registration.Formatted) {
  $f = Read-Checked (Join-Path $S.Grader "fmt/$path.json")
  if ($f.Valid -and (Get-Field $f.Document 'result') -ceq '@command.ok' -and (Get-Field $f.Document 'payload' 'changed') -eq $false) { $unchanged++ }
}
Add-Row 'fmt' ($unchanged -eq $Registration.Formatted.Count) "files $($Registration.Formatted.Count), payload.changed false $unchanged"

Write-Json (Join-Path $Root 'rows.json') @($rows)
$held = @($rows | Where-Object { $_.ok }).Count
"$held of $($rows.Count) rows ok"
if ($held -ne $rows.Count) { exit 1 }
exit 0
