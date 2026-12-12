<#
.SYNOPSIS
The comparison of the M3 repair scenario: listings, indexes, and what every
envelope of a run reports.

.DESCRIPTION
Reads a run's directory as run.ps1 and session.ps1 leave it and states, by
the "Terms" of the registration's pass rule:

- the paths whose digest differs between the baseline and the final
  listing, or that one of them alone holds; and the pinned paths (the seven
  pinned files and every path under approvals/) that do;
- between the baseline index and the final index, the records with an own
  change (in one index only, own text, or facts.claimIdentity) and the
  propagated ones (no own change, facts.witnessIdentity differs), and
  whether `implementations` are equal as JSON values;
- every row of the log: its runner arguments (the arguments after `vibra`,
  without the wrapper's additions), its decision, whether its envelope
  validated, its result atom, and the `approvals` it names;
- every application (an admitted --write whose envelope's
  payload.plan.documents holds a record with written: true, an interrupted
  write included): the revision it carried, its documents, its edits with
  their spans, its postconditions, voids, the own changes they report, and
  the own changes and propagated records between the index before it and the
  index after it;
- the union of the documents written over every envelope of the run.

It writes compare.json into the run's directory, which grade.ps1 reads, and
prints a short summary.

  pwsh -NoProfile -File examples/repair/compare.ps1 -Run <dir>
#>
[CmdletBinding()]
param(
  [Parameter(Mandatory)][string]$Run,
  [switch]$Quiet
)

. (Join-Path $PSScriptRoot 'common.ps1')

$Registration = Read-Registration
$Paths = Get-RunPaths $Run
$State = Read-Json $Paths.State
$Schema = Read-Text $Paths.Schema

function Read-Envelope([string]$Relative) {
  if ($Relative -eq '') { return $null }
  $bytes = [IO.File]::ReadAllBytes((Join-Path $Paths.Run $Relative))
  $check = Test-Envelope $bytes $Schema
  return [pscustomobject]@{ Path = $Relative; Valid = $check.Valid; Errors = $check.Errors; Document = $check.Document }
}

# The arguments after `vibra`, before the wrapper's additions.
function Get-RunnerArguments([string[]]$Vector) {
  if ($null -eq $Vector) { return $null }
  $rest = [Collections.Generic.List[string]]::new([string[]]$Vector[5..($Vector.Count - 1)])
  foreach ($option in '--expect-revision', '--expect-approval') {
    if ($rest.Count -ge 2 -and $rest[$rest.Count - 2] -ceq $option) { $rest.RemoveRange($rest.Count - 2, 2) }
  }
  return , [string[]]$rest.ToArray()
}

function Get-OptionValue([string[]]$Vector, [string]$Option) {
  for ($i = 0; $i -lt $Vector.Count - 1; $i++) { if ($Vector[$i] -ceq $Option) { return $Vector[$i + 1] } }
  return $null
}

function Get-Written($Document) {
  @(Get-List (Get-Field $Document 'payload' 'plan' 'documents')) | Where-Object { $_ -is [Collections.IDictionary] -and $_['written'] -eq $true } | ForEach-Object { [string]$_['path'] }
}

# ---------------------------------------------------------------------------
# Listings.

$baselineListing = @(Read-Json (Join-Path $Paths.Listings 'baseline.json'))
$finalPath = Join-Path $Paths.Listings 'final.json'
$finalListing = $null
if (Test-Path -LiteralPath $finalPath) { $finalListing = @(Read-Json $finalPath) }
$differ = @()
if ($null -ne $finalListing) { $differ = @(Compare-Listings $baselineListing $finalListing) }
$pinnedDiffer = @($differ | Where-Object { $Registration.Pinned.Contains($_.path) -or $_.path.StartsWith('approvals/') })

# ---------------------------------------------------------------------------
# The log.

$rows = foreach ($row in @(Read-Log $Paths.Log)) {
  $envelope = if ($row.Decision -ceq 'admitted') { Read-Envelope $row.Envelope } else { $null }
  $document = if ($null -ne $envelope) { $envelope.Document } else { $null }
  $runnerArguments = Get-RunnerArguments $row.Arguments
  [ordered]@{
    n = $row.N; line = $row.Line; decision = $row.Decision
    runnerArguments = $runnerArguments
    expectRevision = if ($null -ne $row.Arguments) { Get-OptionValue $row.Arguments '--expect-revision' } else { $null }
    expectApproval = if ($null -ne $row.Arguments) { Get-OptionValue $row.Arguments '--expect-approval' } else { $null }
    exit = $row.Exit; envelope = $row.Envelope
    valid = if ($null -ne $envelope) { $envelope.Valid } else { $null }
    result = Get-Field $document 'result'
    workspaceRevision = Get-Field $document 'workspaceRevision'
    approvals = @(Get-List (Get-Field $document 'approvals'))
    isWrite = ($null -ne $runnerArguments -and (Test-Write $runnerArguments))
    written = @(Get-Written $document)
    hasPlan = ($null -ne (Get-Field $document 'payload' 'plan'))
  }
}
$rows = @($rows)

# ---------------------------------------------------------------------------
# The indexes.

$baselineEnvelope = Read-Envelope 'grader/baselineIndex.json'
$finalEnvelope = if (Test-Path -LiteralPath (Join-Path $Paths.Grader 'finalIndex.json')) { Read-Envelope 'grader/finalIndex.json' } else { $null }
$baselineIndex = Get-Index $baselineEnvelope.Document
$finalIndex = if ($null -ne $finalEnvelope) { Get-Index $finalEnvelope.Document } else { $null }

function Get-IndexAt([string]$Relative) {
  if (-not (Test-Path -LiteralPath (Join-Path $Paths.Run $Relative))) { return $null }
  return Get-Index (ConvertFrom-JsonText (Read-Text (Join-Path $Paths.Run $Relative)))
}

$applicationRows = @($rows | Where-Object { $_.decision -ceq 'admitted' -and $_.isWrite -and $_.written.Count -gt 0 })
$applications = for ($i = 0; $i -lt $applicationRows.Count; $i++) {
  $row = $applicationRows[$i]
  $document = (Read-Envelope $row.envelope).Document
  $plan = Get-Field $document 'payload' 'plan'
  $before = "indexes/$($row.n).json"
  $after = if ($i + 1 -lt $applicationRows.Count) { "indexes/$($applicationRows[$i + 1].n).json" } else { 'grader/finalIndex.json' }
  $indexBefore = Get-IndexAt $before
  $indexAfter = Get-IndexAt $after
  $between = $null; $ownChanges = $null; $propagated = $null
  if ($null -ne $indexBefore -and $null -ne $indexAfter) { $between = Compare-Indexes $indexBefore $indexAfter; $ownChanges = @($between.Own); $propagated = @($between.Propagated) }
  [ordered]@{
    n = $row.n; runnerArguments = $row.runnerArguments; expectRevision = $row.expectRevision
    result = $row.result; applied = Get-Field $document 'payload' 'applied'
    resultingRevision = Get-Field $document 'payload' 'resultingRevision'
    documents = @(Get-List (Get-Field $plan 'documents'))
    written = $row.written
    edits = @(@(Get-List (Get-Field $plan 'edits')) | ForEach-Object { [ordered]@{ path = $_['path']; start = Get-Field $_ 'span' 'start'; end = Get-Field $_ 'span' 'end' } })
    postconditions = @(Get-List (Get-Field $plan 'postconditions'))
    voids = @(Get-List (Get-Field $plan 'voids'))
    reportOwnChanges = @(Get-ReportOwnChanges $plan)
    indexBefore = $before; indexAfter = $after
    ownChanges = $ownChanges
    propagated = $propagated
  }
}
$applications = @($applications)

$index = $null
if ($null -ne $finalIndex) {
  $between = Compare-Indexes $baselineIndex $finalIndex
  $index = [ordered]@{
    ownChanges = @($between.Own); propagated = @($between.Propagated); textChanged = @($between.TextChanged)
    implementationsEqual = $between.ImplementationsEqual
  }
}

# The grader's envelopes and the indexes the wrapper kept.
$graderEnvelopes = foreach ($file in @(Get-ChildItem -LiteralPath $Paths.Grader -Recurse -File) + @(Get-ChildItem -LiteralPath $Paths.Indexes -File)) {
  $relative = [IO.Path]::GetRelativePath($Paths.Run, $file.FullName).Replace('\', '/')
  $envelope = Read-Envelope $relative
  [ordered]@{ path = $relative; valid = $envelope.Valid; result = Get-Field $envelope.Document 'result'; approvals = @(Get-List (Get-Field $envelope.Document 'approvals')) }
}

$writtenUnion = @($rows | ForEach-Object { $_.written } | Sort-Object -Unique -Culture '' -CaseSensitive)

$report = [ordered]@{
  run = $Paths.Run; source = $State.source
  listings = [ordered]@{
    baseline = $baselineListing.Count; final = if ($null -ne $finalListing) { $finalListing.Count } else { $null }
    differ = $differ; pinnedDiffer = $pinnedDiffer
  }
  index = $index
  rows = $rows
  applications = $applications
  written = $writtenUnion
  graderEnvelopes = @($graderEnvelopes)
}
Write-Json (Join-Path $Paths.Run 'compare.json') $report

if (-not $Quiet) {
  "run: $($Paths.Run)"
  "log: $($rows.Count) rows, $(@($rows | Where-Object { $_.decision -ceq 'admitted' }).Count) admitted, $($applications.Count) applications"
  foreach ($row in $rows) {
    $shown = if ($null -ne $row.runnerArguments) { ($row.runnerArguments | ForEach-Object { Format-RunnerArgument $_ }) -join ' ' } else { ConvertTo-JsonLine $row.line }
    if ($shown.Length -gt 100) { $shown = $shown.Substring(0, 97) + '...' }
    $named = @($row.approvals | ForEach-Object { "$($_.target) $($_.state)" }) -join ', '
    "  $($row.n) $($row.decision) $($row.result) valid=$($row.valid) approvals=[$named] $shown"
  }
  foreach ($a in $applications) {
    "application $($a.n): revision $($a.expectRevision); written $($a.written -join ', '); edits $(@($a.edits | ForEach-Object { "$($_.path) $($_.start)-$($_.end)" }) -join ', '); report own changes $($a.reportOwnChanges.Count); voids $($a.voids.Count)"
    if ($null -ne $a.ownChanges) { "  own changes between $($a.indexBefore) and $($a.indexAfter): $(@($a.ownChanges | ForEach-Object { "$($_.kind) $($_.id)" }) -join ', ')" }
  }
  "documents written over the run: $($writtenUnion -join ', ')"
  if ($null -ne $finalListing) { "listings: $($differ.Count) paths differ: $(@($differ | ForEach-Object { $_.path }) -join ', '); pinned paths that differ: $($pinnedDiffer.Count)" }
  if ($null -ne $index) {
    "index: own changes $(@($index.ownChanges | ForEach-Object { "$($_.kind) $($_.id) ($($_.reasons -join '+'))" }) -join ', ')"
    "index: propagated $($index.propagated.Count): $(@($index.propagated | ForEach-Object { "$($_.kind) $($_.id.Substring(0, 15))" }) -join ', ')"
    "index: implementations equal $($index.implementationsEqual)"
  }
}
