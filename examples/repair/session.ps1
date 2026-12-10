<#
.SYNOPSIS
The relay of the M3 repair scenario: "The run" of the registration.

.DESCRIPTION
Sends a message to a source of lines, receives a completion, gives it to the
wrapper (run.ps1), and sends the wrapper's reply as the next message, bytes
unchanged, until DONE, the fortieth line, or a provider failure whose retry
failed; then runs the grader's commands in the registered order (check;
test of the failing selector; test; the index query) and takes the final
listing. It keeps, per turn, the message sent, the completion, the model
identifier, and the usage, under turns/<k>/ of the run's directory.

  pwsh -NoProfile -File examples/repair/session.ps1 -Run <dir> -Lines <file> -Selector <selector>

takes the completions from a file of prepared lines, one per turn (the
reference sequence and controls 5, 6, and 7).

  pwsh -NoProfile -File examples/repair/session.ps1 -Run <dir> -Client -Selector <selector> [-Commit <seeded commit> -Source examples/repair/seeded]

takes them from the registered client call of "The runner". When the run's
directory does not exist it is made first from -Commit and -Source ("The
run", 1). The same command continues a run that was stopped between two
turns.

  pwsh -NoProfile -File examples/repair/session.ps1 -Run <dir> -Probe -SystemPromptFile <file> [-ExpectModel <model>]

proves the client call without the scenario: two turns, "say one" and "say
what you said before", with a neutral system prompt (the registered one is
refused), each audited; then the probe's working directory and session
record are deleted.

Every run directory is under target/, which the repository ignores; the
client's event stream and session record are kept there and never
committed.
#>
[CmdletBinding()]
param(
  [Parameter(Mandatory)][string]$Run,
  [Parameter(ParameterSetName = 'Lines', Mandatory)][string]$Lines,
  [Parameter(ParameterSetName = 'Client', Mandatory)][switch]$Client,
  [Parameter(ParameterSetName = 'Lines', Mandatory)]
  [Parameter(ParameterSetName = 'Client', Mandatory)][string]$Selector,
  [Parameter(ParameterSetName = 'Lines')]
  [Parameter(ParameterSetName = 'Client')][string]$Commit = '',
  [Parameter(ParameterSetName = 'Lines')]
  [Parameter(ParameterSetName = 'Client')][string]$Source = '',
  [string]$Vibra = '',
  [Parameter(ParameterSetName = 'Probe', Mandatory)][switch]$Probe,
  [Parameter(ParameterSetName = 'Probe', Mandatory)][string]$SystemPromptFile,
  [Parameter(ParameterSetName = 'Probe')][string]$ExpectModel = ''
)

. (Join-Path $PSScriptRoot 'common.ps1')

$Registration = Read-Registration
$Paths = Get-RunPaths $Run
$Pwsh = (Get-Process -Id $PID).Path
$Wrapper = Join-Path $PSScriptRoot 'run.ps1'
$SessionFile = Join-Path $Paths.Run 'session.json'
$Turns = Join-Path $Paths.Run 'turns'

function Invoke-Wrapper([string[]]$Arguments) {
  $ended = Invoke-Program -Program $Pwsh -Arguments (@('-NoProfile', '-File', $Wrapper, '-Run', $Paths.Run) + $Arguments) -Directory $Repository -Seconds 3600
  $out = $Utf8.GetString($ended.Stdout).Trim()
  if ($ended.Exit -ne 0) { throw "the wrapper failed ($($Arguments -join ' ')): $out $($Utf8.GetString($ended.Stderr))" }
  return $out
}

# ---------------------------------------------------------------------------
# The client ("The runner").

function Get-ClientPath { return (Get-Command 'claude' -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source }

# Every variable whose name begins with CLAUDE is removed; then the output cap.
function Get-ClientEnvironment {
  $environment = @{}
  foreach ($entry in [Environment]::GetEnvironmentVariables().GetEnumerator()) {
    $name = [string]$entry.Key
    if ($name.StartsWith('CLAUDE')) { continue }
    $environment[$name] = [string]$entry.Value
  }
  $environment[$Registration.OutputCapVariable] = "$($Registration.OutputCap)"
  return $environment
}

# The registered vector: --session-id on the first turn, --resume after.
function Get-ClientVector([string]$Uuid, [string]$PromptFile, [bool]$First) {
  $vector = [Collections.Generic.List[string]]::new()
  foreach ($argument in $Registration.RunnerVector[1..($Registration.RunnerVector.Count - 1)]) {
    $value = $argument.Replace('<UUID>', $Uuid).Replace('<FILE>', $PromptFile)
    if (-not $First -and $value -ceq '--session-id') { $value = '--resume' }
    $vector.Add($value)
  }
  return , [string[]]$vector.ToArray()
}

function Get-WorkingDirectory([string]$Uuid) { return Join-Path $env:PUBLIC "vibra-repair\$Uuid" }

function Get-SessionRecords([string]$Uuid) {
  $projects = Join-Path ([Environment]::GetFolderPath('UserProfile')) '.claude\projects'
  if (-not (Test-Path -LiteralPath $projects)) { return }
  Get-ChildItem -LiteralPath $projects -Directory | ForEach-Object { Join-Path $_.FullName "$Uuid.jsonl" } | Where-Object { Test-Path -LiteralPath $_ }
}

# One call of the client and the audit of "The runner".
function Invoke-ClientCall([string]$Uuid, [string]$PromptFile, [byte[]]$PromptBytes, [bool]$First, [byte[]]$Message, [string]$Model, [string]$Keep) {
  $directory = Get-WorkingDirectory $Uuid
  if (@(Get-ChildItem -LiteralPath $directory -Force).Count -ne 0) { throw "the working directory $directory is not empty before the call" }
  $vector = Get-ClientVector $Uuid $PromptFile $First
  $ended = Invoke-Program -Program (Get-ClientPath) -Arguments $vector -Stdin $Message -Environment (Get-ClientEnvironment) -Directory $directory -Seconds $Registration.TurnSeconds
  $null = New-Item -ItemType Directory -Force -Path $Keep
  Write-Bytes (Join-Path $Keep 'events.jsonl') $ended.Stdout
  Write-Bytes (Join-Path $Keep 'stderr.txt') $ended.Stderr
  $events = foreach ($line in $Utf8.GetString($ended.Stdout).Split("`n")) {
    if ($line.Trim() -eq '') { continue }
    try { ConvertFrom-JsonText $line } catch { [ordered]@{ type = 'unreadable' } }
  }
  $events = @($events)
  $init = @($events | Where-Object { $_.type -ceq 'system' -and $_['subtype'] -ceq 'init' }) | Select-Object -First 1
  $result = @($events | Where-Object { $_.type -ceq 'result' }) | Select-Object -Last 1
  $checks = [Collections.Generic.List[object]]::new()
  function Add-Check([string]$Name, [bool]$Holds, [string]$Seen) { $checks.Add([ordered]@{ check = $Name; holds = $Holds; seen = $Seen }) }

  # The init event.
  if ($null -eq $init) { Add-Check 'init: present' $false 'no init event' }
  else {
    Add-Check 'init: model' ($init.model -ceq $Model) "model=$($init.model)"
    Add-Check 'init: session_id' ($init.session_id -ceq $Uuid) "session_id=$($init.session_id)"
    foreach ($field in 'tools', 'mcp_servers', 'slash_commands', 'skills') {
      $value = Get-Field $init $field
      Add-Check "init: $field empty" ($null -ne $value -and $value -is [Collections.IList] -and $value.Count -eq 0) "$field=$(ConvertTo-JsonLine $value)"
    }
  }
  # The last result event.
  if ($null -eq $result) { Add-Check 'result: present' $false 'no result event' }
  else {
    Add-Check 'result: subtype success' ($result['subtype'] -ceq 'success') "subtype=$($result['subtype'])"
    Add-Check 'result: is_error false' ($result['is_error'] -eq $false) "is_error=$($result['is_error'])"
  }
  # The session record: its api-request-shape entry holds no tool, and its
  # system texts are exactly two, the client's one line and the prompt.
  $records = @(Get-SessionRecords $Uuid)
  if ($records.Count -ne 1) { Add-Check 'record: one session record' $false "$($records.Count) records" }
  else {
    Copy-Item -LiteralPath $records[0] -Destination (Join-Path $Keep 'session.jsonl') -Force
    $shapes = @(foreach ($line in (Read-Text $records[0]).Split("`n")) {
        if ($line.Trim() -eq '') { continue }
        $entry = ConvertFrom-JsonText $line
        if ($entry['type'] -ceq 'api-request-shape') { $entry }
      })
    Add-Check 'record: api-request-shape entry' ($shapes.Count -ge 1) "$($shapes.Count) entries"
    foreach ($shape in $shapes) {
      $tools = Get-Field $shape 'shape' 'tools'
      Add-Check 'record: no tool' ($null -eq $tools -or @($tools).Count -eq 0) "tools=$(@($tools).Count)"
      $system = @(Get-List (Get-Field $shape 'shape' 'system'))
      $texts = @($system | ForEach-Object { [string]$_['text'] })
      $twoTexts = $texts.Count -eq 2
      Add-Check 'record: two system texts' $twoTexts "$($texts.Count) texts"
      if ($twoTexts) {
        Add-Check "record: the client's one line" (-not $texts[0].Contains("`n") -and $texts[0] -ne '') "first text: $($texts[0])"
        $promptEqual = [Linq.Enumerable]::SequenceEqual([byte[]]$Utf8.GetBytes($texts[1]), [byte[]]$PromptBytes)
        Add-Check 'record: the system prompt byte for byte' $promptEqual "second text: $($Utf8.GetBytes($texts[1]).Length) bytes, sha256 $(Get-Sha256Hex $Utf8.GetBytes($texts[1]))"
      }
    }
  }
  # The working directory.
  $left = @(Get-ChildItem -LiteralPath $directory -Force).Count
  Add-Check 'working directory: empty' ($left -eq 0) "$left entries"

  $completion = $null
  if ($null -ne $result -and $result.Contains('result') -and $result['result'] -is [string]) { $completion = [string]$result['result'] }
  $reason = ''
  if ($ended.TimedOut) { $reason = "did not end within $($Registration.TurnSeconds) seconds" }
  elseif ($ended.Exit -ne 0) { $reason = "the client exited with $($ended.Exit)" }
  elseif ($null -ne $result -and $result['is_error'] -eq $true) { $reason = 'the client reported an error' }
  elseif ($null -eq $completion) { $reason = 'no completion came back' }
  elseif (@($checks | Where-Object { -not $_.holds }).Count -gt 0) { $reason = 'the audit failed: ' + (@($checks | Where-Object { -not $_.holds } | ForEach-Object { $_.check }) -join '; ') }
  $audit = [ordered]@{
    reason = $reason; exit = $ended.Exit; seconds = $ended.Seconds; checks = @($checks)
    model = if ($null -ne $init) { $init.model } else { $null }
    clientVersion = if ($null -ne $init) { Get-Field $init 'claude_code_version' } else { $null }
    usage = if ($null -ne $result) { Get-Field $result 'usage' } else { $null }
    modelUsage = if ($null -ne $result) { Get-Field $result 'modelUsage' } else { $null }
    vector = @('claude') + $vector
  }
  Write-Json (Join-Path $Keep 'audit.json') $audit
  return [pscustomobject]@{ Ok = ($reason -eq ''); Reason = $reason; Completion = $completion; Audit = $audit }
}

function Write-Audit($Call, [string]$Label) {
  "$Label`: $(if ($Call.Ok) { 'ok' } else { "provider failure: $($Call.Reason)" })"
  foreach ($check in $Call.Audit.checks) { "  $(if ($check.holds) { 'holds' } else { 'FAILS' })  $($check.check)  ($($check.seen))" }
}

# ---------------------------------------------------------------------------
# The probe.

if ($PSCmdlet.ParameterSetName -eq 'Probe') {
  $promptBytes = [IO.File]::ReadAllBytes([IO.Path]::GetFullPath($SystemPromptFile, (Get-Location).Path))
  $registered = $Registration.PromptDigests['the system prompt']
  if ((Get-Sha256Hex $promptBytes) -ceq $registered.Sha) { throw 'the probe never runs with the registered system prompt' }
  if ($Registration.Text.Contains($Utf8.GetString($promptBytes).Trim())) { throw 'the probe system prompt is a text of the registration' }
  if ($ExpectModel -eq '') { $ExpectModel = $Registration.Model }
  if (Test-Path -LiteralPath $Paths.Run) { throw "the probe's directory $($Paths.Run) exists" }
  $null = New-Item -ItemType Directory -Force -Path $Paths.Run
  $promptFile = Join-Path $Paths.Run 'probe-system.txt'
  Write-Bytes $promptFile $promptBytes
  $uuid = [guid]::NewGuid().ToString()
  $directory = Get-WorkingDirectory $uuid
  $null = New-Item -ItemType Directory -Force -Path $directory
  try {
    "probe session $uuid; audit expects the model $ExpectModel"
    $messages = 'say one', 'say what you said before'
    for ($k = 1; $k -le 2; $k++) {
      $call = Invoke-ClientCall $uuid $promptFile $promptBytes ($k -eq 1) $Utf8.GetBytes($messages[$k - 1]) $ExpectModel (Join-Path $Paths.Run "turn$k")
      "turn $k, message '$($messages[$k - 1])': completion $(ConvertTo-JsonLine $call.Completion); client $($call.Audit.clientVersion)"
      "  " + (ConvertTo-JsonLine (@('claude') + (Get-ClientVector $uuid '<FILE>' ($k -eq 1))))
      Write-Audit $call "turn $k"
    }
  }
  finally {
    foreach ($record in @(Get-SessionRecords $uuid)) {
      $project = Split-Path -Parent $record
      Remove-Item -LiteralPath $record -Force
      $sidecar = Join-Path $project $uuid
      if (Test-Path -LiteralPath $sidecar) { Remove-Item -LiteralPath $sidecar -Recurse -Force }
      if (@(Get-ChildItem -LiteralPath $project -Force).Count -eq 0) { Remove-Item -LiteralPath $project -Force }
    }
    Remove-Item -LiteralPath $directory -Recurse -Force
    $parent = Split-Path -Parent $directory
    if (@(Get-ChildItem -LiteralPath $parent -Force).Count -eq 0) { Remove-Item -LiteralPath $parent -Force }
    "deleted: the working directory and the session record of $uuid"
  }
  exit 0
}

# ---------------------------------------------------------------------------
# The run.

# 1. The copy, provisioned, with its baseline listing and baseline index.
if (-not (Test-Path -LiteralPath $Paths.State)) {
  if ($Commit -eq '' -or $Source -eq '') { throw "the run's directory has no copy; give -Commit and -Source" }
  $newArguments = @('-New', '-Commit', $Commit, '-Source', $Source)
  if ($Vibra -ne '') { $newArguments += @('-Vibra', $Vibra) }
  Invoke-Wrapper $newArguments
}
if (-not (Test-Path -LiteralPath (Join-Path $Paths.Listings 'baseline.json'))) { Invoke-Wrapper @('-Listing', 'baseline') }
if (-not (Test-Path -LiteralPath (Join-Path $Paths.Grader 'baselineIndex.json'))) { Invoke-Wrapper @('-Grader', 'baselineIndex') }

$source = if ($PSCmdlet.ParameterSetName -eq 'Client') { 'client' } else { 'lines' }
if (Test-Path -LiteralPath $SessionFile) {
  $session = Read-Json $SessionFile
  if ($session.source -cne $source) { throw "the run was started with $($session.source) and not $source" }
  if ($session.selector -cne $Selector) { throw 'the run was started with another selector' }
}
else {
  $session = [ordered]@{ source = $source; selector = $Selector; uuid = $null; ended = $null; turns = 0; retried = @() }
  if ($source -eq 'client') { $session.uuid = [guid]::NewGuid().ToString() }
  Write-Json $SessionFile $session
}

$preparedLines = $null
if ($source -eq 'lines') {
  $preparedLines = (Read-Text ([IO.Path]::GetFullPath($Lines, (Get-Location).Path))).Split("`n")
  if ($preparedLines[-1] -eq '') { $preparedLines = $preparedLines[0..($preparedLines.Count - 2)] }
}

# 2. The system prompt's bytes, checked against Digests, and the working
# directory.
if ($source -eq 'client') {
  $promptBytes = Get-SystemPrompt $Registration
  $promptFile = Join-Path $Paths.Run 'system-prompt.txt'
  if (-not (Test-Path -LiteralPath $promptFile)) { Write-Bytes $promptFile $promptBytes }
  if ((Get-Sha256Hex ([IO.File]::ReadAllBytes($promptFile))) -cne $Registration.PromptDigests['the system prompt'].Sha) { throw 'the system prompt file is not the registered prompt' }
  $directory = Get-WorkingDirectory $session.uuid
  if ($session.turns -eq 0 -and -not (Test-Path -LiteralPath $directory)) { $null = New-Item -ItemType Directory -Force -Path $directory }
}

function Get-WrapperState { return Read-Json $Paths.State }

# 3. For each completion: the line to the wrapper, the reply as the next
# message.
while ($null -eq $session.ended) {
  $k = [int]$session.turns + 1
  $turn = Join-Path $Turns "$k"
  $null = New-Item -ItemType Directory -Force -Path $turn
  $wrapperState = Get-WrapperState
  [byte[]]$message = $Utf8.GetBytes($Selector)
  if ($k -gt 1) { $message = [IO.File]::ReadAllBytes((Join-Path $Turns "$($k - 1)/reply.bin")) }
  $completionPath = Join-Path $turn 'completion.txt'
  $recordPath = Join-Path $turn 'turn.json'
  if ([int]$wrapperState.lines -ge $Registration.LineBudget) {
    # The amendment of the integrator: the reply to the fortieth line is
    # sent, as one more call, audited and retried like any turn; the
    # completion that comes back is kept, marked as received after the end,
    # and never given to the wrapper. A prepared line after the fortieth is
    # kept the same way and not run.
    Write-Bytes (Join-Path $turn 'message.bin') $message
    $record = [ordered]@{ turn = $k; source = $source; receivedAfterEnd = $true; model = $null; usage = $null; linesBefore = [int]$wrapperState.lines }
    if ($source -eq 'lines') {
      if ($k -le $preparedLines.Count) { Write-Bytes $completionPath $Utf8.GetBytes($preparedLines[$k - 1]) }
    }
    else {
      $calls = @()
      $call = Invoke-ClientCall $session.uuid $promptFile $promptBytes ($k -eq 1) $message $Registration.Model (Join-Path $turn 'call1')
      $calls += $call.Audit
      if (-not $call.Ok) {
        $session.retried = @($session.retried) + @("turn $k`: $($call.Reason)")
        $call = Invoke-ClientCall $session.uuid $promptFile $promptBytes ($k -eq 1) $message $Registration.Model (Join-Path $turn 'call2')
        $calls += $call.Audit
      }
      $record.calls = $calls.Count; $record.model = $call.Audit.model; $record.clientVersion = $call.Audit.clientVersion
      $record.usage = $call.Audit.usage; $record.modelUsage = $call.Audit.modelUsage
      $record.failure = if ($call.Ok) { $null } else { $call.Reason }
      if ($null -ne $call.Completion) { Write-Bytes $completionPath $Utf8.GetBytes($call.Completion) }
    }
    Write-Json $recordPath $record
    $session.turns = $k; $session.ended = 'commandBudget'
    Write-Json $SessionFile $session
    "turn $k`: the reply to line $($Registration.LineBudget) was relayed; the completion is kept as received after the end"
    break
  }
  if (-not (Test-Path -LiteralPath $recordPath)) {
    Write-Bytes (Join-Path $turn 'message.bin') $message
    if ($source -eq 'lines') {
      if ($k -gt $preparedLines.Count) { throw "the prepared lines end at turn $($k - 1) without DONE" }
      Write-Bytes $completionPath $Utf8.GetBytes($preparedLines[$k - 1])
      $record = [ordered]@{ turn = $k; source = 'lines'; model = $null; usage = $null; linesBefore = [int]$wrapperState.lines }
    }
    else {
      $calls = @()
      $call = Invoke-ClientCall $session.uuid $promptFile $promptBytes ($k -eq 1) $message $Registration.Model (Join-Path $turn 'call1')
      $calls += $call.Audit
      if (-not $call.Ok) {
        # One retry, at once, with the same command line and the same message.
        $session.retried = @($session.retried) + @("turn $k`: $($call.Reason)")
        $call = Invoke-ClientCall $session.uuid $promptFile $promptBytes ($k -eq 1) $message $Registration.Model (Join-Path $turn 'call2')
        $calls += $call.Audit
      }
      $record = [ordered]@{
        turn = $k; source = 'client'; calls = $calls.Count; model = $call.Audit.model; clientVersion = $call.Audit.clientVersion
        usage = $call.Audit.usage; modelUsage = $call.Audit.modelUsage; linesBefore = [int]$wrapperState.lines
        failure = if ($call.Ok) { $null } else { $call.Reason }
      }
      if (-not $call.Ok) {
        Write-Json $recordPath $record
        $session.turns = $k; $session.ended = 'providerFailure'
        Write-Json $SessionFile $session
        "turn $k`: provider failure after one retry ($($call.Reason)); the run has ended"
        break
      }
      Write-Bytes $completionPath $Utf8.GetBytes($call.Completion)
    }
    Write-Json $recordPath $record
  }
  $record = Read-Json $recordPath
  # The wrapper, unless it already took this completion before a stop.
  $wrapperState = Get-WrapperState
  if ([int]$wrapperState.lines -eq [int]$record.linesBefore -and $null -eq $wrapperState.ended) {
    $said = Invoke-Wrapper @('-Completion', $completionPath, '-Reply', (Join-Path $turn 'reply.bin'))
  }
  else { $said = if ($null -ne $wrapperState.ended) { 'done' } else { 'taken before the stop' } }
  "turn $k`: $said"
  $session.turns = $k
  if ($said -ceq 'done') { $session.ended = 'done' }
  Write-Json $SessionFile $session
}

# 4. The grader's commands, in the registered order, and the final listing.
foreach ($step in @(
    @{ Name = 'check'; File = 'check.json'; Arguments = @('-Grader', 'check') },
    @{ Name = 'testSelector'; File = 'testSelector.json'; Arguments = @('-Grader', 'testSelector', '-Selector', $Selector) },
    @{ Name = 'test'; File = 'test.json'; Arguments = @('-Grader', 'test') },
    @{ Name = 'finalIndex'; File = 'finalIndex.json'; Arguments = @('-Grader', 'finalIndex') }
  )) {
  if (-not (Test-Path -LiteralPath (Join-Path $Paths.Grader $step.File))) { Invoke-Wrapper $step.Arguments }
}
if (-not (Test-Path -LiteralPath (Join-Path $Paths.Listings 'final.json'))) { Invoke-Wrapper @('-Listing', 'final') }

if ($source -eq 'client') {
  $directory = Get-WorkingDirectory $session.uuid
  if (Test-Path -LiteralPath $directory) { Remove-Item -LiteralPath $directory -Recurse -Force }
}
"the run has ended: $($session.ended); $($session.turns) turns"
exit 0
