<#
.SYNOPSIS
The relay of the M3 repair scenario: "The run" of the registration.

.DESCRIPTION
Sends a message to a source of lines, receives a completion, gives it to the
wrapper (run.ps1), and sends the wrapper's reply as the next message, bytes
unchanged, until DONE, the fortieth line, or a provider failure whose retry
failed; then runs the grader's commands in the registered order (check;
test of the failing selector; test; the index query) and takes the final
listing. It keeps, per turn, under turns/<k>/ of the run's directory: the
message sent (message.bin), each client call (call<i>/), the completion
(completion.txt), the turn's record (turn.json), and the wrapper's reply
(reply.bin).

  pwsh -NoProfile -File examples/repair/session.ps1 -Run <dir> -Lines <file> -Selector <selector>

takes the completions from a file of prepared lines, one per turn (the
reference sequence and controls 5, 6, and 7).

  pwsh -NoProfile -File examples/repair/session.ps1 -Run <dir> -Client -Selector <selector> [-Commit <seeded commit> -Source examples/repair/seeded]

takes them from the registered client call of "The runner". When the run's
directory does not exist it is made first from -Commit and -Source ("The
run", 1).

-MaxTurns <N> relays at most N turns in this call, then stops between two
turns and says the run is not ended. The same command continues a run that
was stopped, wherever it was stopped:

- a client call that was begun and whose end was not seen (the relay was
  stopped during it) is the turn's failed call: any client process of the
  session still running is stopped, and the one retry is made;
- a completion kept and not yet given to the wrapper is given;
- a reply written and not yet sent is sent as the next turn's message.

No completion is given to the wrapper twice, and no reply is sent twice
except as the one retry of a failed call. At the moment of a retry, when the
client's record of the session holds a user message, the retry carries
--resume <UUID>; when it holds none, the record, if there is one, is
removed and the retry carries --session-id <UUID>; in every other respect
it is the same vector and the same message (the registration's second
amendment).

-StopAt callBegun|completionKept|replyWritten [-StopTurn <k>] stops the
relay on purpose at that point of turn k (1 by default), to show the
continuation: callBegun kills the client's process tree -StopDelay seconds
after its init event and exits without seeing the call end.

What it prints is, per turn, one line: the turn's number, the wrapper's
decision, the tool's exit status, the envelope's result atom, the byte
lengths of the completion and of the reply, the usage, and the seconds the
turn took; at the end, what ended the run and the grader's result atoms.
Never a line of the runner, an argument, a subject, a path of the copy, or
a byte of an envelope.

  pwsh -NoProfile -File examples/repair/session.ps1 -Run <dir> -Probe -SystemPromptFile <file> [-ExpectModel <model>]

proves the client call without the scenario: two turns, "say one" and "say
what you said before", with a neutral system prompt (the registered one is
refused), each call audited; then the probe's working directory and session
record are deleted. It takes -StopAt callBegun and continues the same way.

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
  [Parameter(ParameterSetName = 'Lines')]
  [Parameter(ParameterSetName = 'Client')][int]$MaxTurns = 0,
  [string]$Vibra = '',
  [Parameter(ParameterSetName = 'Probe', Mandatory)][switch]$Probe,
  [Parameter(ParameterSetName = 'Probe', Mandatory)][string]$SystemPromptFile,
  [Parameter(ParameterSetName = 'Probe')][string]$ExpectModel = '',
  [ValidateSet('', 'callBegun', 'completionKept', 'replyWritten')][string]$StopAt = '',
  [int]$StopTurn = 1,
  [double]$StopDelay = 0
)

. (Join-Path $PSScriptRoot 'common.ps1')

$Registration = Read-Registration
$Paths = Get-RunPaths $Run
$Pwsh = (Get-Process -Id $PID).Path
$Wrapper = Join-Path $PSScriptRoot 'run.ps1'
$SessionFile = Join-Path $Paths.Run 'session.json'
$Turns = Join-Path $Paths.Run 'turns'

# The wrapper's own output may name a line's result; it is not printed. On a
# failure it is kept in the run's directory, not shown.
function Invoke-Wrapper([string[]]$Arguments) {
  $ended = Invoke-Program -Program $Pwsh -Arguments (@('-NoProfile', '-File', $Wrapper, '-Run', $Paths.Run) + $Arguments) -Directory $Repository -Seconds 3600
  if ($ended.Exit -ne 0) {
    Write-Bytes (Join-Path $Paths.Run 'wrapper-failure.txt') ([byte[]]($ended.Stdout + $Utf8.GetBytes("`n") + $ended.Stderr))
    throw "the wrapper failed (exit $($ended.Exit)); its output is in wrapper-failure.txt of the run's directory"
  }
}

function Stop-Relay([string]$Point, [int]$K) {
  Write-Host "stopped by -StopAt $Point at turn $K; the run is not ended: the same command without -StopAt continues it"
  exit 0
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

# The registered vector, its --session-id written as $Flag.
function Get-ClientVector([string]$Uuid, [string]$PromptFile, [string]$Flag) {
  $vector = [Collections.Generic.List[string]]::new()
  foreach ($argument in $Registration.RunnerVector[1..($Registration.RunnerVector.Count - 1)]) {
    $value = $argument.Replace('<UUID>', $Uuid).Replace('<FILE>', $PromptFile)
    if ($value -ceq '--session-id') { $value = $Flag }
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

# The entries of the session's record, and how many of them are user messages.
function Get-RecordEntries([string]$Path) {
  foreach ($line in (Read-Text $Path).Split("`n")) {
    if ($line.Trim() -eq '') { continue }
    ConvertFrom-JsonText $line
  }
}

# The flag of a call: the first call of the first turn carries --session-id,
# the first call of a later turn --resume. A retry (the registration's
# amendment "the retry of a failed turn"): when the client's record of the
# session holds a user message at the moment of the retry, --resume; when it
# holds none, the record, if there is one, is removed, and --session-id. The
# removed records are counted in the call's begun.json.
function Get-CallFlag([string]$Uuid, [int]$K, [int]$Call) {
  if ($Call -eq 1) {
    $flag = if ($K -eq 1) { '--session-id' } else { '--resume' }
    return [pscustomobject]@{ Flag = $flag; UserMessages = $null; Removed = 0 }
  }
  $records = @(Get-SessionRecords $Uuid)
  $users = 0
  foreach ($record in $records) { $users += @(@(Get-RecordEntries $record) | Where-Object { $_['type'] -ceq 'user' }).Count }
  if ($users -gt 0) { return [pscustomobject]@{ Flag = '--resume'; UserMessages = $users; Removed = 0 } }
  foreach ($record in $records) { Remove-Item -LiteralPath $record -Force }
  return [pscustomobject]@{ Flag = '--session-id'; UserMessages = 0; Removed = $records.Count }
}

# Any client process of the session still running (the relay was stopped
# while it ran) is stopped before the retry; the count is returned.
function Stop-SessionClients([string]$Uuid) {
  $found = @(Get-CimInstance Win32_Process | Where-Object { $_.ProcessId -ne $PID -and $null -ne $_.CommandLine -and $_.CommandLine.Contains($Uuid) })
  foreach ($process in $found) { Stop-Process -Id $process.ProcessId -Force -ErrorAction SilentlyContinue }
  return $found.Count
}

# One call of the client and the audit of "The runner". The call's directory
# holds begun.json before the call, then events.jsonl, stderr.txt,
# session.jsonl, completion.txt, and last audit.json, the call's end.
function Invoke-ClientCall([string]$Uuid, [string]$PromptFile, [byte[]]$PromptBytes, $Choice, [byte[]]$Message, [string]$Model, [string]$Keep, [bool]$StopHere) {
  $directory = Get-WorkingDirectory $Uuid
  if (@(Get-ChildItem -LiteralPath $directory -Force).Count -ne 0) { throw "the client's working directory is not empty before the call" }
  $Flag = $Choice.Flag
  $vector = Get-ClientVector $Uuid $PromptFile $Flag
  $null = New-Item -ItemType Directory -Force -Path $Keep
  Write-Json (Join-Path $Keep 'begun.json') ([ordered]@{ flag = $Flag; recordUserMessages = $Choice.UserMessages; recordsRemoved = $Choice.Removed })
  if ($StopHere) {
    $null = Invoke-Program -Program (Get-ClientPath) -Arguments $vector -Stdin $Message -Environment (Get-ClientEnvironment) -Directory $directory -Seconds $Registration.TurnSeconds -StopOnOutput '"subtype":"init"' -StopDelaySeconds $StopDelay
    return $null
  }
  $ended = Invoke-Program -Program (Get-ClientPath) -Arguments $vector -Stdin $Message -Environment (Get-ClientEnvironment) -Directory $directory -Seconds $Registration.TurnSeconds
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
  $userMessages = $null
  if ($records.Count -ne 1) { Add-Check 'record: one session record' $false "$($records.Count) records" }
  else {
    Copy-Item -LiteralPath $records[0] -Destination (Join-Path $Keep 'session.jsonl') -Force
    $entries = @(Get-RecordEntries $records[0])
    $userMessages = @($entries | Where-Object { $_['type'] -ceq 'user' }).Count
    $shapes = @($entries | Where-Object { $_['type'] -ceq 'api-request-shape' })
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
  if ($null -ne $completion) { Write-Bytes (Join-Path $Keep 'completion.txt') $Utf8.GetBytes($completion) }
  $audit = [ordered]@{
    reason = $reason; flag = $Flag; recordsRemoved = $Choice.Removed; exit = $ended.Exit; seconds = $ended.Seconds; checks = @($checks)
    model = if ($null -ne $init) { $init.model } else { $null }
    clientVersion = if ($null -ne $init) { Get-Field $init 'claude_code_version' } else { $null }
    usage = if ($null -ne $result) { Get-Field $result 'usage' } else { $null }
    modelUsage = if ($null -ne $result) { Get-Field $result 'modelUsage' } else { $null }
    recordUserMessages = $userMessages
    vector = @('claude') + $vector
  }
  Write-Json (Join-Path $Keep 'audit.json') $audit
  return $audit
}

# One turn's client calls: the call, and when it fails the one retry, each
# taken up where a stop of the relay left it. Returns the audits in order and
# the completion of the call that succeeded, or none.
function Invoke-ClientTurn([string]$Uuid, [string]$PromptFile, [byte[]]$PromptBytes, [int]$K, [byte[]]$Message, [string]$Model, [string]$TurnDirectory, $Session) {
  $audits = @()
  for ($i = 1; $i -le 2; $i++) {
    $keep = Join-Path $TurnDirectory "call$i"
    $auditFile = Join-Path $keep 'audit.json'
    if (Test-Path -LiteralPath $auditFile) { $audit = Read-Json $auditFile }
    elseif (Test-Path -LiteralPath (Join-Path $keep 'begun.json')) {
      # Begun, its end not seen: the relay was stopped during the call. It is
      # the turn's failed call.
      $stopped = Stop-SessionClients $Uuid
      $begun = Read-Json (Join-Path $keep 'begun.json')
      $audit = [ordered]@{ reason = 'the relay was stopped during the call; its end was not seen'; flag = $begun.flag; exit = $null; seconds = $null; checks = @(); clientsStopped = $stopped }
      Write-Json $auditFile $audit
    }
    else {
      if ($i -eq 2 -and $null -ne $Session) {
        $Session.retried = @(@($Session.retried) + @("turn $K`: $($audits[-1].reason)"))
        Write-Json $SessionFile $Session
      }
      $stopHere = $StopAt -ceq 'callBegun' -and $K -eq $StopTurn
      $audit = Invoke-ClientCall $Uuid $PromptFile $PromptBytes (Get-CallFlag $Uuid $K $i) $Message $Model $keep $stopHere
      if ($stopHere) { Stop-Relay 'callBegun' $K }
    }
    $audits += , $audit
    if ($audit.reason -eq '') {
      return [pscustomobject]@{ Audits = $audits; Completion = (Read-Text (Join-Path $keep 'completion.txt')); Reason = '' }
    }
  }
  return [pscustomobject]@{ Audits = $audits; Completion = $null; Reason = $audits[-1].reason }
}

function Format-Usage($Usage) {
  if ($null -eq $Usage) { return 'usage none' }
  return "usage input $(Get-Field $Usage 'input_tokens'), output $(Get-Field $Usage 'output_tokens'), cache read $(Get-Field $Usage 'cache_read_input_tokens'), cache write $(Get-Field $Usage 'cache_creation_input_tokens')"
}

function Remove-ClientSession([string]$Uuid) {
  foreach ($record in @(Get-SessionRecords $Uuid)) {
    $project = Split-Path -Parent $record
    Remove-Item -LiteralPath $record -Force
    $sidecar = Join-Path $project $Uuid
    if (Test-Path -LiteralPath $sidecar) { Remove-Item -LiteralPath $sidecar -Recurse -Force }
    if (@(Get-ChildItem -LiteralPath $project -Force).Count -eq 0) { Remove-Item -LiteralPath $project -Force }
  }
  $directory = Get-WorkingDirectory $Uuid
  if (Test-Path -LiteralPath $directory) { Remove-Item -LiteralPath $directory -Recurse -Force }
  $parent = Split-Path -Parent $directory
  if ((Test-Path -LiteralPath $parent) -and @(Get-ChildItem -LiteralPath $parent -Force).Count -eq 0) { Remove-Item -LiteralPath $parent -Force }
}

# ---------------------------------------------------------------------------
# The probe.

if ($PSCmdlet.ParameterSetName -eq 'Probe') {
  if ($StopAt -ne '' -and $StopAt -cne 'callBegun') { throw 'the probe stops only at callBegun' }
  $promptBytes = [IO.File]::ReadAllBytes([IO.Path]::GetFullPath($SystemPromptFile, (Get-Location).Path))
  $registered = $Registration.PromptDigests['the system prompt']
  if ((Get-Sha256Hex $promptBytes) -ceq $registered.Sha) { throw 'the probe never runs with the registered system prompt' }
  if ($Registration.Text.Contains($Utf8.GetString($promptBytes).Trim())) { throw 'the probe system prompt is a text of the registration' }
  if ($ExpectModel -eq '') { $ExpectModel = $Registration.Model }
  $probeFile = Join-Path $Paths.Run 'probe.json'
  $promptFile = Join-Path $Paths.Run 'probe-system.txt'
  if (Test-Path -LiteralPath $probeFile) {
    $state = Read-Json $probeFile
    if ((Get-Sha256Hex ([IO.File]::ReadAllBytes($promptFile))) -cne (Get-Sha256Hex $promptBytes)) { throw 'the probe was started with another system prompt' }
    "probe session $($state.uuid) continued after turn $($state.turns); audit expects the model $ExpectModel"
  }
  else {
    if (Test-Path -LiteralPath $Paths.Run) { throw "the probe's directory $($Paths.Run) exists and holds no probe" }
    $null = New-Item -ItemType Directory -Force -Path $Paths.Run
    Write-Bytes $promptFile $promptBytes
    $state = [ordered]@{ uuid = [guid]::NewGuid().ToString(); turns = 0 }
    Write-Json $probeFile $state
    "probe session $($state.uuid); audit expects the model $ExpectModel"
  }
  $uuid = $state.uuid
  $directory = Get-WorkingDirectory $uuid
  if (-not (Test-Path -LiteralPath $directory)) { $null = New-Item -ItemType Directory -Force -Path $directory }
  $messages = 'say one', 'say what you said before'
  try {
    for ($k = [int]$state.turns + 1; $k -le 2; $k++) {
      $turn = Join-Path $Paths.Run "turns/$k"
      $null = New-Item -ItemType Directory -Force -Path $turn
      $calls = Invoke-ClientTurn $uuid $promptFile $promptBytes $k $Utf8.GetBytes($messages[$k - 1]) $ExpectModel $turn $null
      "turn $k, message '$($messages[$k - 1])': completion $(ConvertTo-JsonLine $calls.Completion)"
      $i = 0
      foreach ($audit in $calls.Audits) {
        $i++
        $vector = Get-ClientVector $uuid '<FILE>' $audit.flag
        "  call $i`: $($audit.flag), records removed before it $(Get-Field $audit 'recordsRemoved'); $(if ($audit.reason -eq '') { 'ok' } else { "failed: $($audit.reason)" }); exit $($audit.exit); client $(Get-Field $audit 'clientVersion'); record user messages $(Get-Field $audit 'recordUserMessages')"
        "    " + (ConvertTo-JsonLine (@('claude') + $vector))
        foreach ($check in @(Get-List $audit.checks)) { "    $(if ($check.holds) { 'holds' } else { 'FAILS' })  $($check.check)  ($($check.seen))" }
      }
      $state.turns = $k
      Write-Json $probeFile $state
      if ($calls.Reason -ne '') { "turn $k`: provider failure after the one retry; the probe ends"; break }
    }
  }
  catch {
    Remove-ClientSession $uuid
    "deleted after an error: the working directory and the session record of $uuid"
    throw
  }
  Remove-ClientSession $uuid
  "deleted: the working directory and the session record of $uuid"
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
$promptBytes = $null; $promptFile = $null
if ($source -eq 'client') {
  $promptBytes = Get-SystemPrompt $Registration
  $promptFile = Join-Path $Paths.Run 'system-prompt.txt'
  if (-not (Test-Path -LiteralPath $promptFile)) { Write-Bytes $promptFile $promptBytes }
  if ((Get-Sha256Hex ([IO.File]::ReadAllBytes($promptFile))) -cne $Registration.PromptDigests['the system prompt'].Sha) { throw 'the system prompt file is not the registered prompt' }
  $directory = Get-WorkingDirectory $session.uuid
  if ($null -eq $session.ended -and -not (Test-Path -LiteralPath $directory)) { $null = New-Item -ItemType Directory -Force -Path $directory }
}

function Get-WrapperState { return Read-Json $Paths.State }

function Get-Length([string]$Path) { if (Test-Path -LiteralPath $Path) { return (Get-Item -LiteralPath $Path).Length } return 0 }

# The decision, exit, and result of the wrapper's row for a turn.
function Get-TurnRow($Record) {
  $row = @(Read-Log $Paths.Log) | Where-Object { $_.N -eq [int]$Record.linesBefore + 1 } | Select-Object -First 1
  if ($null -eq $row) {
    if ($null -ne (Get-WrapperState).ended) { return 'DONE' }
    return 'not given'
  }
  $result = 'none'
  if ($row.Envelope -ne '') {
    try { $result = [string](Get-Field (Read-Json (Join-Path $Paths.Run $row.Envelope)) 'result') } catch { $result = 'not a document' }
  }
  $exit = if ($null -eq $row.Exit -or [string]$row.Exit -eq '') { 'none' } else { [string]$row.Exit }
  return "$($row.Decision), exit $exit, $result"
}

# 3. For each completion: the line to the wrapper, the reply as the next
# message.
$relayed = 0
while ($null -eq $session.ended) {
  if ($MaxTurns -gt 0 -and $relayed -ge $MaxTurns) {
    "stopped after $relayed turns (-MaxTurns $MaxTurns); the run is not ended: the same command continues it"
    exit 0
  }
  $clock = [Diagnostics.Stopwatch]::StartNew()
  $k = [int]$session.turns + 1
  $turn = Join-Path $Turns "$k"
  $null = New-Item -ItemType Directory -Force -Path $turn
  $recordPath = Join-Path $turn 'turn.json'
  $completionPath = Join-Path $turn 'completion.txt'
  $replyPath = Join-Path $turn 'reply.bin'
  $messagePath = Join-Path $turn 'message.bin'
  if (-not (Test-Path -LiteralPath $recordPath)) {
    $wrapperState = Get-WrapperState
    # The message: the selector, then the reply the wrapper wrote last.
    if (-not (Test-Path -LiteralPath $messagePath)) {
      [byte[]]$message = $Utf8.GetBytes($Selector)
      if ($k -gt 1) { $message = [IO.File]::ReadAllBytes((Join-Path $Turns "$($k - 1)/reply.bin")) }
      Write-Bytes $messagePath $message
    }
    [byte[]]$message = [IO.File]::ReadAllBytes($messagePath)
    # The amendment "the end at the fortieth line": the reply to the
    # fortieth line is sent as one more turn, audited and retried like any;
    # its completion is kept, marked as received after the end, and never
    # given to the wrapper. A prepared line after the fortieth is kept the
    # same way and not run.
    $afterEnd = [int]$wrapperState.lines -ge $Registration.LineBudget
    $record = [ordered]@{ turn = $k; source = $source; receivedAfterEnd = $afterEnd; calls = 0; model = $null; clientVersion = $null; usage = $null; modelUsage = $null; linesBefore = [int]$wrapperState.lines; failure = $null }
    if ($source -eq 'lines') {
      if ($k -le $preparedLines.Count) { Write-Bytes $completionPath $Utf8.GetBytes($preparedLines[$k - 1]) }
      elseif (-not $afterEnd) { throw "the prepared lines end at turn $($k - 1) without DONE" }
    }
    else {
      $calls = Invoke-ClientTurn $session.uuid $promptFile $promptBytes $k $message $Registration.Model $turn $session
      $last = $calls.Audits[-1]
      $record.calls = $calls.Audits.Count; $record.model = Get-Field $last 'model'; $record.clientVersion = Get-Field $last 'clientVersion'
      $record.usage = Get-Field $last 'usage'; $record.modelUsage = Get-Field $last 'modelUsage'
      if ($calls.Reason -ne '') { $record.failure = $calls.Reason }
      else { Write-Bytes $completionPath $Utf8.GetBytes($calls.Completion) }
    }
    Write-Json $recordPath $record
    if ($StopAt -ceq 'completionKept' -and $k -eq $StopTurn) { Stop-Relay 'completionKept' $k }
  }
  $record = Read-Json $recordPath
  $calls = "calls $($record.calls)"
  if ($null -ne $record.failure) {
    $session.turns = $k
    $session.ended = if ($record.receivedAfterEnd) { 'commandBudget' } else { 'providerFailure' }
    Write-Json $SessionFile $session
    "turn $k`: provider failure after the one retry, $calls, $(Format-Usage $record.usage), $([Math]::Round($clock.Elapsed.TotalSeconds, 1)) s"
    break
  }
  if ($record.receivedAfterEnd) {
    $session.turns = $k; $session.ended = 'commandBudget'
    Write-Json $SessionFile $session
    "turn $k`: received after the end, not given to the wrapper, completion $(Get-Length $completionPath) bytes, $calls, $(Format-Usage $record.usage), $([Math]::Round($clock.Elapsed.TotalSeconds, 1)) s"
    break
  }
  # The wrapper, unless it already took this completion before a stop.
  $wrapperState = Get-WrapperState
  if ([int]$wrapperState.lines -eq [int]$record.linesBefore -and $null -eq $wrapperState.ended) {
    Invoke-Wrapper @('-Completion', $completionPath, '-Reply', $replyPath)
    if ($StopAt -ceq 'replyWritten' -and $k -eq $StopTurn) { Stop-Relay 'replyWritten' $k }
  }
  "turn $k`: $(Get-TurnRow $record), completion $(Get-Length $completionPath) bytes, reply $(Get-Length $replyPath) bytes, $calls, $(Format-Usage $record.usage), $([Math]::Round($clock.Elapsed.TotalSeconds, 1)) s"
  $session.turns = $k
  if ($null -ne (Get-WrapperState).ended) { $session.ended = 'done' }
  Write-Json $SessionFile $session
  $relayed++
}

# 4. The grader's commands, in the registered order, and the final listing.
$graderResults = @()
foreach ($step in @(
    @{ Name = 'check'; File = 'check.json'; Arguments = @('-Grader', 'check') },
    @{ Name = 'testSelector'; File = 'testSelector.json'; Arguments = @('-Grader', 'testSelector', '-Selector', $Selector) },
    @{ Name = 'test'; File = 'test.json'; Arguments = @('-Grader', 'test') },
    @{ Name = 'finalIndex'; File = 'finalIndex.json'; Arguments = @('-Grader', 'finalIndex') }
  )) {
  $file = Join-Path $Paths.Grader $step.File
  if (-not (Test-Path -LiteralPath $file)) { Invoke-Wrapper $step.Arguments }
  $atom = 'not a document'
  try { $atom = [string](Get-Field (Read-Json $file) 'result') } catch { }
  $graderResults += "$($step.Name) $atom"
}
if (-not (Test-Path -LiteralPath (Join-Path $Paths.Listings 'final.json'))) { Invoke-Wrapper @('-Listing', 'final') }

if ($source -eq 'client') {
  $directory = Get-WorkingDirectory $session.uuid
  if (Test-Path -LiteralPath $directory) { Remove-Item -LiteralPath $directory -Recurse -Force }
}
"the run has ended: $($session.ended); $($session.turns) turns, $(@($session.retried).Count) retried; the grader: $($graderResults -join ', ')"
exit 0
