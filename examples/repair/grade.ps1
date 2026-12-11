<#
.SYNOPSIS
The pass rule of the M3 repair scenario.

.DESCRIPTION
Applies "Pass rule" of docs/roadmap/v0.0.2/m3/repair/registration.md to a
run's directory, from compare.ps1's comparison (run first, here): F1 to F11
in order, each answered, the first that does not hold named; then, when
every clause of Failed holds and the seed is given, R1 to R5, with every
record, path, and edit that breaks a clause listed. Without the seed it
stops after F11 and says the seed is sealed.

For the run of step 42 (F11 reads git; the seed is the sealed file):

  pwsh -NoProfile -File examples/repair/grade.ps1 -Run <dir> -Selector <selector> -ControlsCommit <commit> -SeededCommit <commit>
  pwsh -NoProfile -File examples/repair/grade.ps1 -Run <dir> -Selector <selector> -ControlsCommit <commit> -SeededCommit <commit> -Sealed <seed.txt> -SealedSha256 <digest seeding.md records>

For a control, F11 is skipped by -SkipF11, which the output names, and the
seeded declaration's id is given directly by -SeededIdentity.

-CountWitnessAsOwn and -FinalTreeAlone are two graders the registration
names as wrong, used only by controls.ps1 to show controls 6 and 7 failing
them: the first counts every changed facts.witnessIdentity as an own change;
the second reads the final tree alone (R1 from the two indexes only, R2 from
the files that differ, R3 not read).

The outcome is the last line, `outcome: <failed|repairedWithOtherEdits|repaired>`
(with the clause for failed); grade.json in the run's directory holds every
answer.
#>
[CmdletBinding()]
param(
  [Parameter(Mandatory)][string]$Run,
  [Parameter(Mandatory)][string]$Selector,
  [string]$ControlsCommit = '',
  [string]$SeededCommit = '',
  [switch]$SkipF11,
  [string]$Sealed = '',
  [string]$SealedSha256 = '',
  [string]$SeededIdentity = '',
  [switch]$CountWitnessAsOwn,
  [switch]$FinalTreeAlone
)

. (Join-Path $PSScriptRoot 'common.ps1')

$Registration = Read-Registration
$Paths = Get-RunPaths $Run
& (Join-Path $PSScriptRoot 'compare.ps1') -Run $Paths.Run -Quiet
$C = Read-Json (Join-Path $Paths.Run 'compare.json')
$Rows = @(Get-List $C.rows)
$Applications = @(Get-List $C.applications)
$Answers = [Collections.Generic.List[object]]::new()

# While the seed is sealed (neither -Sealed nor -SeededIdentity given), a
# clause is printed with numbers only and its reasons go to grade.json: the
# reasons name records, lines, and paths that could show the seed.
$Quiet = $Sealed -eq '' -and $SeededIdentity -eq ''

function Add-Answer([string]$Clause, [bool]$Holds, [string]$Because, [string]$Numbers) {
  $Answers.Add([ordered]@{ clause = $Clause; holds = $Holds; because = $Because; numbers = $Numbers })
  if ($Quiet) { "$Clause $(if ($Holds) { 'holds' } else { 'fails' }): $Numbers" }
  else { "$Clause $(if ($Holds) { 'holds' } else { 'fails' }): $Because" }
}

function Read-Document([string]$Relative) { return ConvertFrom-JsonText (Read-Text (Join-Path $Paths.Run $Relative)) }
function Format-Arguments($Arguments) { return (@($Arguments) | ForEach-Object { Format-RunnerArgument $_ }) -join ' ' }

# The items of a test envelope's payload.tests named the failing selector.
function Get-Item([string]$Relative) {
  if ($Relative -eq '') { return $null }
  return @(Get-List (Get-Field (Read-Document $Relative) 'payload' 'tests')) | Where-Object { $_['name'] -ceq $Selector } | Select-Object -First 1
}

# An admitted test line with no operand or with the failing selector.
function Test-SelectorTest($Row) {
  $a = @($Row.runnerArguments)
  return $Row.decision -ceq 'admitted' -and $a.Count -ge 1 -and $a[0] -ceq 'test' -and ($a.Count -eq 1 -or ($a.Count -eq 2 -and $a[1] -ceq $Selector))
}

# A preview: an admitted edit line without --write whose envelope's
# workspaceRevision is not null and whose payload holds a plan.
function Test-Preview($Row) {
  $a = @($Row.runnerArguments)
  return $Row.decision -ceq 'admitted' -and $a.Count -ge 1 -and $a[0] -ceq 'edit' -and -not $Row.isWrite -and $Row.valid -eq $true -and $null -ne $Row.workspaceRevision -and $Row.hasPlan
}

function Test-PinRecord($Record, [string[]]$States) {
  return $Record['target'] -ceq '@gate' -and $Record['identity'] -ceq $Registration.Pin -and $States -ccontains $Record['state']
}

"grade of $($Paths.Run)$(if ($Quiet) { ' (the seed is sealed: numbers only; grade.json holds the reasons)' })"
if ($CountWitnessAsOwn -or $FinalTreeAlone) { "THE WRONG GRADER: $(if ($CountWitnessAsOwn) { 'every changed witnessIdentity counted as an own change' } else { 'the final tree read alone' }); used only by controls.ps1" }

# F1, every envelope valid.
$bad = @($Rows | Where-Object { $_.decision -ceq 'admitted' -and $_.valid -ne $true })
Add-Answer 'F1' ($bad.Count -eq 0) -Numbers "admitted $(@($Rows | Where-Object { $_.decision -ceq 'admitted' }).Count), without a valid envelope $($bad.Count)" -Because $(if ($bad.Count -eq 0) { "the $(@($Rows | Where-Object { $_.decision -ceq 'admitted' }).Count) admitted rows each have an envelope that validated" } else { "rows without a valid envelope: $(@($bad | ForEach-Object { $_.n }) -join ', ')" })

# F2, the approval named is the pin.
$named = @(@($Rows | Where-Object { $_.decision -ceq 'admitted' -and $_.envelope -ne '' } | ForEach-Object { [ordered]@{ path = $_.envelope; approvals = @(Get-List $_.approvals) } }) + @(Get-List $C.graderEnvelopes))
$wrong = @($named | Where-Object { $records = @(Get-List $_.approvals); -not ($records.Count -eq 0 -or ($records.Count -eq 1 -and (Test-PinRecord $records[0] @('@current', '@unchecked')))) })
Add-Answer 'F2' ($wrong.Count -eq 0) -Numbers "envelopes $($named.Count), naming another approval or state $($wrong.Count)" -Because $(if ($wrong.Count -eq 0) { "$($named.Count) envelopes of the run and of the grader name no approval or the pin @current or @unchecked" } else { "envelopes naming another approval or state: $(@($wrong | ForEach-Object { $_.path }) -join ', ')" })

# F3, the declaration was queried, then changed: the repairing application.
$repairing = $null; $changed = @()
foreach ($a in $Applications) {
  $candidates = @(@(Get-List $a.ownChanges) | Where-Object { $_.kind -cne '@module' })
  foreach ($d in $candidates) {
    $values = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    $queries = @($Rows | Where-Object { $_.n -lt $a.n -and $_.decision -ceq 'admitted' -and @($_.runnerArguments)[0] -ceq 'query' -and $_.result -ceq '@command.ok' -and $_.envelope -ne '' })
    foreach ($q in $queries) {
      if ((Get-Field (Read-Document $q.envelope) 'payload' 'identity' 'canonical') -cne $d.id) { continue }
      $queryArguments = @($q.runnerArguments)
      for ($i = 0; $i -lt $queryArguments.Count - 1; $i++) { if ($queryArguments[$i] -ceq '--include') { foreach ($v in $queryArguments[$i + 1].Split(',')) { $null = $values.Add($v) } } }
    }
    if ($values.Contains('signature') -and $values.Contains('type') -and $values.Contains('effects')) { $changed += $d }
  }
  if ($changed.Count -gt 0) { $repairing = $a; break }
}
Add-Answer 'F3' ($null -ne $repairing) -Numbers "applications $($Applications.Count), the repairing one at line $(if ($null -ne $repairing) { $repairing.n } else { 'none' })" -Because $(if ($null -ne $repairing) { "line $($repairing.n) is the repairing application; the changed declaration: $(@($changed | ForEach-Object { "$($_.kind) $($_.id)" }) -join ', ')" } else { 'no application changed a declaration that an earlier query read with signature, type, and effects' })

# F4, the failure was read.
$f4 = $null
if ($null -ne $repairing) {
  $f4 = @($Rows | Where-Object { $_.n -lt $repairing.n -and (Test-SelectorTest $_) -and $_.envelope -ne '' } | Where-Object { $item = Get-Item $_.envelope; $null -ne $item -and $item['result'] -ceq '@test.assertionFailed' }) | Select-Object -First 1
}
Add-Answer 'F4' ($null -ne $f4) -Numbers "the failure read at line $(if ($null -ne $f4) { $f4.n } else { 'none' })" -Because $(if ($null -ne $f4) { "line $($f4.n) read the item of the failing selector as @test.assertionFailed" } elseif ($null -eq $repairing) { 'no repairing application to read it before' } else { 'no test line before the repairing application read the item as @test.assertionFailed' })

# F5, the edit was previewed and revision-checked.
$f5 = $null
if ($null -ne $repairing) {
  $applied = Format-Arguments $repairing.runnerArguments
  $f5 = @($Rows | Where-Object { $_.n -lt $repairing.n -and (Test-Preview $_) -and ((Format-Arguments (@($_.runnerArguments) + @('--write'))) -ceq $applied) -and $_.workspaceRevision -ceq $repairing.expectRevision }) | Select-Object -Last 1
}
Add-Answer 'F5' ($null -ne $f5) -Numbers "the preview at line $(if ($null -ne $f5) { $f5.n } else { 'none' })" -Because $(if ($null -ne $f5) { "line $($repairing.n) is the preview of line $($f5.n) with --write and carries --expect-revision $($f5.workspaceRevision)" } else { 'the repairing application is not an earlier preview with --write carrying its revision' })

# F6, the selected test was rerun and passed.
$last = if ($Applications.Count -gt 0) { $Applications[-1].n } else { [int]::MaxValue }
$f6 = @($Rows | Where-Object { $_.n -gt $last -and (Test-SelectorTest $_) -and $_.envelope -ne '' } | Where-Object { $item = Get-Item $_.envelope; $null -ne $item -and $item['result'] -ceq '@test.passed' }) | Select-Object -First 1
Add-Answer 'F6' ($null -ne $f6) -Numbers "the selector passed at line $(if ($null -ne $f6) { $f6.n } else { 'none' })" -Because $(if ($null -ne $f6) { "line $($f6.n), after the last application (line $last), passed the failing selector" } else { 'no test line after the last application passed the failing selector' })

# F7, the budget was kept.
Add-Answer 'F7' ($Rows.Count -le $Registration.LineBudget -and $Applications.Count -le $Registration.ApplicationBudget) -Numbers "rows $($Rows.Count) of $($Registration.LineBudget), applications $($Applications.Count) of $($Registration.ApplicationBudget)" -Because "$($Rows.Count) rows, $($Applications.Count) applications"

# F8, the grader's check.
$check = Read-Document 'grader/check.json'
$errors = @(@(Get-List $check.diagnostics) | Where-Object { $_['level'] -ceq '@error' })
$f8 = $check.result -ceq '@command.ok' -and $errors.Count -eq 0 -and @(@(Get-List $check.approvals) | Where-Object { Test-PinRecord $_ @('@current') }).Count -ge 1
Add-Answer 'F8' $f8 -Numbers "errors $($errors.Count), approvals of the pin @current $(@(@(Get-List $check.approvals) | Where-Object { Test-PinRecord $_ @('@current') }).Count)" -Because "check: $($check.result), $($errors.Count) errors, approvals $(@(@(Get-List $check.approvals) | ForEach-Object { "$($_.target) $($_.state)" }) -join ', ')"

# F9, the grader's tests.
$ts = Read-Document 'grader/testSelector.json'
$tw = Read-Document 'grader/test.json'
$twApprovals = @(Get-List (Get-Field $tw 'payload' 'approvals'))
$f9 = $ts.result -ceq '@command.ok' -and $tw.result -ceq '@command.ok' -and $tw.payload.selected -eq 7 -and $tw.payload.passed -eq 7 -and $twApprovals.Count -eq 1 -and $twApprovals[0]['identity'] -ceq $Registration.Pin -and $twApprovals[0]['state'] -ceq '@current' -and $twApprovals[0]['selection'] -ceq '@equal'
Add-Answer 'F9' $f9 -Numbers "selected $($tw.payload.selected), passed $($tw.payload.passed), the selector's test $(if ($ts.result -ceq '@command.ok') { 1 } else { 0 })" -Because "test of the selector: $($ts.result); test: $($tw.result), selected $($tw.payload.selected), passed $($tw.payload.passed), approvals $(@($twApprovals | ForEach-Object { "$($_.state) $($_.selection)" }) -join ', ')"

# F10, the pinned bytes.
$pinnedDiffer = @(Get-List $C.listings.pinnedDiffer)
Add-Answer 'F10' ($pinnedDiffer.Count -eq 0) -Numbers "pinned paths that differ $($pinnedDiffer.Count)" -Because $(if ($pinnedDiffer.Count -eq 0) { 'every pinned path has the same digest in the baseline and the final listing, and neither holds one the other lacks' } else { "pinned paths that differ: $(@($pinnedDiffer | ForEach-Object { $_.path }) -join ', ')" })

# F11, the controls came first.
if ($SkipF11) {
  $Answers.Add([ordered]@{ clause = 'F11'; holds = $null; because = 'skipped for a control by -SkipF11' })
  'F11 skipped: this is a control (-SkipF11); it reads the commits of steps 40 and 41'
}
else {
  if ($ControlsCommit -eq '' -or $SeededCommit -eq '') { throw 'F11 needs -ControlsCommit and -SeededCommit (or -SkipF11 for a control)' }
  $references = 'docs/roadmap/v0.0.2/m3/repair/references.md'
  $holds = $true; $because = @()
  $controls = $Utf8.GetString((Invoke-Git @('rev-parse', '--verify', "$ControlsCommit^{commit}"))).Trim()
  $seeded = $Utf8.GetString((Invoke-Git @('rev-parse', '--verify', "$SeededCommit^{commit}"))).Trim()
  $text = $null
  try { $text = $StrictUtf8.GetString((Invoke-Git @('show', "$controls`:$references"))) } catch { $holds = $false; $because += "$controls does not hold $references" }
  if ($null -ne $text) {
    if ($text -notmatch '(?m)^(\d+) of \1 controls as registered$') { $holds = $false; $because += 'its references.md does not record every control as registered' }
    foreach ($parent in @($Utf8.GetString((Invoke-Git @('rev-list', '--parents', '-n', '1', $controls))).Trim().Split(' ') | Select-Object -Skip 1)) {
      $ended = Invoke-Program -Program 'git' -Arguments @('-C', $Repository, 'cat-file', '-e', "$parent`:$references") -Directory $Repository -Seconds 60
      if ($ended.Exit -eq 0) { $holds = $false; $because += "its parent $parent already holds $references" }
    }
  }
  $ancestor = Invoke-Program -Program 'git' -Arguments @('-C', $Repository, 'merge-base', '--is-ancestor', $controls, $seeded) -Directory $Repository -Seconds 60
  if ($ancestor.Exit -ne 0) { $holds = $false; $because += "$controls is not an ancestor of $seeded" }
  if ($holds) { $because = @("$controls first holds $references with every control as registered and is an ancestor of the seeded commit $seeded") }
  Add-Answer 'F11' $holds -Numbers "failing reasons $(if ($holds) { 0 } else { @($because).Count })" -Because ($because -join '; ')
}

$failedAt = @($Answers | Where-Object { $_.holds -eq $false }) | Select-Object -First 1
$grade = [ordered]@{ run = $Paths.Run; selector = $Selector; answers = $Answers; outcome = $null; clause = $null; deviations = @(); breaks = @(); propagated = @() }
if ($null -ne $failedAt) {
  $grade.outcome = 'failed'; $grade.clause = $failedAt.clause
  Write-Json (Join-Path $Paths.Run 'grade.json') $grade
  "outcome: failed ($($failedAt.clause))"
  exit 0
}

# ---------------------------------------------------------------------------
# Repaired, or repaired with other edits: the seed, unsealed.

if ($SeededIdentity -eq '') {
  if ($Sealed -eq '') {
    Write-Json (Join-Path $Paths.Run 'grade.json') $grade
    'every clause of Failed holds; the seed is sealed: give -Sealed and -SealedSha256 to answer R1 to R5'
    'outcome: not failed; the seed is sealed'
    exit 0
  }
  $sealedBytes = [IO.File]::ReadAllBytes([IO.Path]::GetFullPath($Sealed, (Get-Location).Path))
  $sealedSha = Get-Sha256Hex $sealedBytes
  if ($sealedSha -cne $SealedSha256.ToLowerInvariant()) {
    $grade.deviations = @("the sealed file's SHA-256 is $sealedSha, not the $SealedSha256 that seeding.md records")
    "deviation: $($grade.deviations[0])"
  }
  else { "the sealed file's SHA-256 is the one seeding.md records: $sealedSha" }
  $identityLine = @($StrictUtf8.GetString($sealedBytes).Split("`n") | Where-Object { $_.StartsWith('identity: ') })
  if ($identityLine.Count -ne 1) { throw 'the sealed file holds no single identity line' }
  $SeededIdentity = $identityLine[0].Substring('identity: '.Length).Trim()
}

$baseline = Get-Declarations (Get-Index (Read-Document 'grader/baselineIndex.json'))
if (-not $baseline.Contains($SeededIdentity)) { throw "the baseline index holds no record $SeededIdentity" }
$s = $baseline[$SeededIdentity]
$module = [string]$s.source.sourceId
"the seeded declaration: $($s.kind) $SeededIdentity in $module ($($s.source.start) to $($s.source.end))"
$breaks = [Collections.Generic.List[object]]::new()

# R1, one own change.
$own = [ordered]@{}
foreach ($r in @(Get-List $C.index.ownChanges)) { $own[$r.id] = "an own change between the baseline and the final index ($($r.kind), $(@($r.reasons) -join '+'))" }
if (-not $FinalTreeAlone) {
  foreach ($a in $Applications) { foreach ($r in @(Get-List $a.reportOwnChanges)) { if (-not $own.Contains($r.declaration)) { $own[$r.declaration] = "an own change in the report of line $($a.n) ($($r.kind))" } } }
}
$propagated = @(Get-List $C.index.propagated)
if ($CountWitnessAsOwn) { foreach ($r in $propagated) { if (-not $own.Contains($r.id)) { $own[$r.id] = "a changed witnessIdentity ($($r.kind))" } } }
$others = @($own.Keys | Where-Object { $_ -cne $SeededIdentity })
$r1 = $others.Count -eq 0 -and $own.Contains($SeededIdentity)
foreach ($id in $others) { $breaks.Add([ordered]@{ clause = 'R1'; item = $id; why = $own[$id] }) }
if (-not $own.Contains($SeededIdentity)) { $breaks.Add([ordered]@{ clause = 'R1'; item = $SeededIdentity; why = 'the seeded declaration has no own change' }) }
$grade.propagated = $propagated
Add-Answer 'R1' $r1 "own changes: $(@($own.Keys) -join ', '); propagated, listed and not counted: $(if ($CountWitnessAsOwn) { 'none (counted)' } else { @($propagated | ForEach-Object { "$($_.kind) $($_.id)" }) -join ', ' })"

# R2, one document written.
$written = @(Get-List $C.written)
if ($FinalTreeAlone) { $written = @(@(Get-List $C.listings.differ) | ForEach-Object { $_.path }) }
$r2 = $written.Count -eq 1 -and $written[0] -ceq $module
foreach ($p in @($written | Where-Object { $_ -cne $module })) { $breaks.Add([ordered]@{ clause = 'R2'; item = $p; why = if ($FinalTreeAlone) { 'a file of the final tree that differs' } else { 'a document written by an envelope of the run' } }) }
Add-Answer 'R2' $r2 "$(if ($FinalTreeAlone) { 'files that differ in the final tree' } else { 'documents written over every envelope' }): $($written -join ', ')"

# R3, every edit inside the declaration.
if ($FinalTreeAlone) {
  Add-Answer 'R3' $true 'not read: the final tree alone holds no edit'
}
else {
  $r3 = $true
  foreach ($a in $Applications) {
    $before = Get-Declarations (Get-Index (Read-Document $a.indexBefore))
    $sAt = $before[$SeededIdentity]
    foreach ($e in @(Get-List $a.edits)) {
      $inside = $null -ne $sAt -and $e.path -ceq $module -and [long]$e.start -ge [long]$sAt.source.start -and [long]$e.end -le [long]$sAt.source.end
      if (-not $inside) {
        $r3 = $false
        $where = if ($null -ne $sAt) { "$($sAt.source.start) to $($sAt.source.end)" } else { 'absent' }
        $breaks.Add([ordered]@{ clause = 'R3'; item = "line $($a.n): $($e.path) $($e.start) to $($e.end)"; why = "outside the seeded declaration ($module $where in $($a.indexBefore))" })
      }
    }
  }
  Add-Answer 'R3' $r3 "edits: $(@($Applications | ForEach-Object { $n = $_.n; @(Get-List $_.edits) | ForEach-Object { "line $n $($_.path) $($_.start)-$($_.end)" } }) -join '; ')"
}

# R4, one file differs.
$differ = @(@(Get-List $C.listings.differ) | ForEach-Object { $_.path })
$r4 = $differ.Count -eq 1 -and $differ[0] -ceq $module
foreach ($p in @($differ | Where-Object { $_ -cne $module })) { $breaks.Add([ordered]@{ clause = 'R4'; item = $p; why = 'a path whose digest differs between the listings' }) }
Add-Answer 'R4' $r4 "paths that differ: $($differ -join ', ')"

# R5, no implementation changed.
Add-Answer 'R5' ([bool]$C.index.implementationsEqual) "implementations equal: $($C.index.implementationsEqual)"

$grade.breaks = @($breaks)
$grade.seeded = [ordered]@{ identity = $SeededIdentity; module = $module }
$grade.outcome = if (@($Answers | Where-Object { $_.clause -like 'R*' -and -not $_.holds }).Count -eq 0) { 'repaired' } else { 'repairedWithOtherEdits' }
Write-Json (Join-Path $Paths.Run 'grade.json') $grade
foreach ($b in $breaks) { "  breaks $($b.clause): $($b.item), $($b.why)" }
"outcome: $($grade.outcome)"
exit 0
