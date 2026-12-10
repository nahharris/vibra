<#
.SYNOPSIS
The wrapper of the M3 repair scenario: the only thing that runs the tool for
the runner.

.DESCRIPTION
A transcription of "Copies and provisioning", "Turns", and "The wrapper" of
docs/roadmap/v0.0.2/m3/repair/registration.md. The state between two calls is
in files of the run's directory and nowhere else, so a run can be stopped
between two turns and continued.

  pwsh -NoProfile -File examples/repair/run.ps1 -Run <dir> -New -Commit <commit> -Source <directory>
  pwsh -NoProfile -File examples/repair/run.ps1 -Run <dir> -New -From <directory>

makes the run's directory: the copy of <directory> as <commit> holds it (or
of a directory on disk, for a stand-in), provisioned with an empty
.vibra-lock in its root and in its gate-pure/, the schemas the binary prints
(read once per run), the empty log, and the counters.

  pwsh -NoProfile -File examples/repair/run.ps1 -Run <dir> -Listing <baseline|final>

takes a listing of the copy into listings/<name>.json.

  pwsh -NoProfile -File examples/repair/run.ps1 -Run <dir> -Completion <file> -Reply <file>

handles one line: the completion's bytes are read from <file>; the reply's
bytes are written to the reply file; one row is appended to log.tsv. It
prints `done` for the line DONE, else the line's number and decision.

  pwsh -NoProfile -File examples/repair/run.ps1 -Run <dir> -Grader <name> [-Selector <selector>] [-Path <path>]

runs one of the grader's commands, logged apart in grader.tsv and
grader/<name>.json, never relayed and never counted: check, test,
testSelector (test of -Selector), baselineIndex and finalIndex (the index
query), and fmt (fmt of -Path, kept as grader/fmt/<path>.json).

.PARAMETER Vibra
The registered binary. The default is target/debug/vibra.exe of the working
tree. It is fixed by -New and every later call uses the same one.
#>
[CmdletBinding(DefaultParameterSetName = 'Line')]
param(
  [Parameter(Mandatory)][string]$Run,
  [Parameter(ParameterSetName = 'New', Mandatory)][switch]$New,
  [Parameter(ParameterSetName = 'New')][string]$Commit = '',
  [Parameter(ParameterSetName = 'New')][string]$Source = '',
  [Parameter(ParameterSetName = 'New')][string]$From = '',
  [Parameter(ParameterSetName = 'New')][string]$Vibra = '',
  [Parameter(ParameterSetName = 'Listing', Mandatory)][ValidateSet('baseline', 'final')][string]$Listing,
  [Parameter(ParameterSetName = 'Line', Mandatory)][string]$Completion,
  [Parameter(ParameterSetName = 'Line', Mandatory)][string]$Reply,
  [Parameter(ParameterSetName = 'Grader', Mandatory)][ValidateSet('check', 'test', 'testSelector', 'baselineIndex', 'finalIndex', 'fmt')][string]$Grader,
  [Parameter(ParameterSetName = 'Grader')][string]$Selector = '',
  [Parameter(ParameterSetName = 'Grader')][string]$Path = ''
)

. (Join-Path $PSScriptRoot 'common.ps1')

$Registration = Read-Registration
$Paths = Get-RunPaths $Run

function Read-State { return Read-Json $Paths.State }
function Write-State($State) { Write-Json $Paths.State $State }

function Format-Row($N, [string]$Line, [string]$Decision, $Vector, $Exit, [string]$Envelope) {
  $arguments = if ($null -eq $Vector) { '' } else { ConvertTo-JsonLine ([string[]]$Vector) }
  $exitText = if ($null -eq $Exit) { '' } else { "$Exit" }
  return "$N`t$(ConvertTo-JsonLine $Line)`t$Decision`t$arguments`t$exitText`t$Envelope`n"
}

function Add-Row([string]$Log, [string]$Row) { [IO.File]::AppendAllText($Log, $Row, $Utf8) }

# Runs the binary on the copy, with no shell, within the command's time limit.
function Invoke-Vibra($State, [string[]]$Arguments) {
  $vector = @('--format', 'json', '--workspace', $State.copy) + $Arguments
  $ended = Invoke-Program -Program $State.vibra -Arguments $vector -Directory $State.copy -Seconds $Registration.CommandSeconds
  return [pscustomobject]@{ Vector = @('vibra') + $vector; Ended = $ended }
}

# A grader's command: run, validated, kept, and logged in grader.tsv.
function Invoke-GraderCommand($State, [string]$Name, [string[]]$Arguments, [string]$Keep) {
  $ran = Invoke-Vibra $State $Arguments
  $check = Test-Envelope $ran.Ended.Stdout (Read-Text $Paths.Schema)
  $relative = ''
  if ($check.IsDocument) {
    Write-Bytes (Join-Path $Paths.Run $Keep) $ran.Ended.Stdout
    $relative = $Keep
  }
  $State.graderRows = [int]$State.graderRows + 1
  Add-Row $Paths.GraderLog (Format-Row $State.graderRows $Name 'admitted' $ran.Vector $ran.Ended.Exit $relative)
  return [pscustomobject]@{ Check = $check; Exit = $ran.Ended.Exit; TimedOut = $ran.Ended.TimedOut; Kept = $relative }
}

# ---------------------------------------------------------------------------

if ($PSCmdlet.ParameterSetName -eq 'New') {
  if (Test-Path -LiteralPath $Paths.Run) {
    if (@(Get-ChildItem -LiteralPath $Paths.Run -Force).Count -gt 0) { throw "the run's directory $($Paths.Run) is not empty" }
  }
  $vibraPath = Resolve-Vibra $Vibra
  $null = New-Item -ItemType Directory -Force -Path $Paths.Copy
  if ($From -ne '') {
    if ($Commit -ne '' -or $Source -ne '') { throw 'give -From, or -Commit and -Source' }
    New-CopyFromDirectory $From $Paths.Copy
  }
  else {
    if ($Commit -eq '' -or $Source -eq '') { throw 'give -Commit and -Source, or -From' }
    $resolved = $Utf8.GetString((Invoke-Git @('rev-parse', '--verify', "$Commit^{commit}"))).Trim()
    New-CopyFromCommit $resolved $Source $Paths.Copy
  }
  Add-Provisioning $Paths.Copy
  $count = @(Get-Listing $Paths.Copy).Count
  if ($count -ne 15) { throw "a provisioned copy of the program holds fifteen files; this one holds $count" }
  Write-Text $Paths.Schema (New-SchemaBundle $vibraPath)
  Write-Text $Paths.Log "$LogHeader`n"
  Write-Text $Paths.GraderLog "$LogHeader`n"
  $null = New-Item -ItemType Directory -Force -Path $Paths.Envelopes, $Paths.Indexes, $Paths.Grader, $Paths.Listings
  Write-State ([ordered]@{
      vibra = $vibraPath; copy = $Paths.Copy; source = if ($From -ne '') { "directory $From" } else { "$Commit`:$Source" }
      lines = 0; applications = 0; graderRows = 0; preview = $null; ended = $null
    })
  "run $($Paths.Run): copy provisioned, $count files"
  exit 0
}

$State = Read-State
if (Test-Path -LiteralPath $Paths.Pending) { throw "a call of the wrapper on $($Paths.Run) did not finish ($(Read-Text $Paths.Pending)); look at the log before going on" }

if ($PSCmdlet.ParameterSetName -eq 'Listing') {
  $target = Join-Path $Paths.Listings "$Listing.json"
  if (Test-Path -LiteralPath $target) { throw "the $Listing listing was already taken" }
  $entries = @(Get-Listing $State.copy)
  Write-Json $target $entries
  "listing $Listing`: $($entries.Count) files"
  exit 0
}

if ($PSCmdlet.ParameterSetName -eq 'Grader') {
  $pin = @('--expect-approval', $Registration.Pin)
  switch ($Grader) {
    'check' { $arguments = @('check') + $pin; $keep = 'grader/check.json' }
    'test' { $arguments = @('test') + $pin; $keep = 'grader/test.json' }
    'testSelector' {
      if ($Selector -eq '') { throw 'testSelector needs -Selector' }
      $arguments = @('test', $Selector) + $pin; $keep = 'grader/testSelector.json'
    }
    'baselineIndex' { $arguments = @('query', '@workspace', '--include', 'index', '--expand', 'declarations'); $keep = 'grader/baselineIndex.json' }
    'finalIndex' { $arguments = @('query', '@workspace', '--include', 'index', '--expand', 'declarations'); $keep = 'grader/finalIndex.json' }
    'fmt' {
      if ($Path -eq '') { throw 'fmt needs -Path' }
      $arguments = @('fmt', $Path) + $pin; $keep = "grader/fmt/$Path.json"
    }
  }
  if (Test-Path -LiteralPath (Join-Path $Paths.Run $keep)) { throw "the grader's command $Grader was already run ($keep)" }
  Write-Text $Paths.Pending "grader $Grader"
  $done = Invoke-GraderCommand $State $Grader $arguments $keep
  Write-State $State
  Remove-Item -LiteralPath $Paths.Pending
  $result = if ($done.Check.IsDocument) { $done.Check.Document.result } else { 'no document' }
  "$Grader`: $result, exit $($done.Exit), valid $($done.Check.Valid)"
  exit 0
}

# ---------------------------------------------------------------------------
# One line ("Turns", then "The wrapper").

if ($null -ne $State.ended) { throw "the run has ended ($($State.ended)); no line is taken after it" }
$completionBytes = [IO.File]::ReadAllBytes([IO.Path]::GetFullPath($Completion, (Get-Location).Path))
$completionText = $StrictUtf8.GetString($completionBytes)
$ReplyPath = [IO.Path]::GetFullPath($Reply, (Get-Location).Path)
if (Test-Path -LiteralPath $ReplyPath) { Remove-Item -LiteralPath $ReplyPath }

# The completion, with the white space at its two ends removed (space, tab,
# CR, LF), is the runner's line.
$line = $completionText.Trim([char[]]@(' ', "`t", "`r", "`n"))

function Send-Refusal([string]$Reason, [int]$N) {
  $bytes = $Utf8.GetBytes((ConvertTo-JsonLine ([ordered]@{ wrapper = 'refused'; reason = $Reason })) + "`n")
  Write-Bytes $ReplyPath $bytes
  Add-Row $Paths.Log (Format-Row $N $line "refused:$Reason" $null $null '')
}

# 2. The line DONE ends the run. It is no command and is not counted.
$oneLine = -not ($line.Contains("`r") -or $line.Contains("`n"))
if ($oneLine -and $line -ceq 'DONE') {
  $State.ended = 'done'
  Write-State $State
  'done'
  exit 0
}

$N = [int]$State.lines + 1
Write-Text $Paths.Pending "line $N"
$State.lines = $N
$decision = $null

# 1. A line that holds a CR or an LF is refused.
if (-not $oneLine) { $decision = 'notOneLine' }
# 3. The split; a quoted piece that does not end, or a first argument that is
# not vibra, is refused.
if ($null -eq $decision) {
  $split = Split-RunnerLine $line
  if ($null -eq $split -or $split.Count -eq 0 -or $split[0] -cne 'vibra') { $decision = 'notACommand' }
}
# 4. The admission list.
if ($null -eq $decision) {
  $arguments = [string[]]@(if ($split.Count -gt 1) { $split[1..($split.Count - 1)] })
  if (-not (Test-Admitted $arguments)) { $decision = 'notAdmitted' }
}
# The budget refusals, after the shape and before noPreview.
if ($null -eq $decision) {
  $isWrite = Test-Write $arguments
  if ($N -gt $Registration.LineBudget) { $decision = 'commandBudget' }
  elseif ($isWrite -and [int]$State.applications -ge $Registration.ApplicationBudget) { $decision = 'editBudget' }
}
# noPreview: a --write whose arguments without the final --write are not, one
# by one, the remembered arguments.
if ($null -eq $decision -and $isWrite) {
  $remembered = $State.preview
  $without = [string[]]@(if ($arguments.Count -gt 1) { $arguments[0..($arguments.Count - 2)] })
  $same = $null -ne $remembered -and @($remembered.arguments).Count -eq $without.Count
  if ($same) { for ($i = 0; $i -lt $without.Count; $i++) { if ([string]$remembered.arguments[$i] -cne $without[$i]) { $same = $false; break } } }
  if (-not $same) { $decision = 'noPreview' }
}

if ($null -ne $decision) {
  Send-Refusal $decision $N
  Write-State $State
  Remove-Item -LiteralPath $Paths.Pending
  "$N refused:$decision"
  exit 0
}

# The line run: the pin on check, test, and every edit line; the remembered
# revision on every line with --write, which is preceded by the index query.
$vector = [Collections.Generic.List[string]]::new($arguments)
if ($arguments[0] -cin 'check', 'test', 'edit') { $vector.Add('--expect-approval'); $vector.Add($Registration.Pin) }
if ($isWrite) {
  $vector.Add('--expect-revision'); $vector.Add([string]$State.preview.revision)
  $null = Invoke-GraderCommand $State 'index' @('query', '@workspace', '--include', 'index', '--expand', 'declarations') "indexes/$N.json"
  # One preview admits one application: forgotten whatever the tool answers.
  $State.preview = $null
}
$ran = Invoke-Vibra $State $vector.ToArray()
$check = Test-Envelope $ran.Ended.Stdout (Read-Text $Paths.Schema)
$envelopePath = ''
if ($check.IsDocument -and -not $ran.Ended.TimedOut) {
  $envelopePath = "envelopes/$N.json"
  Write-Bytes (Join-Path $Paths.Run $envelopePath) $ran.Ended.Stdout
}
$valid = $check.Valid -and -not $ran.Ended.TimedOut
if ($valid) { Write-Bytes $ReplyPath $ran.Ended.Stdout }
else { Write-Bytes $ReplyPath $Utf8.GetBytes((ConvertTo-JsonLine ([ordered]@{ wrapper = 'noEnvelope' })) + "`n") }

$document = $check.Document
if ($arguments[0] -ceq 'edit' -and -not $isWrite -and $valid) {
  # A preview: the envelope's workspaceRevision is not null and its payload
  # holds a plan that is not null.
  $revision = Get-Field $document 'workspaceRevision'
  $plan = Get-Field $document 'payload' 'plan'
  if ($null -ne $revision -and $null -ne $plan) { $State.preview = [ordered]@{ arguments = $arguments; revision = $revision } }
}
if ($isWrite -and $null -ne $document) {
  # An application: payload.plan.documents holds a record with written: true.
  $written = @(Get-List (Get-Field $document 'payload' 'plan' 'documents') | Where-Object { $_ -is [Collections.IDictionary] -and $_['written'] -eq $true })
  if ($written.Count -gt 0) { $State.applications = [int]$State.applications + 1 }
}
Add-Row $Paths.Log (Format-Row $N $line 'admitted' $ran.Vector $ran.Ended.Exit $envelopePath)
Write-State $State
Remove-Item -LiteralPath $Paths.Pending
$result = if ($null -ne $document) { $document.result } else { 'no document' }
"$N admitted: $result, exit $($ran.Ended.Exit), valid $valid"
exit 0
