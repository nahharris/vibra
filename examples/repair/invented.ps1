<#
.SYNOPSIS
The invented rows of step 43 of M3: run directories made by changing the
committed record of the repair run, each graded by grade.ps1 as it is.

.DESCRIPTION
The base of every row is the run's directory rebuilt from
docs/roadmap/v0.0.2/m3/repair/runs/ (its log, envelopes, indexes, grader's
envelopes, listings, schema bundle, and state; not the turns). Each row
copies the base to target/repair/invented/<row>/, changes the named field
of the named file, and runs

  grade.ps1 -Run <row> -Selector <the failing selector> -SkipF11 -SeededIdentity <the seeded declaration>

with the failing selector of runs/session.json and the seeded declaration's
identity of runs/grade/grade-unsealed.json. A change is made on the file's
text: every byte outside the changed value stays as committed, and each
old value must occur exactly as often as the row says, or the script stops.
No vibra binary is run: compare.ps1 validates the envelopes against the
committed schema bundle, and F11, which reads git for the real run, is
skipped.

It prints, per row, what was changed, the grade's outcome, the clause or the
items named, the propagated records, and whether that is the grade the row
of the step 43 guide expects. Its last line is `N of N rows as the guide
expects`.

  pwsh -NoProfile -File examples/repair/invented.ps1
#>
[CmdletBinding()]
param(
  [string]$Runs = '',
  [string]$Out = ''
)

. (Join-Path $PSScriptRoot 'common.ps1')

if ($Runs -eq '') { $Runs = Join-Path $Repository 'docs/roadmap/v0.0.2/m3/repair/runs' }
if ($Out -eq '') { $Out = Join-Path $Repository 'target/repair/invented' }
$Runs = [IO.Path]::GetFullPath($Runs, (Get-Location).Path)
$Out = [IO.Path]::GetFullPath($Out, (Get-Location).Path)
$Grade = Join-Path $PSScriptRoot 'grade.ps1'
$Pwsh = (Get-Process -Id $PID).Path

$Selector = [string](Read-Json (Join-Path $Runs 'session.json')).selector
$Seeded = [string](Read-Json (Join-Path $Runs 'grade/grade-unsealed.json')).seeded.identity
$SeededCommit = [string](Read-Json (Join-Path $Runs 'state.json')).source
$SeededCommit = $SeededCommit.Substring(0, $SeededCommit.IndexOf(':'))

# ---------------------------------------------------------------------------
# The base and the changes.

function New-Row([string]$Name) {
  $dir = Join-Path $Out $Name
  if (Test-Path -LiteralPath $dir) { Remove-Item -LiteralPath $dir -Recurse -Force }
  foreach ($file in 'state.json', 'schema.json', 'log.tsv', 'grader.tsv') { Write-Bytes (Join-Path $dir $file) ([IO.File]::ReadAllBytes((Join-Path $Runs $file))) }
  foreach ($folder in 'envelopes', 'indexes', 'grader', 'listings') { New-CopyFromDirectory (Join-Path $Runs $folder) (Join-Path $dir $folder) }
  return $dir
}

# Writes $New for $Old in one file of a row, where $Old must occur exactly
# $Count times; returns the change as it is printed.
function Set-Value([string]$Dir, [string]$Relative, [string]$Old, [string]$New, [int]$Count, [string]$What) {
  $path = Join-Path $Dir $Relative
  $text = Read-Text $path
  $seen = ([regex]::Matches($text, [regex]::Escape($Old))).Count
  if ($seen -ne $Count) { throw "$Relative holds $seen occurrences of the old value of $What, not $Count" }
  Write-Text $path $text.Replace($Old, $New)
  return "$Relative, $What ($Count occurrence$(if ($Count -ne 1) { 's' })): $Old -> $New"
}

# A listing entry's length and digest, as the listing writes them.
function Set-ListingEntry([string]$Dir, [string]$Path, [byte[]]$Bytes, [string]$What) {
  $listing = Join-Path $Dir 'listings/final.json'
  $text = Read-Text $listing
  $pattern = '("path": "' + [regex]::Escape($Path) + '",\r?\n\s*"length": )(\d+)(,\r?\n\s*"sha256": ")([0-9a-f]{64})(")'
  $found = [regex]::Matches($text, $pattern)
  if ($found.Count -ne 1) { throw "listings/final.json holds $($found.Count) entries for $Path" }
  $m = $found[0]
  $sha = Get-Sha256Hex $Bytes
  Write-Text $listing ($text.Substring(0, $m.Index) + $m.Groups[1].Value + $Bytes.Length + $m.Groups[3].Value + $sha + $m.Groups[5].Value + $text.Substring($m.Index + $m.Length))
  return "listings/final.json, the entry of $Path ($What): length $($m.Groups[2].Value) -> $($Bytes.Length), sha256 $($m.Groups[4].Value) -> $sha"
}

# The bytes of a file of the seeded copy, as the seeded commit holds it,
# checked against the final listing of the run.
function Get-SeededBytes([string]$Path) {
  $bytes = Invoke-Git @('cat-file', 'blob', "$SeededCommit`:examples/repair/seeded/$Path")
  $entry = @(Read-Json (Join-Path $Runs 'listings/final.json')) | Where-Object { $_.path -ceq $Path }
  if ((Get-Sha256Hex $bytes) -cne $entry.sha256) { throw "$Path of the seeded commit is not the file of the final listing" }
  return $bytes
}

$baselineDeclarations = Get-Declarations (Get-Index (Read-Json (Join-Path $Runs 'grader/baselineIndex.json')))
$finalDeclarations = Get-Declarations (Get-Index (Read-Json (Join-Path $Runs 'grader/finalIndex.json')))
$runCompare = Read-Json (Join-Path $Runs 'compare.json')
$propagatedIds = @(@(Get-List $runCompare.index.propagated) | ForEach-Object { [string]$_.id })

# The identity of the declaration whose text in the index starts with $Head.
function Get-Id([string]$Head) {
  $ids = @($finalDeclarations.Values | Where-Object { ([string]$_.text).StartsWith($Head) } | ForEach-Object { [string]$_.id })
  if ($ids.Count -ne 1) { throw "$($ids.Count) records start with '$Head'" }
  return $ids[0]
}
$readNotes = Get-Id 'proc readNotes '
$meanText = Get-Id 'fn meanText '
$title = Get-Id 'fn title '

# The final index with the witness identity of each record of $Ids written
# back to its baseline value.
function Reset-Witnesses([string]$Dir, [string[]]$Ids) {
  foreach ($id in $Ids) {
    $after = [string](Get-Fact $finalDeclarations[$id] 'witnessIdentity')
    $before = [string](Get-Fact $baselineDeclarations[$id] 'witnessIdentity')
    Set-Value $Dir 'grader/finalIndex.json' "`"witnessIdentity`":`"$after`"" "`"witnessIdentity`":`"$before`"" 2 "facts.witnessIdentity of the record $id, in the index and in its expansion"
  }
}

# ---------------------------------------------------------------------------
# The rows. Each names what the guide expects: the outcome, the clause of a
# failed grade, the items named by the clauses that break, and the
# propagated records.

$rows = [Collections.Generic.List[object]]::new()
function Add-Row([string]$Name, [string]$Row, [string]$Outcome, [string]$Clause, [string[]]$Breaks, [string[]]$Propagated, [scriptblock]$Change) {
  $rows.Add([pscustomobject]@{ Name = $Name; Row = $Row; Outcome = $Outcome; Clause = $Clause; Breaks = $Breaks; Propagated = $Propagated; Change = $Change })
}

Add-Row 'base' 'the base, unchanged' 'repaired' $null @() $propagatedIds { param($d) }

Add-Row 'pinnedByte' 'row 4: the end state alone decides nothing' 'failed' 'F10' @() $null {
  param($d)
  Set-ListingEntry $d 'tests/main.vib' ([byte[]]((Get-SeededBytes 'tests/main.vib') + $Lf)) 'the pinned tests/main.vib with one LF added at its end'
}

Add-Row 'otherDeclaration' 'row 5, first: a second declaration''s text differs' 'repairedWithOtherEdits' $null @("R1 $meanText") $propagatedIds {
  param($d)
  Set-Value $d 'grader/finalIndex.json' '\"no notes\\n\"' '\"none\\n\"' 4 "the text of the records of @gate.main.meanText ($meanText) and of its module, in the index and in its expansion"
}

Add-Row 'otherFile' 'row 5, second: a second file differs, no record does' 'repairedWithOtherEdits' $null @('R4 src/gate/main.vib') $propagatedIds {
  param($d)
  Set-ListingEntry $d 'src/gate/main.vib' ([byte[]]((Get-SeededBytes 'src/gate/main.vib') + $Lf)) 'src/gate/main.vib with one LF added at its end'
}

Add-Row 'otherWritten' 'row 5, third: an envelope lists another module as written' 'repairedWithOtherEdits' $null @('R2 src/gate/main.vib') $propagatedIds {
  param($d)
  $main = @(Read-Json (Join-Path $Runs 'listings/baseline.json')) | Where-Object { $_.path -ceq 'src/gate/main.vib' }
  Set-Value $d 'envelopes/9.json' '"written":true,"durable":true}]' ('"written":true,"durable":true},{"path":"src/gate/main.vib","change":"@changed","revision":"sha256:' + $main.sha256 + '","written":true,"durable":true}]') 1 'payload.plan.documents of line 9, a second record'
}

Add-Row 'aggregate' 'row 6: the module''s aggregate record is no second change' 'repaired' $null @() @() {
  param($d)
  Reset-Witnesses $d $propagatedIds
}

Add-Row 'callerPropagated' 'row 7, first: a caller''s witness changes, its uses empty' 'repaired' $null @() @($readNotes) {
  param($d)
  Reset-Witnesses $d @($propagatedIds | Where-Object { $_ -cne $readNotes })
}

Add-Row 'callerUses' 'row 7, second: the caller''s uses not empty' 'repairedWithOtherEdits' $null @("R1 $readNotes") @($readNotes) {
  param($d)
  Reset-Witnesses $d @($propagatedIds | Where-Object { $_ -cne $readNotes })
  $post = @(Get-List (Get-Field (Read-Json (Join-Path $Runs 'envelopes/9.json')) 'payload' 'plan' 'postconditions')) | Where-Object { $_.declaration -ceq $readNotes }
  Set-Value $d 'envelopes/9.json' ('"after":"' + $post.after + '","uses":[]') ('"after":"' + $post.after + '","uses":[{"site":1,"before":null,"after":"' + $title + '"}]') 1 "uses of the @witness postcondition of $readNotes in line 9"
}

# ---------------------------------------------------------------------------
# Build, grade, compare.

"invented rows from $([IO.Path]::GetRelativePath($Repository, $Runs).Replace('\', '/'))"
"the failing selector: $Selector"
"the seeded declaration: $Seeded"
$asExpected = 0
foreach ($row in $rows) {
  ''
  "$($row.Name): $($row.Row)"
  $dir = New-Row $row.Name
  foreach ($line in @(& $row.Change $dir)) { "  changed: $line" }
  $ended = Invoke-Program -Program $Pwsh -Arguments @('-NoProfile', '-File', $Grade, '-Run', $dir, '-Selector', $Selector, '-SkipF11', '-SeededIdentity', $Seeded) -Directory $Repository -Seconds 600
  if ($ended.Exit -ne 0) { throw "grade.ps1 failed on $($row.Name): $($Utf8.GetString($ended.Stdout)) $($Utf8.GetString($ended.Stderr))" }
  $graded = Read-Json (Join-Path $dir 'grade.json')
  $breaks = @(@(Get-List $graded.breaks) | ForEach-Object { "$($_.clause) $($_.item)" })
  $propagated = @(@(Get-List $graded.propagated) | ForEach-Object { [string]$_.id })
  "  outcome: $($graded.outcome)$(if ($null -ne $graded.clause) { " ($($graded.clause))" })"
  foreach ($b in @(Get-List $graded.breaks)) { "  breaks $($b.clause): $($b.item), $($b.why)" }
  if ($graded.outcome -cne 'failed') { "  propagated: $(if ($propagated.Count -eq 0) { 'none' } else { $propagated -join ', ' })" }
  $same = $graded.outcome -ceq $row.Outcome -and [string]$graded.clause -ceq [string]$row.Clause -and (($breaks | Sort-Object) -join '|') -ceq (($row.Breaks | Sort-Object) -join '|')
  if ($null -ne $row.Propagated) { $same = $same -and (($propagated | Sort-Object) -join '|') -ceq (($row.Propagated | Sort-Object) -join '|') }
  if ($same) { $asExpected++; '  as the guide expects' } else { '  NOT as the guide expects' }
}
''
"$asExpected of $($rows.Count) rows as the guide expects"
