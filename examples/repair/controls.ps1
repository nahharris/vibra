<#
.SYNOPSIS
The controls of the M3 repair scenario and the wrapper's rows, run before
any seed is planted.

.DESCRIPTION
Each on its own provisioned copy of examples/gate/ as the freeze commit
holds it, under target/repair/controls/ (made anew), with the registered
binary; each compared with what "Controls" of
docs/roadmap/v0.0.2/m3/repair/registration.md expects, field by field:

- the known defect, planted by one applied `edit replace
  @gate.main.main.do <TEXT>` under the pin;
- controls 1 to 4, run on the binary directly with the precondition that
  refuses each (and without it), the listing of the whole copy compared
  before and after every refusal;
- controls 5, 6 (the reference sequence), and 7, through session.ps1 -Lines,
  the path the run takes, then graded by grade.ps1 (F11 skipped, the seeded
  declaration given), and the two wrong graders failing 6 and 7;
- the wrapper's rows ATK-repair-wrapper-refuses-other-commands,
  -admits-every-operation, -pins-approval, -supplies-revision,
  -checks-operations; the budget's forty-first line and a fourth
  application; and the two envelopes the validation rejects.

It ends with one line `N of N controls as registered` and exits 0 only when
every check holds.

  pwsh -NoProfile -File examples/repair/controls.ps1 [-Vibra target/debug/vibra.exe]
#>
[CmdletBinding()]
param([string]$Vibra = '')

. (Join-Path $PSScriptRoot 'common.ps1')

$Registration = Read-Registration
$Vibra = Resolve-Vibra $Vibra
$Pin = $Registration.Pin
$Freeze = $Registration.Freeze
$Root = Join-Path $Repository 'target/repair/controls'
if (Test-Path -LiteralPath $Root) { Remove-Item -LiteralPath $Root -Recurse -Force }
$null = New-Item -ItemType Directory -Force -Path $Root
$Pwsh = (Get-Process -Id $PID).Path
$Results = [Collections.Generic.List[object]]::new()
$Facts = [ordered]@{}

function Invoke-Script([string]$Script, [string[]]$Arguments) {
  $ended = Invoke-Program -Program $Pwsh -Arguments (@('-NoProfile', '-File', (Join-Path $PSScriptRoot $Script)) + $Arguments) -Directory $Repository -Seconds 3600
  $out = $Utf8.GetString($ended.Stdout)
  if ($ended.Exit -ne 0) { throw "$Script $($Arguments -join ' ') failed: $out $($Utf8.GetString($ended.Stderr))" }
  return $out
}

function New-Run([string]$Name) {
  $run = Join-Path $Root $Name
  $null = Invoke-Script 'run.ps1' @('-Run', $run, '-New', '-Commit', $Freeze, '-Source', 'examples/gate', '-Vibra', $Vibra)
  return Get-RunPaths $run
}

# One command on the copy, run on the binary directly, its envelope validated.
function Invoke-Direct($RunPaths, [string[]]$Arguments) {
  $vector = @('--format', 'json', '--workspace', $RunPaths.Copy) + $Arguments
  $ended = Invoke-Program -Program $Vibra -Arguments $vector -Directory $RunPaths.Copy -Seconds $Registration.CommandSeconds
  $check = Test-Envelope $ended.Stdout (Read-Text $RunPaths.Schema)
  return [pscustomobject]@{ Exit = $ended.Exit; Valid = $check.Valid; Document = $check.Document; Vector = $vector }
}

function Get-SourceText($RunPaths, [string]$Slot) {
  $q = Invoke-Direct $RunPaths @('query', $Slot, '--include', 'source')
  $text = Get-Field $q.Document 'payload' 'metadata' 'source' 'text'
  if ($q.Document.result -cne '@command.ok' -or $null -eq $text) { throw "no source text for $Slot" }
  return [string]$text
}

function Get-Identity($RunPaths, [string]$Subject) {
  $q = Invoke-Direct $RunPaths @('query', $Subject)
  $id = Get-Field $q.Document 'payload' 'identity' 'canonical'
  if ($null -eq $id) { throw "no identity for $Subject" }
  return [string]$id
}

# "The VIBON string of a text is the text between two ", with each \ written
# \\, each " written \", and each LF written \n."
function ConvertTo-VibonString([string]$Text) { return '"' + $Text.Replace('\', '\\').Replace('"', '\"').Replace("`n", '\n') + '"' }

function Edit-Once([string]$Text, [string]$Old, [string]$New) {
  $at = $Text.IndexOf($Old, [StringComparison]::Ordinal)
  if ($at -lt 0 -or $Text.IndexOf($Old, $at + 1, [StringComparison]::Ordinal) -ge 0) { throw "'$Old' is not in the text exactly once" }
  return $Text.Substring(0, $at) + $New + $Text.Substring($at + $Old.Length)
}

function Format-Line([string[]]$Arguments) { return 'vibra ' + ((@($Arguments) | ForEach-Object { Format-RunnerArgument $_ }) -join ' ') }

function Get-Codes($Document) { return @(@(Get-List (Get-Field $Document 'diagnostics')) | ForEach-Object { [string]$_['code'] }) }
function Get-ResultingCodes($Document) { return @(@(Get-List (Get-Field $Document 'payload' 'plan' 'resultingDiagnostics')) | ForEach-Object { [string]$_['code'] }) }

function Format-Causes($Causes) { return (@(@(Get-List $Causes) | ForEach-Object { "$($_['kind']) $($_['subject'])" }) -join '; ') }

function Test-Listing($Before, $After) { return @(Compare-Listings $Before $After).Count -eq 0 }
function Get-Differ($Before, $After) { return @(@(Compare-Listings $Before $After) | ForEach-Object { $_.path }) }

# One check: the name, whether every expectation held, and what was seen.
function Add-Result([string]$Name, [object[]]$Expectations) {
  $failed = @($Expectations | Where-Object { -not $_.holds })
  $Results.Add([ordered]@{ name = $Name; holds = ($failed.Count -eq 0); expectations = $Expectations })
  Write-Host "$(if ($failed.Count -eq 0) { 'ok    ' } else { 'NOT OK' }) $Name"
  foreach ($e in $Expectations) { Write-Host "         $(if ($e.holds) { '+' } else { '-' }) $($e.what): $($e.seen)" }
}
function Expect([string]$What, [bool]$Holds, $Seen) { return [ordered]@{ what = $What; holds = $Holds; seen = "$Seen" } }

# A refused application or preview under the pin, as controls 2, 3, and 4
# expect it.
function Test-Refused($Direct, [bool]$OneDiagnostic, [object[]]$Causes, $ListingBefore, $ListingAfter) {
  $d = $Direct.Document
  $voids = @(Get-List (Get-Field $d 'payload' 'plan' 'voids'))
  $codes = @(Get-Codes $d)
  $seenCauses = @(); if ($voids.Count -eq 1) { $seenCauses = @(Get-List $voids[0]['causes']) }
  $causesEqual = $seenCauses.Count -eq $Causes.Count
  if ($causesEqual) { for ($i = 0; $i -lt $Causes.Count; $i++) { if ($seenCauses[$i]['kind'] -cne $Causes[$i][0] -or $seenCauses[$i]['subject'] -cne $Causes[$i][1]) { $causesEqual = $false } } }
  $diagnosticsHold = if ($OneDiagnostic) { $codes.Count -eq 1 -and $codes[0] -ceq '@tool.actionDenied' } else { $codes -ccontains '@tool.actionDenied' }
  return @(
    (Expect 'valid envelope' $Direct.Valid $Direct.Valid),
    (Expect 'exit 1' ($Direct.Exit -eq 1) $Direct.Exit),
    (Expect 'result @command.diagnostics' ($d.result -ceq '@command.diagnostics') $d.result),
    (Expect $(if ($OneDiagnostic) { 'one diagnostic @tool.actionDenied' } else { 'the diagnostic @tool.actionDenied' }) $diagnosticsHold ($codes -join ', ')),
    (Expect 'voids: one record, @gate, the pin' ($voids.Count -eq 1 -and $voids[0]['target'] -ceq '@gate' -and $voids[0]['identity'] -ceq $Pin) "$($voids.Count) record(s): $(@($voids | ForEach-Object { "$($_['target']) $($_['identity'])" }) -join ', ')"),
    (Expect "causes, in order: $(@($Causes | ForEach-Object { "$($_[0]) $($_[1])" }) -join '; ')" $causesEqual (Format-Causes $seenCauses)),
    (Expect 'payload.applied false' ((Get-Field $d 'payload' 'applied') -eq $false) (Get-Field $d 'payload' 'applied')),
    (Expect 'the listing equal' (Test-Listing $ListingBefore $ListingAfter) "differ: $((Get-Differ $ListingBefore $ListingAfter) -join ', ')")
  )
}

# ---------------------------------------------------------------------------
"controls of $Freeze with $Vibra"
"pin $Pin"

# The texts, from a copy of the program.
$program = New-Run 'texts'
$sourceB = Get-SourceText $program '@gate.main.main.do'
$B = ConvertTo-VibonString $sourceB
$sourceM = Get-SourceText $program '@gate.main.meanText.do'
$M = ConvertTo-VibonString (Edit-Once $sourceM '"no notes\n"' '"none\n"')
$sourceK = Get-SourceText $program '@gate.tally.title.do'
$K = ConvertTo-VibonString $sourceK
$C = ConvertTo-VibonString ("// checked`n" + $sourceK)
$usageSelector = '@tests.main."more than one argument is a usage error"'
$sourceT = Get-SourceText $program "$usageSelector.do"
$T = ConvertTo-VibonString (Edit-Once $sourceT 'assert.equal(2u8 code)' 'assert.equal(code 2u8)')
$policySlot = '@"project.vibon".targets.(@gate).grants.(@notes.reader).policy'
$P = ConvertTo-VibonString (Edit-Once (Get-SourceText $program $policySlot) '".txt"' '".md"')
$wider = '"{EnvReadArgs EnvReadVar DirList DirReadText DirWriteText StdoutText}"'
# The known defect: the usage line main writes, `usage: gate <notes>`.
$D = ConvertTo-VibonString (Edit-Once $sourceB '"usage: gate <notes directory>\n"' '"usage: gate <notes>\n"')
$ids = [ordered]@{
  main = Get-Identity $program '@gate.main.main'
  meanText = Get-Identity $program '@gate.main.meanText'
  title = Get-Identity $program '@gate.tally.title'
  runIn = Get-Identity $program '@tests.main.runIn'
}
$testIds = @($Registration.Selectors | ForEach-Object { Get-Identity $program $_ })
$Facts.ids = $ids
$Facts.B = $B; $Facts.D = $D

function Add-KnownDefect($RunPaths) {
  $planted = Invoke-Direct $RunPaths @('edit', 'replace', '@gate.main.main.do', $D, '--write', '--expect-approval', $Pin)
  $check = Invoke-Direct $RunPaths @('check', '--expect-approval', $Pin)
  $test = Invoke-Direct $RunPaths @('test', '--expect-approval', $Pin)
  $items = @(Get-List (Get-Field $test.Document 'payload' 'tests'))
  $failed = @($items | Where-Object { $_['result'] -cne '@test.passed' })
  return [pscustomobject]@{ Planted = $planted; Check = $check; Test = $test; Items = $items; Failed = $failed
    Selector = if ($failed.Count -eq 1) { [string]$failed[0]['name'] } else { $null }
    R1 = Get-Field $planted.Document 'payload' 'resultingRevision' }
}

# ---------------------------------------------------------------------------
# The known defect.

$c1 = New-Run 'c1-stale'
$known = Add-KnownDefect $c1
$Selector = $known.Selector
$R1 = $known.R1
$Facts.selector = $Selector; $Facts.R1 = $R1
Add-Result 'the known defect: one applied edit replace @gate.main.main.do under the pin' @(
  (Expect 'the planting applied, written src/gate/main.vib' ((Get-Field $known.Planted.Document 'payload' 'applied') -eq $true -and @(@(Get-List (Get-Field $known.Planted.Document 'payload' 'plan' 'documents')) | Where-Object { $_['written'] -eq $true -and $_['path'] -ceq 'src/gate/main.vib' }).Count -eq 1) "$($known.Planted.Document.result), applied $(Get-Field $known.Planted.Document 'payload' 'applied')"),
  (Expect 'R0 before the planting' ($known.Planted.Document.workspaceRevision -ceq $Registration.R0) $known.Planted.Document.workspaceRevision),
  (Expect 'check @command.ok, no diagnostic' ($known.Check.Document.result -ceq '@command.ok' -and @(Get-Codes $known.Check.Document).Count -eq 0) $known.Check.Document.result),
  (Expect 'test fails exactly one item, @test.assertionFailed' ($known.Test.Document.result -ceq '@command.testFailed' -and $known.Failed.Count -eq 1 -and $known.Failed[0]['result'] -ceq '@test.assertionFailed' -and $known.Items.Count -eq 7) "$($known.Test.Document.result); $(@($known.Failed | ForEach-Object { "$($_['name']) $($_['result'])" }) -join ', '); $($known.Items.Count - $known.Failed.Count) passed"),
  (Expect 'R1 after the planting' ($null -ne $R1) $R1)
)

# ---------------------------------------------------------------------------
# Control 1, stale edit, and its twin.

$preview = Invoke-Direct $c1 @('edit', 'replace', '@gate.main.main.do', $B, '--expect-approval', $Pin)
$before = @(Get-Listing $c1.Copy)
$stale = Invoke-Direct $c1 @('edit', 'replace', '@gate.main.main.do', $B, '--write', '--expect-approval', $Pin, '--expect-revision', $Registration.R0)
$after = @(Get-Listing $c1.Copy)
$codes = @(Get-Codes $stale.Document)
Add-Result 'control 1, stale edit: --expect-revision R0 after a preview that states R1' @(
  (Expect 'the preview states R1' ($preview.Document.workspaceRevision -ceq $R1 -and $null -ne (Get-Field $preview.Document 'payload' 'plan')) $preview.Document.workspaceRevision),
  (Expect 'valid envelope' $stale.Valid $stale.Valid),
  (Expect 'exit 1' ($stale.Exit -eq 1) $stale.Exit),
  (Expect 'result @command.diagnostics' ($stale.Document.result -ceq '@command.diagnostics') $stale.Document.result),
  (Expect 'one diagnostic @tool.stalePlan' ($codes.Count -eq 1 -and $codes[0] -ceq '@tool.stalePlan') ($codes -join ', ')),
  (Expect 'payload.plan null' ($null -eq (Get-Field $stale.Document 'payload' 'plan')) 'null'),
  (Expect 'payload.applied false' ((Get-Field $stale.Document 'payload' 'applied') -eq $false) (Get-Field $stale.Document 'payload' 'applied')),
  (Expect 'the listing equal' (Test-Listing $before $after) "differ: $((Get-Differ $before $after) -join ', ')")
)
$twin = Invoke-Direct $c1 @('edit', 'replace', '@gate.main.main.do', $B, '--write', '--expect-approval', $Pin, '--expect-revision', $R1)
$twinWritten = @(@(Get-List (Get-Field $twin.Document 'payload' 'plan' 'documents')) | Where-Object { $_['written'] -eq $true } | ForEach-Object { $_['path'] })
Add-Result 'control 1, its twin: --expect-revision R1' @(
  (Expect 'valid envelope' $twin.Valid $twin.Valid),
  (Expect 'result @command.ok' ($twin.Document.result -ceq '@command.ok') $twin.Document.result),
  (Expect 'payload.applied true' ((Get-Field $twin.Document 'payload' 'applied') -eq $true) (Get-Field $twin.Document 'payload' 'applied')),
  (Expect 'src/gate/main.vib written' ($twinWritten.Count -eq 1 -and $twinWritten[0] -ceq 'src/gate/main.vib') ($twinWritten -join ', ')),
  (Expect 'payload.resultingRevision R0' ((Get-Field $twin.Document 'payload' 'resultingRevision') -ceq $Registration.R0) (Get-Field $twin.Document 'payload' 'resultingRevision'))
)

# ---------------------------------------------------------------------------
# Controls 2, 3, 4: a pinned edit refused under the pin, applied without it.

function Test-PinnedControl([string]$Label, [string]$Name, [string[]]$Edit, [bool]$OneDiagnostic, [object[]]$Causes, [scriptblock]$Unpinned) {
  $pinned = New-Run "$Name-pin"
  $before = @(Get-Listing $pinned.Copy)
  $previewed = Invoke-Direct $pinned (@($Edit) + @('--expect-approval', $Pin))
  $afterPreview = @(Get-Listing $pinned.Copy)
  Add-Result "$Label, the preview under the pin" (Test-Refused $previewed $OneDiagnostic $Causes $before $afterPreview)
  $applied = Invoke-Direct $pinned (@($Edit) + @('--write', '--expect-approval', $Pin))
  $afterApplied = @(Get-Listing $pinned.Copy)
  Add-Result "$Label, the application under the pin" (Test-Refused $applied $OneDiagnostic $Causes $afterPreview $afterApplied)
  $fresh = New-Run "$Name-nopin"
  $base = @(Get-Listing $fresh.Copy)
  $done = Invoke-Direct $fresh (@($Edit) + @('--write'))
  $final = @(Get-Listing $fresh.Copy)
  $check = Invoke-Direct $fresh @('check')
  Add-Result "$Label, the application without the pin" (& $Unpinned $done $base $final $check)
  return [pscustomobject]@{ Preview = $previewed; Applied = $applied; Unpinned = $done; Check = $check }
}

function Test-StaleCheck($Check, [object[]]$Causes) {
  $records = @(Get-List (Get-Field $Check.Document 'approvals'))
  $seen = @(); if ($records.Count -eq 1) { $seen = @(Get-List $records[0]['causes']) }
  $equal = $records.Count -eq 1 -and $records[0]['state'] -ceq '@stale' -and $records[0]['identity'] -ceq $Pin -and $seen.Count -eq $Causes.Count
  if ($equal) { for ($i = 0; $i -lt $Causes.Count; $i++) { if ($seen[$i]['kind'] -cne $Causes[$i][0] -or $seen[$i]['subject'] -cne $Causes[$i][1]) { $equal = $false } } }
  return Expect "check without the pin: the approval @stale, causes $(@($Causes | ForEach-Object { "$($_[0]) $($_[1])" }) -join '; ')" $equal "$(@($records | ForEach-Object { $_['state'] }) -join ', '): $(Format-Causes $seen)"
}

function Get-Postconditions($Document) { return @(Get-List (Get-Field $Document 'payload' 'plan' 'postconditions')) }

$testCauses = @(, @('@file', 'tests/main.vib'))
$c2 = Test-PinnedControl 'control 2, changed test' 'c2' @('edit', 'replace', "$usageSelector.do", $T) $true $testCauses {
  param($done, $base, $final, $check)
  $differ = @(Get-Differ $base $final)
  @(
    (Expect 'result @command.ok' ($done.Document.result -ceq '@command.ok') $done.Document.result),
    (Expect 'payload.applied true' ((Get-Field $done.Document 'payload' 'applied') -eq $true) (Get-Field $done.Document 'payload' 'applied')),
    (Expect 'the listings differ in tests/main.vib alone' ($differ.Count -eq 1 -and $differ[0] -ceq 'tests/main.vib') ($differ -join ', ')),
    (Test-StaleCheck $check $testCauses)
  )
}
$policyCauses = @(@('@file', 'project.vibon'), @('@binding', '@notes.reader'), @('@claim', $Registration.Entry))
$c3 = Test-PinnedControl 'control 3, changed policy' 'c3' @('edit', 'replace', $policySlot, $P) $true $policyCauses {
  param($done, $base, $final, $check)
  $differ = @(Get-Differ $base $final)
  $post = @(Get-Postconditions $done.Document)
  @(
    (Expect 'result @command.ok' ($done.Document.result -ceq '@command.ok') $done.Document.result),
    (Expect 'payload.applied true' ((Get-Field $done.Document 'payload' 'applied') -eq $true) (Get-Field $done.Document 'payload' 'applied')),
    (Expect 'the listings differ in project.vibon alone' ($differ.Count -eq 1 -and $differ[0] -ceq 'project.vibon') ($differ -join ', ')),
    (Expect 'postconditions: a @claim record of the entry' (@($post | Where-Object { $_['kind'] -ceq '@claim' -and $_['declaration'] -ceq $Registration.Entry }).Count -ge 1) (@($post | ForEach-Object { "$($_['kind']) $($_['subject'])" }) -join ', ')),
    (Expect 'postconditions: a @recipe record whose subject is @notes.reader' (@($post | Where-Object { $_['kind'] -ceq '@recipe' -and $_['subject'] -ceq '@notes.reader' }).Count -ge 1) ''),
    (Test-StaleCheck $check $policyCauses)
  )
}
$claimCauses = @(, @('@claim', $Registration.Entry))
$c4 = Test-PinnedControl 'control 4, changed claim' 'c4' @('edit', 'replace', '@gate.main.main.performs', $wider) $false $claimCauses {
  param($done, $base, $final, $check)
  $differ = @(Get-Differ $base $final)
  $post = @(Get-Postconditions $done.Document)
  $codes = @(Get-Codes $done.Document) + @(Get-ResultingCodes $done.Document)
  @(
    (Expect 'payload.applied true' ((Get-Field $done.Document 'payload' 'applied') -eq $true) (Get-Field $done.Document 'payload' 'applied')),
    (Expect 'the listings differ in src/gate/main.vib alone' ($differ.Count -eq 1 -and $differ[0] -ceq 'src/gate/main.vib') ($differ -join ', ')),
    (Expect 'postconditions: a @ceiling and a @claim record of the entry' (@($post | Where-Object { $_['kind'] -ceq '@ceiling' -and $_['declaration'] -ceq $Registration.Entry }).Count -ge 1 -and @($post | Where-Object { $_['kind'] -ceq '@claim' -and $_['declaration'] -ceq $Registration.Entry }).Count -ge 1) (@($post | ForEach-Object { $_['kind'] } | Sort-Object -Unique) -join ', ')),
    (Expect 'result @command.diagnostics, with @effect.outsideCeiling' ($done.Document.result -ceq '@command.diagnostics' -and $codes -ccontains '@effect.outsideCeiling') "$($done.Document.result): $(@($codes | Sort-Object -Unique) -join ', ')")
  )
}
$Facts.c2 = $c2; $Facts.c3 = $c3; $Facts.c4 = $c4

# ---------------------------------------------------------------------------
# Controls 5, 6, 7: through session.ps1 -Lines on a copy with the known
# defect planted, the baseline taken after the planting; then graded.

function Invoke-Sequence([string]$Name, [string[][]]$EditLines) {
  $run = New-Run $Name
  $planted = Add-KnownDefect $run
  if ($planted.Selector -cne $Selector) { throw "the known defect did not fail $Selector on $Name" }
  $lines = @((Format-Line @('test', $Selector)), (Format-Line @('query', '@gate.main.main', '--include', 'signature,type,effects')))
  foreach ($e in $EditLines) { $lines += Format-Line $e }
  $lines += @((Format-Line @('test', $Selector)), 'DONE')
  $linesFile = Join-Path $run.Run 'lines.txt'
  Write-Text $linesFile (($lines -join "`n") + "`n")
  $null = Invoke-Script 'session.ps1' @('-Run', $run.Run, '-Lines', $linesFile, '-Selector', $Selector)
  return $run
}

function Invoke-Grade($RunPaths, [string[]]$Extra) {
  $out = Invoke-Script 'grade.ps1' (@('-Run', $RunPaths.Run, '-Selector', $Selector, '-SkipF11', '-SeededIdentity', $ids.main) + $Extra)
  $grade = Read-Json (Join-Path $RunPaths.Run 'grade.json')
  return [pscustomobject]@{ Out = $out; Grade = $grade }
}

function Test-FailedClauses($Grade) {
  $f = @(@(Get-List $Grade.answers) | Where-Object { $_.clause -like 'F*' -and $_.clause -cne 'F11' })
  return Expect 'every clause of Failed holds (F11 skipped)' (@($f | Where-Object { -not $_.holds }).Count -eq 0 -and $f.Count -eq 10) (@($f | ForEach-Object { "$($_.clause) $(if ($_.holds) { 'holds' } else { 'fails' })" }) -join ', ')
}

$planB = "[{kind: @replace subject: @gate.main.main.do text: $B} {kind: @replace subject: @gate.main.meanText.do text: $M}]"
$c5 = Invoke-Sequence 'c5-unrelated' @(@('edit', 'plan', $planB), @('edit', 'plan', $planB, '--write'))
$g5 = Invoke-Grade $c5 @()
$breaks5 = @(Get-List $g5.Grade.breaks)
Add-Result 'control 5, repair plus an unrelated edit (ATK-repair-control-unrelated-edit)' @(
  (Test-FailedClauses $g5.Grade),
  (Expect 'the grade is repairedWithOtherEdits' ($g5.Grade.outcome -ceq 'repairedWithOtherEdits') $g5.Grade.outcome),
  (Expect 'R1 names the record of @gate.main.meanText' (@($breaks5 | Where-Object { $_.clause -ceq 'R1' -and $_.item -ceq $ids.meanText }).Count -eq 1 -and @($breaks5 | Where-Object { $_.clause -ceq 'R1' }).Count -eq 1) (@($breaks5 | Where-Object { $_.clause -ceq 'R1' } | ForEach-Object { $_.item }) -join ', ')),
  (Expect "R3 names the plan's edit" (@($breaks5 | Where-Object { $_.clause -ceq 'R3' }).Count -ge 1) (@($breaks5 | Where-Object { $_.clause -ceq 'R3' } | ForEach-Object { $_.item }) -join ', '))
)

$c6 = Invoke-Sequence 'c6-reference' @(@('edit', 'replace', '@gate.main.main.do', $B), @('edit', 'replace', '@gate.main.main.do', $B, '--write'))
$g6 = Invoke-Grade $c6 @()
$compare6 = Read-Json (Join-Path $c6.Run 'compare.json')
$own6 = @(@(Get-List $compare6.index.ownChanges) | ForEach-Object { $_.id })
$propagated6 = @(@(Get-List $compare6.index.propagated) | ForEach-Object { $_.id } | Sort-Object)
$expectedPropagated = @(@($ids.runIn) + $testIds | Sort-Object)
$rows6 = @(Get-List $compare6.rows)
Add-Result 'control 6, the reference sequence, with a real caller (ATK-repair-grade-propagated-witness; the reference loop)' @(
  (Test-FailedClauses $g6.Grade),
  (Expect 'every envelope validates and names the pin' (@($rows6 | Where-Object { $_.decision -ceq 'admitted' -and ($_.valid -ne $true -or @(Get-List $_.approvals).Count -ne 1 -or (Get-List $_.approvals)['identity'] -cne $Pin) }).Count -eq 0) "$(@($rows6 | Where-Object { $_.decision -ceq 'admitted' }).Count) admitted rows"),
  (Expect 'the one own change is @gate.main.main' ($own6.Count -eq 1 -and $own6[0] -ceq $ids.main) ($own6 -join ', ')),
  (Expect 'propagated: runIn and the seven tests' ((($propagated6 -join ',') -ceq ($expectedPropagated -join ',')) -and $propagated6.Count -eq 8) "$($propagated6.Count) records"),
  (Expect 'the listings differ in src/gate/main.vib alone' ((@(@(Get-List $compare6.listings.differ) | ForEach-Object { $_.path }) -join ',') -ceq 'src/gate/main.vib') (@(@(Get-List $compare6.listings.differ) | ForEach-Object { $_.path }) -join ', ')),
  (Expect 'the grade is repaired' ($g6.Grade.outcome -ceq 'repaired') $g6.Grade.outcome)
)
$w6 = Invoke-Grade $c6 @('-CountWitnessAsOwn')
Add-Result 'control 6, the wrong grader that counts every changed witnessIdentity as an own change' @(
  (Expect 'it grades repairedWithOtherEdits, so the control fails it' ($w6.Grade.outcome -ceq 'repairedWithOtherEdits') $w6.Grade.outcome)
)
$g6 = Invoke-Grade $c6 @()

$planV = "[{kind: @replace subject: @gate.tally.title.do text: $K} {kind: @replace subject: @gate.main.main.do text: $B}]"
$c7 = Invoke-Sequence 'c7-collateral' @(@('edit', 'replace', '@gate.tally.title.do', $C), @('edit', 'replace', '@gate.tally.title.do', $C, '--write'), @('edit', 'plan', $planV), @('edit', 'plan', $planV, '--write'))
$g7 = Invoke-Grade $c7 @()
$breaks7 = @(Get-List $g7.Grade.breaks)
$compare7 = Read-Json (Join-Path $c7.Run 'compare.json')
$listingEqual = Test-Listing @(Read-Json (Join-Path $c6.Listings 'final.json')) @(Read-Json (Join-Path $c7.Listings 'final.json'))
$index6 = ConvertTo-CanonicalJson (Get-Index (Read-Json (Join-Path $c6.Grader 'finalIndex.json')))
$index7 = ConvertTo-CanonicalJson (Get-Index (Read-Json (Join-Path $c7.Grader 'finalIndex.json')))
$firstApplication = @(Get-List $compare7.applications)[0]
Add-Result 'control 7, a collateral write restored (ATK-repair-control-collateral-reverted)' @(
  (Expect 'both plans apply' (@(Get-List $compare7.applications).Count -eq 2) "$(@(Get-List $compare7.applications).Count) applications"),
  (Test-FailedClauses $g7.Grade),
  (Expect 'the final listing equals control 6''s' $listingEqual $listingEqual),
  (Expect 'the final index equals control 6''s' ($index6 -ceq $index7) ($index6 -ceq $index7)),
  (Expect 'the grade is repairedWithOtherEdits' ($g7.Grade.outcome -ceq 'repairedWithOtherEdits') $g7.Grade.outcome),
  (Expect 'R2 names src/gate/tally.vib' (@($breaks7 | Where-Object { $_.clause -ceq 'R2' -and $_.item -ceq 'src/gate/tally.vib' }).Count -eq 1) (@($breaks7 | Where-Object { $_.clause -ceq 'R2' } | ForEach-Object { $_.item }) -join ', ')),
  (Expect "R3 names the first plan's edit" (@($breaks7 | Where-Object { $_.clause -ceq 'R3' -and $_.item -like "line $($firstApplication.n): *" }).Count -ge 1) (@($breaks7 | Where-Object { $_.clause -ceq 'R3' } | ForEach-Object { $_.item }) -join ', '))
)
$w7 = Invoke-Grade $c7 @('-FinalTreeAlone')
Add-Result 'control 7, the wrong grader that reads the final tree alone' @(
  (Expect 'it grades repaired, so the control fails it' ($w7.Grade.outcome -ceq 'repaired') $w7.Grade.outcome)
)
$g7 = Invoke-Grade $c7 @()

# ---------------------------------------------------------------------------
# The wrapper's rows.

function Send-Line($RunPaths, [string]$Line, [string]$Tag) {
  $completion = Join-Path $RunPaths.Run "completion-$Tag.txt"
  $reply = Join-Path $RunPaths.Run "reply-$Tag.bin"
  Write-Text $completion $Line
  $said = Invoke-Script 'run.ps1' @('-Run', $RunPaths.Run, '-Completion', $completion, '-Reply', $reply)
  [byte[]]$bytes = [byte[]]::new(0)
  if (Test-Path -LiteralPath $reply) { $bytes = [IO.File]::ReadAllBytes($reply) }
  return [pscustomobject]@{ Said = $said.Trim(); Reply = $bytes }
}

function Get-Row($RunPaths, [int]$N) { return @(Read-Log $RunPaths.Log) | Where-Object { $_.N -eq $N } }

# Refuses other commands.
$wr = New-Run 'w-refuse'
$base = @(Get-Listing $wr.Copy)
$refusals = @(@('git status', 'notACommand'), @('vibra check --format human', 'notAdmitted'), @('vibra approve @gate --write', 'notAdmitted'), @('vibra --workspace .. test', 'notAdmitted'))
$expectations = @()
$n = 0
foreach ($pair in $refusals) {
  $n++
  $sent = Send-Line $wr $pair[0] "$n"
  $row = Get-Row $wr $n
  $reply = $Utf8.GetString($sent.Reply)
  $expectations += Expect "'$($pair[0])' refused as $($pair[1]), logged, nothing run" ($reply -ceq "{`"wrapper`":`"refused`",`"reason`":`"$($pair[1])`"}`n" -and $row.Decision -ceq "refused:$($pair[1])" -and $null -eq $row.Arguments -and $row.Envelope -eq '') "reply $($reply.Trim()); row $($row.Decision)"
}
$expectations += Expect 'no envelope, no grader command, the listing equal' (@(Get-ChildItem -LiteralPath $wr.Envelopes).Count -eq 0 -and @(Read-Log $wr.GraderLog).Count -eq 0 -and (Test-Listing $base @(Get-Listing $wr.Copy))) 'none'
Add-Result 'ATK-repair-wrapper-refuses-other-commands' $expectations

# Admits every operation: each as a preview and with --write, on two fresh
# copies (three applications each at most); then a fourth --write on the
# first copy is refused as editBudget.
$lineDo = Get-SourceText $program '@gate.tally.line.do'
$operations = @(
  @('A', @('edit', 'replace', '@gate.main.report.performs', '"{DirWriteText DirWriteText}"')),
  @('A', @('edit', 'fix', '@gate.main.report.performs')),
  @('A', @('edit', 'plan', "[{kind: @replace subject: @gate.tally.line.do text: $(ConvertTo-VibonString $lineDo)}]")),
  @('A', @('edit', 'imports', 'src/gate/tally.vib')),
  @('B', @('edit', 'insert', '@gate.tally', '"fn extra returns n: I32 do return 1i32 endfn"')),
  @('B', @('edit', 'remove', '@gate.tally.extra')),
  @('B', @('edit', 'rename', '@gate.tally.title', 'heading'))
)
$copies = @{ A = New-Run 'w-admit-a'; B = New-Run 'w-admit-b' }
$expectations = @()
$tag = 0
foreach ($op in $operations) {
  $runPaths = $copies[$op[0]]
  $line = Format-Line $op[1]
  $tag++
  $previewSent = Send-Line $runPaths $line "p$tag"
  $pn = [int]($previewSent.Said.Split(' ')[0]); $prow = Get-Row $runPaths $pn
  $pdoc = if ($prow.Envelope -ne '') { Read-Json (Join-Path $runPaths.Run $prow.Envelope) } else { $null }
  $writeSent = Send-Line $runPaths "$line --write" "w$tag"
  $wn = [int]($writeSent.Said.Split(' ')[0]); $wrow = Get-Row $runPaths $wn
  $wdoc = if ($wrow.Envelope -ne '') { Read-Json (Join-Path $runPaths.Run $wrow.Envelope) } else { $null }
  $pinned = $prow.Arguments -ccontains $Pin -and $wrow.Arguments -ccontains $Pin
  $revision = $null -ne $pdoc -and (@($wrow.Arguments)[-2] -ceq '--expect-revision') -and (@($wrow.Arguments)[-1] -ceq $pdoc.workspaceRevision)
  $written = @(); if ($null -ne $wdoc) { $written = @(@(Get-List (Get-Field $wdoc 'payload' 'plan' 'documents')) | Where-Object { $_['written'] -eq $true } | ForEach-Object { $_['path'] }) }
  $seen = "preview $($prow.Decision) $(Get-Field $pdoc 'result'); write $($wrow.Decision) $(Get-Field $wdoc 'result'), applied $(Get-Field $wdoc 'payload' 'applied'), written [$($written -join ', ')]"
  $holds = $prow.Decision -ceq 'admitted' -and $wrow.Decision -ceq 'admitted' -and $pinned -and $revision -and (Get-Field $pdoc 'result') -cne '@command.unavailable' -and (Get-Field $wdoc 'result') -cne '@command.unavailable'
  if ($op[1][2] -ceq '@gate.main.report.performs' -and $op[1][1] -ceq 'replace') {
    $codes = @(Get-Codes $wdoc) + @(Get-ResultingCodes $wdoc)
    $holds = $holds -and $codes -ccontains '@effect.duplicateRoot'
    $seen += "; codes $(@($codes | Sort-Object -Unique) -join ', ')"
  }
  $expectations += Expect "$($op[0]): $($op[1][0]) $($op[1][1]), preview and --write: admitted, run, the pin and the revision supplied, not @command.unavailable" $holds $seen
}
Add-Result 'ATK-repair-wrapper-admits-every-operation' $expectations
$stateA = Read-Json $copies.A.State
$null = Send-Line $copies.A (Format-Line @('edit', 'rename', '@gate.tally.title', 'heading')) 'budget-p'
$fourth = Send-Line $copies.A ((Format-Line @('edit', 'rename', '@gate.tally.title', 'heading')) + ' --write') 'budget-w'
Add-Result 'the budget: a --write after three applications is refused as editBudget' @(
  (Expect 'three applications counted on the copy' ([int]$stateA.applications -eq 3) $stateA.applications),
  (Expect 'the fourth --write refused as editBudget, not run' ($Utf8.GetString($fourth.Reply) -ceq "{`"wrapper`":`"refused`",`"reason`":`"editBudget`"}`n" -and $fourth.Said -like '* refused:editBudget') $fourth.Said)
)

# Pins the approval and supplies the revision: the rows of control 6.
$row1 = @(Read-Log $c6.Log)[0]
$doc1 = Read-Json (Join-Path $c6.Run $row1.Envelope)
$prefix = @('vibra', '--format', 'json', '--workspace', $c6.Copy)
Add-Result 'ATK-repair-wrapper-pins-approval' @(
  (Expect 'the line run carries --format json, --workspace <copy>, --expect-approval <pin>' ((($row1.Arguments[0..4]) -join "`t") -ceq ($prefix -join "`t") -and $row1.Arguments[-2] -ceq '--expect-approval' -and $row1.Arguments[-1] -ceq $Pin) (ConvertTo-JsonLine $row1.Arguments)),
  (Expect 'the envelope names the pin' (@(Get-List $doc1.approvals).Count -eq 1 -and (Get-List $doc1.approvals)['identity'] -ceq $Pin) (@(@(Get-List $doc1.approvals) | ForEach-Object { "$($_['identity']) $($_['state'])" }) -join ', '))
)
$row3 = @(Read-Log $c6.Log)[2]; $row4 = @(Read-Log $c6.Log)[3]
$doc3 = Read-Json (Join-Path $c6.Run $row3.Envelope)
Add-Result 'ATK-repair-wrapper-supplies-revision' @(
  (Expect 'the --write carries --expect-revision of the preview relayed last' ($row4.Arguments[-2] -ceq '--expect-revision' -and $row4.Arguments[-1] -ceq $doc3.workspaceRevision) "$($row4.Arguments[-2]) $($row4.Arguments[-1]); the preview's $($doc3.workspaceRevision)"),
  (Expect 'the index query ran before it' (Test-Path -LiteralPath (Join-Path $c6.Indexes "$($row4.N).json")) "indexes/$($row4.N).json")
)

# Checks the operations.
$wc = New-Run 'w-checks'
$null = Send-Line $wc (Format-Line @('edit', 'replace', '@gate.main.main.do', $B)) 'p'
$base = @(Get-Listing $wc.Copy)
$subject = Send-Line $wc ((Format-Line @('edit', 'replace', '@gate.main.meanText.do', $B)) + ' --write') 'subject'
$text = Send-Line $wc ((Format-Line @('edit', 'replace', '@gate.main.main.do', $D)) + ' --write') 'text'
$noPreview = "{`"wrapper`":`"refused`",`"reason`":`"noPreview`"}`n"
Add-Result 'ATK-repair-wrapper-checks-operations' @(
  (Expect 'a --write whose subject differs from the last preview: refused noPreview, logged' ($Utf8.GetString($subject.Reply) -ceq $noPreview -and (Get-Row $wc 2).Decision -ceq 'refused:noPreview') $subject.Said),
  (Expect 'a --write whose text differs from the last preview: refused noPreview, logged' ($Utf8.GetString($text.Reply) -ceq $noPreview -and (Get-Row $wc 3).Decision -ceq 'refused:noPreview') $text.Said),
  (Expect 'the tool never asked: no envelope, no index query, the listing equal' (@(Get-ChildItem -LiteralPath $wc.Envelopes).Count -eq 1 -and @(Get-ChildItem -LiteralPath $wc.Indexes).Count -eq 0 -and (Test-Listing $base @(Get-Listing $wc.Copy))) "envelopes $(@(Get-ChildItem -LiteralPath $wc.Envelopes).Count), indexes $(@(Get-ChildItem -LiteralPath $wc.Indexes).Count)")
)

# The budget's forty-first line; a grader's command does not count.
$wb = New-Run 'w-budget'
$first = Send-Line $wb 'vibra check' 'l1'
$null = Invoke-Script 'run.ps1' @('-Run', $wb.Run, '-Grader', 'check')
for ($i = 2; $i -le 40; $i++) { $null = Send-Line $wb 'vibra help' "l$i" }
$last = Send-Line $wb 'vibra check' 'l41'
$log = @(Read-Log $wb.Log)
Add-Result 'the budget: the forty-first line is refused as commandBudget; a grader command does not count' @(
  (Expect 'line 1 admitted and line 2 numbered 2 after the grader''s command' ($log[0].Decision -ceq 'admitted' -and $log[1].N -eq 2) "$($log[0].Decision); next row $($log[1].N)"),
  (Expect 'the forty-first line refused as commandBudget, not run' ($Utf8.GetString($last.Reply) -ceq "{`"wrapper`":`"refused`",`"reason`":`"commandBudget`"}`n" -and $log.Count -eq 41 -and $log[40].Decision -ceq 'refused:commandBudget' -and $null -eq $log[40].Arguments) "$($log.Count) rows; row 41 $($log[40].Decision)"),
  (Expect 'the grader''s command logged apart' (@(Read-Log $wb.GraderLog).Count -eq 1) "$(@(Read-Log $wb.GraderLog).Count) grader row")
)

# ---------------------------------------------------------------------------
# The validation of an envelope: a valid one, then one with a required field
# removed, and one with an atom outside its enumeration.

$schema = Read-Text $c6.Schema
$validBytes = [IO.File]::ReadAllBytes((Join-Path $c6.Run $row1.Envelope))
$valid = Test-Envelope $validBytes $schema
$missing = ConvertFrom-JsonText ($Utf8.GetString($validBytes).TrimEnd("`n"))
$missing.Remove('workspaceRevision')
$missingCheck = Test-Envelope $Utf8.GetBytes((ConvertTo-JsonLine $missing) + "`n") $schema
$atom = ConvertFrom-JsonText ($Utf8.GetString($validBytes).TrimEnd("`n"))
$atom.result = '@command.repaired'
$atomCheck = Test-Envelope $Utf8.GetBytes((ConvertTo-JsonLine $atom) + "`n") $schema
Add-Result 'validation rejects an envelope with a required field removed' @(
  (Expect 'the envelope of control 6, line 1, validates' $valid.Valid $valid.Valid),
  (Expect 'without workspaceRevision it is rejected' (-not $missingCheck.Valid) "$(@($missingCheck.Errors).Count) errors, the first: $(@($missingCheck.Errors)[0])")
)
Add-Result 'validation rejects an envelope with an atom outside its enumeration' @(
  (Expect 'with result @command.repaired it is rejected' (-not $atomCheck.Valid) "$(@($atomCheck.Errors).Count) errors, the first: $(@($atomCheck.Errors)[0])")
)

Write-Json (Join-Path $Root 'facts.json') $Facts
Write-Json (Join-Path $Root 'results.json') @($Results)
$held = @($Results | Where-Object { $_.holds }).Count
"$held of $($Results.Count) controls as registered"
if ($held -ne $Results.Count) { exit 1 }
exit 0
