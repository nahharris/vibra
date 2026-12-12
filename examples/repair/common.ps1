<#
.SYNOPSIS
The pieces the repair scripts share, each read from the registration.

.DESCRIPTION
Dot-sourced by run.ps1, session.ps1, compare.ps1, grade.ps1,
seedcheck.ps1, controls.ps1, and standins.ps1 of this directory. Every
value the protocol fixes is read from
docs/roadmap/v0.0.2/m3/repair/registration.md, or checked against it
before it is used; nothing here chooses for the protocol.
#>

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$RepairDirectory = $PSScriptRoot
$Repository = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$RegistrationPath = Join-Path $Repository 'docs/roadmap/v0.0.2/m3/repair/registration.md'
$Utf8 = [Text.UTF8Encoding]::new($false)
$StrictUtf8 = [Text.UTF8Encoding]::new($false, $true)
$Lf = [byte[]](10)

# ---------------------------------------------------------------------------
# Bytes, digests, JSON.

function Get-Sha256Hex([byte[]]$Bytes) {
  return [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($Bytes)).ToLowerInvariant()
}

function Write-Bytes([string]$Path, [byte[]]$Bytes) {
  $directory = Split-Path -Parent $Path
  if ($directory -ne '' -and -not (Test-Path -LiteralPath $directory)) { $null = New-Item -ItemType Directory -Force -Path $directory }
  [IO.File]::WriteAllBytes($Path, $Bytes)
}

function Write-Text([string]$Path, [string]$Text) { Write-Bytes $Path $Utf8.GetBytes($Text) }

function Read-Text([string]$Path) { return $StrictUtf8.GetString([IO.File]::ReadAllBytes($Path)) }

# A JSON text as a hashtable tree; strings stay strings.
function ConvertFrom-JsonText([string]$Text) {
  return ConvertFrom-Json -InputObject $Text -AsHashtable -Depth 1024 -DateKind String
}

function Read-Json([string]$Path) { return ConvertFrom-JsonText (Read-Text $Path) }

# One JSON text on one line, keys in the order they were built.
function ConvertTo-JsonLine($Value) { return ConvertTo-Json -InputObject $Value -Compress -Depth 100 -EscapeHandling Default }

function Write-Json([string]$Path, $Value) { Write-Text $Path ((ConvertTo-Json -InputObject $Value -Depth 100) + "`n") }

# A JSON value with the keys of every object sorted, so that two values are
# equal as JSON values exactly when their canonical texts are equal.
function ConvertTo-CanonicalJson($Value) {
  if ($null -eq $Value) { return 'null' }
  if ($Value -is [Collections.IDictionary]) {
    $parts = foreach ($key in (@($Value.Keys) | Sort-Object -Culture '' -CaseSensitive)) {
      (ConvertTo-JsonLine ([string]$key)) + ':' + (ConvertTo-CanonicalJson $Value[$key])
    }
    return '{' + ($parts -join ',') + '}'
  }
  if ($Value -is [string]) { return ConvertTo-JsonLine $Value }
  if ($Value -is [Collections.IEnumerable]) {
    $parts = foreach ($item in $Value) { ConvertTo-CanonicalJson $item }
    return '[' + ($parts -join ',') + ']'
  }
  return ConvertTo-JsonLine $Value
}

# The value at a path of keys and indexes, or $null when any step is absent.
function Get-Field($Value) {
  foreach ($step in $args) {
    if ($null -eq $Value) { return $null }
    if ($step -is [int]) {
      if ($Value -isnot [Collections.IList] -or $step -ge $Value.Count) { return $null }
      $Value = $Value[$step]
    }
    else {
      if ($Value -isnot [Collections.IDictionary] -or -not $Value.Contains($step)) { return $null }
      $Value = $Value[$step]
    }
  }
  return , $Value
}

# The elements of a JSON array (none for null), for @(Get-List ...).
function Get-List($Value) {
  if ($null -eq $Value) { return }
  if ($Value -is [Collections.IList]) { foreach ($item in $Value) { $item }; return }
  $Value
}

# ---------------------------------------------------------------------------
# Processes: no shell, one ArgumentList element per argument, bytes in and out.

function Invoke-Program {
  param(
    [Parameter(Mandatory)][string]$Program,
    [string[]]$Arguments = @(),
    [byte[]]$Stdin = [byte[]]::new(0),
    [hashtable]$Environment = $null,
    [Parameter(Mandatory)][string]$Directory,
    [Parameter(Mandatory)][int]$Seconds,
    # When given, the process tree is killed as soon as its standard output
    # holds this text (a stop made on purpose, for a probe or a stop of the
    # relay); Stopped says so.
    [string]$StopOnOutput = '',
    # How long after that text is seen the tree is killed.
    [double]$StopDelaySeconds = 0
  )
  $start = [Diagnostics.ProcessStartInfo]::new($Program)
  foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
  $start.UseShellExecute = $false
  $start.RedirectStandardInput = $true
  $start.RedirectStandardOutput = $true
  $start.RedirectStandardError = $true
  $start.WorkingDirectory = $Directory
  if ($null -ne $Environment) {
    $start.Environment.Clear()
    foreach ($key in $Environment.Keys) { $start.Environment[$key] = [string]$Environment[$key] }
  }
  $clock = [Diagnostics.Stopwatch]::StartNew()
  $process = [Diagnostics.Process]::Start($start)
  try {
    $out = [IO.MemoryStream]::new()
    $err = [IO.MemoryStream]::new()
    $reading = $process.StandardOutput.BaseStream.CopyToAsync($out)
    $readingErrors = $process.StandardError.BaseStream.CopyToAsync($err)
    try {
      if ($Stdin.Length -gt 0) {
        $writing = $process.StandardInput.BaseStream.WriteAsync($Stdin, 0, $Stdin.Length)
        $null = $writing.Wait($Seconds * 1000)
      }
      $process.StandardInput.Close()
    }
    catch { }
    $stopped = $false
    if ($StopOnOutput -ne '') {
      $deadline = $clock.Elapsed.TotalSeconds + $Seconds
      $killAt = $null
      while (-not $process.WaitForExit(50) -and $clock.Elapsed.TotalSeconds -lt $deadline) {
        if ($null -eq $killAt) {
          $seen = ''
          try { $seen = $Utf8.GetString($out.ToArray()) } catch { }
          if ($seen.Contains($StopOnOutput)) { $killAt = $clock.Elapsed.TotalSeconds + $StopDelaySeconds }
        }
        if ($null -ne $killAt -and $clock.Elapsed.TotalSeconds -ge $killAt) { $process.Kill($true); $stopped = $true; break }
      }
      $timedOut = -not $stopped -and -not $process.HasExited
    }
    else { $timedOut = -not $process.WaitForExit($Seconds * 1000) }
    if ($timedOut) { $process.Kill($true); $process.WaitForExit() }
    $process.WaitForExit()
    $null = $reading.Wait(30000)
    $null = $readingErrors.Wait(30000)
    $exit = if ($timedOut -or $stopped) { $null } else { $process.ExitCode }
  }
  finally {
    if (-not $process.HasExited) { $process.Kill($true); $process.WaitForExit() }
    $process.Dispose()
  }
  return [pscustomobject]@{
    Exit = $exit; TimedOut = $timedOut; Stopped = $stopped; Seconds = [Math]::Round($clock.Elapsed.TotalSeconds, 3)
    Stdout = $out.ToArray(); Stderr = $err.ToArray()
  }
}

function Invoke-Git([string[]]$Arguments) {
  $ended = Invoke-Program -Program 'git' -Arguments (@('-C', $Repository) + $Arguments) -Directory $Repository -Seconds 120
  if ($ended.Exit -ne 0) { throw "git $($Arguments -join ' ') failed: $($Utf8.GetString($ended.Stderr))" }
  return $ended.Stdout
}

function Resolve-Vibra([string]$Vibra) {
  if ($Vibra -eq '') { $Vibra = Join-Path $Repository 'target/debug/vibra.exe' }
  $Vibra = [IO.Path]::GetFullPath($Vibra, (Get-Location).Path)
  if (-not (Test-Path -LiteralPath $Vibra -PathType Leaf)) { throw "no vibra binary at $Vibra; build it with cargo build --locked --offline -p vibra-cli" }
  return $Vibra
}

# ---------------------------------------------------------------------------
# The registration.

function Read-Registration {
  $bytes = [IO.File]::ReadAllBytes($RegistrationPath)
  $text = $StrictUtf8.GetString($bytes)
  if ($text.Contains("`r")) { throw 'the registration holds a CR; it is LF only' }
  $lines = $text.Split("`n")
  $flat = ($text -replace '\s+', ' ')

  function Find-Line([string]$Line, [int]$From = 0) {
    for ($i = $From; $i -lt $lines.Count; $i++) { if ($lines[$i] -ceq $Line) { return $i } }
    throw "the registration has no line '$Line'"
  }
  function Get-Section([string]$Heading) {
    $start = Find-Line $Heading
    $end = $start + 1
    $inPart = $false
    while ($end -lt $lines.Count) {
      if ($lines[$end] -ceq '~~~~text') { $inPart = $true } elseif ($lines[$end] -ceq '~~~~') { $inPart = $false }
      elseif (-not $inPart -and $lines[$end] -match '^## ') { break }
      $end++
    }
    return $lines[$start..($end - 1)] -join "`n"
  }
  # "A part is the text between the line ~~~~text after its heading and the
  # next line ~~~~; it is UTF-8 with LF line ends and ends with one LF."
  function Get-Part([string]$Heading) {
    $start = Find-Line $Heading
    $open = $start + 1
    while ($lines[$open] -ceq '') { $open++ }
    if ($lines[$open] -cne '~~~~text') { throw "no ~~~~text after '$Heading'" }
    $close = Find-Line '~~~~' ($open + 1)
    return $Utf8.GetBytes((($lines[($open + 1)..($close - 1)]) -join "`n") + "`n")
  }

  $pinSection = Get-Section '## The pin'
  if ($pinSection -notmatch '(?m)^(sha256:[0-9a-f]{64})$') { throw 'the registration states no pin' }
  $pin = $Matches[1]
  $freezeSection = Get-Section '## Freeze commit'
  if ($freezeSection -notmatch '(?m)^([0-9a-f]{40})$') { throw 'the registration states no freeze commit' }
  $freeze = $Matches[1]
  $digests = Get-Section '## Digests'
  if ($digests -notmatch "the program's workspace revision, ``R0`` \| +\| ``(sha256:[0-9a-f]{64})``") { throw 'the registration states no R0' }
  $r0 = $Matches[1]
  if ($digests -notmatch "the entry's identity, ``entry`` of the approval \| +\| ``(sha256:[0-9a-f]{64})``") { throw "the registration states no entry identity" }
  $entry = $Matches[1]
  if ($digests -notmatch "\| the pin, the SHA-256 of ``examples/gate/approvals/gate.vibon`` \| [\d,]+ \| ``(sha256:[0-9a-f]{64})`` \|") { throw 'the digests state no pin' }
  if ($Matches[1] -cne $pin) { throw 'the pin of the digests is not the pin' }
  $promptDigests = @{}
  foreach ($name in 'the task part of the system prompt', 'the card part of the system prompt', 'the system prompt') {
    if ($digests -notmatch "(?m)^\| $([regex]::Escape($name)) \| ([\d,]+) \| ``([0-9a-f]{64})`` \|$") { throw "the digests state nothing for '$name'" }
    $promptDigests[$name] = @{ Bytes = [int]($Matches[1] -replace ',', ''); Sha = $Matches[2] }
  }
  $pinned = [ordered]@{}
  foreach ($m in [regex]::Matches($digests, '(?m)^\| `([^`]+)` \| `([0-9a-f]{64})` \|$')) { $pinned[$m.Groups[1].Value] = $m.Groups[2].Value }
  if ($pinned.Count -ne 7) { throw 'the registration does not pin seven files' }

  $program = Get-Section '## The program'
  $selectors = @([regex]::Matches($program, '(?m)^\| `(@tests\.main\."[^"]+")` \|$') | ForEach-Object { $_.Groups[1].Value })
  if ($selectors.Count -ne 7) { throw 'the registration does not list seven registered tests' }
  $underRepair = @([regex]::Matches($program, '(?m)^\| `([^`]+)` \| code under repair \|$') | ForEach-Object { $_.Groups[1].Value })
  if ($underRepair.Count -ne 2) { throw 'the registration does not name two modules under repair' }
  $programFiles = @([regex]::Matches($program, '(?m)^\| `([^`]+)` \| ') | ForEach-Object { $_.Groups[1].Value })
  $formatted = @($programFiles | Where-Object { $_ -like '*.vib' -or $_ -like '*project.vibon' })
  if ($formatted.Count -ne 12) { throw 'the registration does not name twelve .vib and project.vibon files' }

  # The runner's command line, as an argument vector: "" is one empty argument.
  $runner = Get-Section '## The runner'
  $block = [regex]::Match($runner, '(?ms)^```text\n(claude -p [^\n]+)\n```')
  if (-not $block.Success) { throw 'the registration states no command line of the runner' }
  $vector = @($block.Groups[1].Value.Split(' ') | ForEach-Object { if ($_ -ceq '""') { '' } else { $_ } })
  if ($runner -notmatch '\| model identifier \| `([^`]+)` \|') { throw 'the registration states no model identifier' }
  $model = $Matches[1]
  if ($vector[($vector.IndexOf('--model') + 1)] -cne $model) { throw 'the command line names another model' }
  if ($runner -notmatch '\| output cap \| ([\d,]+) tokens per turn, through `([A-Z_]+)` \|') { throw 'the registration states no output cap' }
  $cap = [int]($Matches[1] -replace ',', ''); $capVariable = $Matches[2]
  if ($runner -notmatch '\| time limit \| (\d+) seconds per turn \|') { throw 'the registration states no time limit per turn' }
  $turnSeconds = [int]$Matches[1]

  foreach ($sentence in @(
      'Every variable whose name begins with `CLAUDE` is removed from the environment of the call',
      'A new, empty directory `%PUBLIC%\vibra-repair\<UUID>`',
      'The time limit of a command is 120 seconds.',
      'A line after the fortieth is refused as `commandBudget`.',
      'A line with `--write` given after three applications is refused as `editBudget`.',
      'The budget refusals are decided after the shape and before `noPreview`.',
      'vibra --format json --workspace <COPY> query @workspace --include index --expand declarations',
      'vibra --format json --workspace <COPY> <the arguments after `vibra`> [--expect-approval <PIN>] [--expect-revision <REVISION>]',
      'an empty file `.vibra-lock` is written in the copy''s root and in its `gate-pure/`.',
      'A provisioned copy of the program holds fifteen files.',
      'A failed turn is retried once, at once, with the same command line and the same message;'
    )) {
    if (-not $flat.Contains(($sentence -replace '\s+', ' '))) { throw "the registration no longer says '$sentence'" }
  }

  return [pscustomobject]@{
    Text = $text; Sha256 = Get-Sha256Hex $bytes
    Pin = $pin; Freeze = $freeze; R0 = $r0; Entry = $entry
    Pinned = $pinned; Selectors = $selectors; UnderRepair = $underRepair; Formatted = $formatted
    PromptDigests = $promptDigests
    TaskPart = Get-Part '## Prompt part: task'
    CardPart = Get-Part '## Prompt part: card'
    RunnerVector = $vector; Model = $model; OutputCap = $cap; OutputCapVariable = $capVariable; TurnSeconds = $turnSeconds
    CommandSeconds = 120; LineBudget = 40; ApplicationBudget = 3
  }
}

# "The system prompt is the bytes of two parts with one LF between them: the
# task, then the card." Each part and the whole are checked against Digests.
function Get-SystemPrompt($Registration) {
  $task = $Registration.TaskPart; $card = $Registration.CardPart
  $whole = [byte[]]($task + $Lf + $card)
  foreach ($pair in @(@('the task part of the system prompt', $task), @('the card part of the system prompt', $card), @('the system prompt', $whole))) {
    $registered = $Registration.PromptDigests[$pair[0]]
    $bytes = [byte[]]$pair[1]
    if ($bytes.Length -ne $registered.Bytes -or (Get-Sha256Hex $bytes) -cne $registered.Sha) { throw "$($pair[0]) is not the registered one" }
  }
  return $whole
}

# ---------------------------------------------------------------------------
# Copies, provisioning, listings ("Copies and provisioning").

function New-CopyFromCommit([string]$Commit, [string]$Source, [string]$Destination) {
  $Source = $Source.TrimEnd('/')
  $tree = $Utf8.GetString((Invoke-Git @('ls-tree', '-r', '-z', '--full-tree', $Commit, '--', "$Source/")))
  $count = 0
  foreach ($entry in $tree.Split([char]0)) {
    if ($entry -eq '') { continue }
    $meta, $path = $entry.Split("`t", 2)
    $mode, $type, $object = $meta.Split(' ')
    if ($type -ne 'blob' -or ($mode -ne '100644' -and $mode -ne '100755')) { throw "$path at $Commit is not a plain file" }
    $relative = $path.Substring($Source.Length + 1)
    Write-Bytes (Join-Path $Destination $relative) (Invoke-Git @('cat-file', 'blob', $object))
    $count++
  }
  if ($count -eq 0) { throw "$Commit holds no file under $Source" }
}

function New-CopyFromDirectory([string]$From, [string]$Destination) {
  $From = (Resolve-Path -LiteralPath $From).Path
  foreach ($file in Get-ChildItem -LiteralPath $From -Recurse -Force -File) {
    $relative = [IO.Path]::GetRelativePath($From, $file.FullName)
    Write-Bytes (Join-Path $Destination $relative) ([IO.File]::ReadAllBytes($file.FullName))
  }
}

function Add-Provisioning([string]$Copy) {
  foreach ($directory in $Copy, (Join-Path $Copy 'gate-pure')) {
    if (-not (Test-Path -LiteralPath $directory -PathType Container)) { throw "the copy has no directory $directory" }
    [IO.File]::WriteAllBytes((Join-Path $directory '.vibra-lock'), [byte[]]::new(0))
  }
}

# Every file of the copy, hidden ones included: its path relative to the copy
# written with /, its byte length, and the SHA-256 of its bytes.
function Get-Listing([string]$Copy) {
  $Copy = (Resolve-Path -LiteralPath $Copy).Path
  $entries = foreach ($file in Get-ChildItem -LiteralPath $Copy -Recurse -Force -File) {
    $bytes = [IO.File]::ReadAllBytes($file.FullName)
    [ordered]@{ path = [IO.Path]::GetRelativePath($Copy, $file.FullName).Replace('\', '/'); length = $bytes.Length; sha256 = Get-Sha256Hex $bytes }
  }
  $entries | Sort-Object { $_.path } -Culture '' -CaseSensitive
}

# The paths whose digest differs between two listings, or that one alone holds.
function Compare-Listings($Before, $After) {
  $a = @{}; foreach ($e in $Before) { $a[$e.path] = $e }
  $b = @{}; foreach ($e in $After) { $b[$e.path] = $e }
  $paths = @(@($a.Keys) + @($b.Keys) | Sort-Object -Unique -Culture '' -CaseSensitive)
  $differ = foreach ($path in $paths) {
    $x = $a[$path]; $y = $b[$path]
    if ($null -eq $x -or $null -eq $y -or $x.sha256 -cne $y.sha256) {
      [ordered]@{ path = $path; before = $x; after = $y }
    }
  }
  $differ
}

# ---------------------------------------------------------------------------
# Envelopes ("Replies"): one JSON document and one LF, validated against
# urn:vibra:schema:v2:commandResult and the schemas it refers to, as the
# registered binary prints them in payload.text of `reference schemas`.

# Every schema the binary prints, as one compound document: the command
# result schema with each other schema embedded under $defs as a resource of
# its own $id, so that every reference resolves inside the document and none
# is fetched.
function New-SchemaBundle([string]$Vibra) {
  $ended = Invoke-Program -Program $Vibra -Arguments @('--format', 'json', 'reference', 'schemas') -Directory $Repository -Seconds 120
  $envelope = ConvertFrom-JsonText $StrictUtf8.GetString($ended.Stdout)
  if ($envelope.result -cne '@command.ok') { throw 'reference schemas did not answer @command.ok' }
  $schemas = ConvertFrom-JsonText $envelope.payload.text
  $rootId = 'urn:vibra:schema:v2:commandResult'
  if (-not $schemas.Contains($rootId)) { throw "the binary prints no $rootId" }
  $root = $schemas[$rootId]
  $index = 0
  foreach ($id in (@($schemas.Keys) | Sort-Object -Culture '' -CaseSensitive)) {
    if ($id -ceq $rootId) { continue }
    if ($schemas[$id]['$id'] -cne $id) { throw "the schema $id does not carry its own `$id" }
    $root['$defs']["vibraSchema$index"] = $schemas[$id]
    $index++
  }
  $bundle = ConvertTo-Json -InputObject $root -Depth 100 -Compress
  # The bundle must hold every reference: the binary's own answer validates.
  $check = Test-Envelope $ended.Stdout $bundle
  if (-not $check.Valid) { throw "the schemas' own envelope does not validate against the bundle: $($check.Errors -join '; ')" }
  return $bundle
}

function Test-Envelope([byte[]]$Stdout, [string]$Schema) {
  $result = [pscustomobject]@{ IsDocument = $false; Valid = $false; Errors = @(); Document = $null }
  try { $text = $StrictUtf8.GetString($Stdout) } catch { $result.Errors = @('standard output is not UTF-8'); return $result }
  if (-not $text.EndsWith("`n") -or $text.EndsWith("`n`n") -or $text.EndsWith("`r`n")) { $result.Errors = @('standard output does not end with one LF'); return $result }
  $body = $text.Substring(0, $text.Length - 1)
  try { $parsed = [Text.Json.JsonDocument]::Parse($body); $parsed.Dispose() } catch { $result.Errors = @('standard output is not one JSON document'); return $result }
  $result.IsDocument = $true
  $result.Document = ConvertFrom-JsonText $body
  $errors = $null
  $valid = Test-Json -Json $body -Schema $Schema -ErrorVariable errors -ErrorAction SilentlyContinue
  $result.Valid = [bool]$valid
  $result.Errors = @($errors | ForEach-Object { $_.ToString() })
  return $result
}

# ---------------------------------------------------------------------------
# Turns, step 3: the split into arguments. $null when a quoted piece does not
# end.

function Split-RunnerLine([string]$Line) {
  $arguments = [Collections.Generic.List[string]]::new()
  $i = 0; $n = $Line.Length
  while ($i -lt $n) {
    if ($Line[$i] -eq ' ') { $i++; continue }
    $argument = [Text.StringBuilder]::new()
    while ($i -lt $n -and $Line[$i] -ne ' ') {
      if ($Line[$i] -eq "'") {
        $i++; $closed = $false
        while ($i -lt $n) {
          if ($Line[$i] -eq "'") {
            if ($i + 1 -lt $n -and $Line[$i + 1] -eq "'") { $null = $argument.Append("'"); $i += 2; continue }
            $i++; $closed = $true; break
          }
          $null = $argument.Append($Line[$i]); $i++
        }
        if (-not $closed) { return $null }
      }
      else { $null = $argument.Append($Line[$i]); $i++ }
    }
    $arguments.Add($argument.ToString())
  }
  return , [string[]]$arguments.ToArray()
}

# The inverse, for prepared lines: an argument with a space or a quote, or an
# empty one, between single quotes, each ' written ''.
function Format-RunnerArgument([string]$Argument) {
  if ($Argument -ne '' -and $Argument -notmatch "[ ']") { return $Argument }
  return "'" + $Argument.Replace("'", "''") + "'"
}

# ---------------------------------------------------------------------------
# The wrapper: admission.

$IncludeValues = 'syntax', 'context', 'source', 'signature', 'type', 'effects', 'visibility', 'diagnostics', 'diagnostic', 'index'
$ExpandValues = 'references', 'members', 'calls', 'applications', 'effectWitnesses', 'declarations'
$EditOperands = [ordered]@{ replace = 2; insert = 2; remove = 1; plan = 1; rename = 2; imports = 1; fix = 1 }

function Test-Operand([string]$Argument) { return -not $Argument.StartsWith('-') }

function Test-ValueList([string]$Value, [string[]]$Vocabulary) {
  $parts = $Value.Split(',')
  $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
  foreach ($part in $parts) {
    if ($Vocabulary -cnotcontains $part) { return $false }
    if (-not $seen.Add($part)) { return $false }
  }
  return $true
}

# $true when the arguments after `vibra` are one row of the admission table.
function Test-Admitted([string[]]$Arguments) {
  $a = $Arguments; $n = $a.Count
  if ($n -eq 0) { return $false }
  switch -CaseSensitive ($a[0]) {
    'check' { return $n -eq 1 }
    'test' { return $n -eq 1 -or ($n -eq 2 -and (Test-Operand $a[1]) -and $a[1].StartsWith('@')) }
    'query' {
      if ($n -lt 2 -or -not (Test-Operand $a[1])) { return $false }
      $seen = @{}
      $i = 2
      while ($i -lt $n) {
        $option = $a[$i]
        if ($option -cne '--include' -and $option -cne '--expand') { return $false }
        if ($seen.ContainsKey($option) -or $i + 1 -ge $n) { return $false }
        $seen[$option] = $true
        $vocabulary = if ($option -ceq '--include') { $IncludeValues } else { $ExpandValues }
        if (-not (Test-ValueList $a[$i + 1] $vocabulary)) { return $false }
        $i += 2
      }
      return $true
    }
    'edit' {
      if ($n -lt 2 -or -not $EditOperands.Contains($a[1]) -or $a[1] -cnotin @($EditOperands.Keys)) { return $false }
      $k = $EditOperands[$a[1]]
      if ($n -lt 2 + $k) { return $false }
      for ($j = 2; $j -lt 2 + $k; $j++) { if (-not (Test-Operand $a[$j])) { return $false } }
      $rest = $n - 2 - $k
      return $rest -eq 0 -or ($rest -eq 1 -and $a[$n - 1] -ceq '--write')
    }
    default { return $false }
  }
}

function Test-Write([string[]]$Arguments) { return $Arguments.Count -gt 0 -and $Arguments[-1] -ceq '--write' -and $Arguments[0] -ceq 'edit' }

# ---------------------------------------------------------------------------
# The terms of the pass rule over indexes.

function Get-Index($Envelope) { return Get-Field $Envelope 'payload' 'metadata' 'index' }

function Get-Declarations($Index) {
  $map = [ordered]@{}
  foreach ($record in (Get-List (Get-Field $Index 'declarations'))) { $map[[string]$record.id] = $record }
  return $map
}

# "The records nested in a record of kind @module are the other records with
# the same module and owner: null. The records nested in any other record are
# the records whose owner is its id."
function Get-Nested($Record, $Declarations) {
  $nested = foreach ($other in $Declarations.Values) {
    if ($other.id -ceq $Record.id) { continue }
    if ($Record.kind -ceq '@module') { if ($other.module -ceq $Record.module -and $null -eq $other.owner) { $other } }
    elseif ($other.owner -ceq $Record.id) { $other }
  }
  $nested | Sort-Object { [long]$_.source.start }
}

# "A record's own text is its text with the text of each nested record
# removed: the nested records are taken in the order of source.start, and each
# text is searched for from where the one before it ended. A nested text that
# is not found makes the own text differ from every other." $null stands for
# such an own text.
function Get-OwnText($Record, $Declarations) {
  $text = [string]$Record.text
  $own = [Text.StringBuilder]::new()
  $from = 0
  foreach ($inner in (Get-Nested $Record $Declarations)) {
    $at = $text.IndexOf([string]$inner.text, $from, [StringComparison]::Ordinal)
    if ($at -lt 0) { return $null }
    $null = $own.Append($text.Substring($from, $at - $from))
    $from = $at + ([string]$inner.text).Length
  }
  $null = $own.Append($text.Substring($from))
  return $own.ToString()
}

function Get-Fact($Record, [string]$Name) { return Get-Field $Record 'facts' $Name }

# The own changes and the propagated records between two indexes, by id.
function Compare-Indexes($Before, $After) {
  $a = Get-Declarations $Before; $b = Get-Declarations $After
  $ids = @(@($a.Keys) + @($b.Keys) | Sort-Object -Unique -Culture '' -CaseSensitive)
  $own = [Collections.Generic.List[object]]::new()
  $propagated = [Collections.Generic.List[object]]::new()
  $textChanged = [Collections.Generic.List[object]]::new()
  foreach ($id in $ids) {
    $x = $a[$id]; $y = $b[$id]
    $record = if ($null -ne $y) { $y } else { $x }
    $describe = [ordered]@{ id = $id; kind = $record.kind; module = $record.module; sourceId = (Get-Field $record 'source' 'sourceId') }
    if ($null -eq $x -or $null -eq $y) {
      $describe.reasons = @(if ($null -eq $x) { 'onlyAfter' } else { 'onlyBefore' })
      $own.Add($describe); continue
    }
    if ([string]$x.text -cne [string]$y.text) { $textChanged.Add($describe) }
    $reasons = @()
    $ownX = Get-OwnText $x $a; $ownY = Get-OwnText $y $b
    if ($null -eq $ownX -or $null -eq $ownY -or $ownX -cne $ownY) { $reasons += 'ownText' }
    if ((Get-Fact $x 'claimIdentity') -cne (Get-Fact $y 'claimIdentity')) { $reasons += 'claimIdentity' }
    if ($reasons.Count -gt 0) { $describe.reasons = $reasons; $own.Add($describe); continue }
    if ((Get-Fact $x 'witnessIdentity') -cne (Get-Fact $y 'witnessIdentity')) { $describe.reasons = @('witnessIdentity'); $propagated.Add($describe) }
  }
  return [pscustomobject]@{
    Own = @($own); Propagated = @($propagated); TextChanged = @($textChanged)
    BeforeIds = @($a.Keys); AfterIds = @($b.Keys)
    ImplementationsEqual = ((ConvertTo-CanonicalJson (Get-Field $Before 'implementations')) -ceq (ConvertTo-CanonicalJson (Get-Field $After 'implementations')))
  }
}

# "An own change in a report": the declarations the postconditions of a plan
# give one, each with the record that gives it.
function Get-ReportOwnChanges($Plan) {
  $changes = foreach ($record in (Get-List (Get-Field $Plan 'postconditions'))) {
    $kind = $record.kind
    if ($kind -ceq '@claim' -or $kind -ceq '@nominal' -or ($kind -ceq '@witness' -and @(Get-List $record.uses).Count -gt 0)) {
      [ordered]@{ declaration = $record.declaration; kind = $kind; subject = $record.subject }
    }
  }
  $changes
}

# ---------------------------------------------------------------------------
# Run directories: the copy, the log, the envelopes, the indexes, the grader's
# envelopes, the remembered preview, and the counters, each a file.

function Get-RunPaths([string]$Run) {
  $Run = [IO.Path]::GetFullPath($Run, (Get-Location).Path)
  return [pscustomobject]@{
    Run = $Run
    Copy = Join-Path $Run 'copy'
    Schema = Join-Path $Run 'schema.json'
    State = Join-Path $Run 'state.json'
    Pending = Join-Path $Run 'pending'
    Log = Join-Path $Run 'log.tsv'
    GraderLog = Join-Path $Run 'grader.tsv'
    Envelopes = Join-Path $Run 'envelopes'
    Indexes = Join-Path $Run 'indexes'
    Grader = Join-Path $Run 'grader'
    Listings = Join-Path $Run 'listings'
  }
}

$LogHeader = "n`tline`tdecision`targuments`texit`tenvelope"

# The rows of a log: each column, the JSON ones parsed.
function Read-Log([string]$Path) {
  if (-not (Test-Path -LiteralPath $Path)) { return }
  $lines = (Read-Text $Path).Split("`n")
  if ($lines[0] -cne $LogHeader) { throw "$Path does not begin with the log's header" }
  $rows = foreach ($line in $lines[1..($lines.Count - 1)]) {
    if ($line -eq '') { continue }
    $cells = $line.Split("`t")
    if ($cells.Count -ne 6) { throw "a row of $Path does not have six columns" }
    [pscustomobject]@{
      N = [int]$cells[0]
      Line = ConvertFrom-JsonText $cells[1]
      Decision = $cells[2]
      Arguments = if ($cells[3] -eq '') { $null } else { [string[]](ConvertFrom-JsonText $cells[3]) }
      Exit = if ($cells[4] -eq '') { $null } else { [int]$cells[4] }
      Envelope = $cells[5]
    }
  }
  $rows
}
