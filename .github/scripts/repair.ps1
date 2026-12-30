# Run inside the Windows offline gate. This kit contains only the released
# fixture, the original repair helpers and the independent expected listings.
#Requires -Version 7.5
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$InstalledCli,
    [Parameter(Mandatory)][string]$Destination
)
. "$PSScriptRoot/examples/repair/common.ps1"
$cli = (Get-Item -LiteralPath $InstalledCli).FullName
$root = (New-Item -ItemType Directory -Path $Destination).FullName
$copy = Join-Path $root 'project under repair'
$oracle = Join-Path $PSScriptRoot 'oracle'
$before = Read-Json (Join-Path $oracle 'baseline.json')
$after = Read-Json (Join-Path $oracle 'final.json')
$pin = 'sha256:e9b7f0bd79174188247ee83c02bcd7d6fc11a63ae83936f7a2b3a691fae6f84e'
$selector = '@tests.main."a read past the reader''s limit is logged as exceeded"'
$schema = New-SchemaBundle $cli
$triple = 'x86_64-pc-windows-msvc'
$modulePath = 'src/gate/tally.vib'

function Assert-VibraListing($Expected) {
    $actual = @(Get-Listing $copy)
    if ($actual.Count -ne 15 -or (ConvertTo-CanonicalJson $actual) -cne (ConvertTo-CanonicalJson $Expected)) {
        throw 'The project files differ from the registered listing.'
    }
}

function Invoke-VibraObservation([string]$Label, [string[]]$Words,
                                [int]$Exit = 0, [string]$Result = '@command.ok',
                                [string]$Directory = $copy) {
    $line = @('--format', 'json') + $Words
    $ran = Invoke-Program -Program $cli -Arguments $line -Directory $Directory -Seconds 300
    Write-Bytes (Join-Path $root "evidence/$Label.json") $ran.Stdout
    Write-Bytes (Join-Path $root "evidence/$Label.stderr") $ran.Stderr
    $checked = Test-Envelope $ran.Stdout $schema
    if ($ran.TimedOut -or $ran.Exit -ne $Exit -or !$checked.Valid) {
        throw "$Label exit $($ran.Exit) validation $($checked.Errors -join ', ')"
    }
    $doc = $checked.Document
    $command = if ($Words[0] -ceq 'edit') { 'edit replace' } else { $Words[0] }
    if ($doc.command -cne $command -or $doc.result -cne $Result -or !$doc.limits.complete) {
        throw "$Label unexpected envelope $($doc.command) $($doc.result)"
    }
    if ($Result -ceq '@command.ok' -and ($doc.status -cne 'passed' -or $doc.diagnostics.Count)) {
        throw "$Label expected a diagnostic-free success"
    }
    Write-Host "$Label $command exit $Exit $Result $($doc.workspaceRevision)"
    return $doc
}

function Assert-VibraApproval($Doc, [string]$State = '@current') {
    if ($Doc.approvals.Count -ne 1 -or $Doc.approvals[0].target -cne '@gate' -or
        $Doc.approvals[0].identity -cne $pin -or $Doc.approvals[0].state -cne $State) {
        throw "Expected the registered approval to be $State"
    }
}

function Assert-VibraTests($Doc, [int]$Selected, [int]$Failed) {
    Assert-VibraApproval $Doc
    $body = $Doc.payload
    $failures = @($body.tests | Where-Object { $_.result -cne '@test.passed' })
    if ($body.selected -ne $Selected -or $body.tests.Count -ne $Selected -or
        $body.failed -ne $Failed -or $body.passed -ne ($Selected - $Failed) -or
        $failures.Count -ne $Failed -or $selector -cnotin $body.tests.name) {
        throw 'Unexpected release test selection or outcomes.'
    }
    if (!$Failed) { return }
    if ($failures[0].name -cne $selector -or $failures[0].result -cne '@test.assertionFailed') {
        throw 'The seed failed for a different reason.'
    }
    $failure = $failures[0].failure
    $log = 'a.txt: 2 lines\nb.txt: 3 lines\nc.txt: limit exceeded\n2 notes, 5 lines\nmetric: absent\n'
    $suffix = 'variant: @ok payload: {value: "' + $log + '"}}'
    if ($failure.kind -cne 'assertion' -or $failure.assertion -cne 'assert.equal' -or
        !$failure.expected.EndsWith($suffix, [StringComparison]::Ordinal) -or
        !$failure.actual.Equals($failure.expected.Replace('c.txt: limit exceeded', 'c: limit exceeded'),
                                [StringComparison]::Ordinal)) {
        throw 'The seeded failure must lose only the .txt suffix in the limit error.'
    }
    Write-Host "Verified the seeded log mismatch in the $Selected-test selection."
}

function Assert-VibraRefusal($Doc, [string]$Code) {
    if ($Doc.diagnostics.Count -ne 1 -or $Doc.diagnostics[0].code -cne $Code -or
        $Doc.status -cne 'refuted' -or $Doc.payload.applied) {
        throw "Expected refusal before a move with $Code"
    }
}

function Assert-VibraPlan($Doc, [bool]$Written) {
    Assert-VibraApproval $Doc
    $plan = $Doc.payload.plan
    $file = $plan.documents[0]
    $edit = $plan.edits[0]
    if (!$plan.complete -or $plan.voids.Count -or $plan.documents.Count -ne 1 -or
        $file.path -cne $modulePath -or $file.change -cne '@changed' -or
        $file.written -ne $Written -or $file.durable -ne $Written -or
        $Doc.payload.applied -ne $Written -or $plan.edits.Count -ne 1 -or
        $edit.path -cne $modulePath -or $edit.span.start -ne 2455 -or
        $edit.span.end -ne 2466 -or $edit.replacement -cne 'name') {
        throw 'Expected only title(name) to change to name in the error branch.'
    }
}

New-CopyFromDirectory (Join-Path $RepairDirectory 'seeded') $copy
Add-Provisioning $copy
Assert-VibraListing $before
$baseline = Invoke-VibraObservation 'baseline' @('check', '--expect-approval', $pin)
Assert-VibraApproval $baseline
$revision = $baseline.workspaceRevision
$all = Invoke-VibraObservation 'fail-all' @('test', '--expect-approval', $pin) 1 '@command.testFailed'
Assert-VibraTests $all 7 1
$selected = @('test', $selector, '--expect-approval', $pin)
$failed = Invoke-VibraObservation 'fail-selected' $selected 1 '@command.testFailed'
Assert-VibraTests $failed 1 1
$source = Invoke-VibraObservation 'query-source' @('query', '@gate.tally', '--include', 'source')
$proc = Invoke-VibraObservation 'query-procedure' @('query', '@gate.tally.readNote', '--include', 'signature,type,effects')
if ($source.payload.metadata.source.text -cne (Read-Text (Join-Path $copy $modulePath)) -or
    $proc.payload.subject -cne '@gate.tally.readNote' -or $proc.payload.identity.kind -cne '@proc') {
    throw 'Query did not recover the seeded module and procedure.'
}

# Use the quoted replacement operand from turn 7 of the repair registration.
$operand = Read-Text (Join-Path $oracle 'operand.txt')
$edit = @('edit', 'replace', '@gate.tally.readNote.do', $operand)
$preview = Invoke-VibraObservation 'preview' ($edit + @('--expect-approval', $pin))
Assert-VibraPlan $preview $false
if ($preview.workspaceRevision -cne $revision) { throw 'Preview used a different snapshot.' }
Assert-VibraListing $before
$wrong = 'sha256:' + ('0' * 64)
$write = $edit + @('--write', '--expect-approval', $pin, '--expect-revision', $revision)
$bad = Invoke-VibraObservation 'wrong-pin' ($edit + @('--write', '--expect-approval', $wrong)) 1 '@command.diagnostics'
Assert-VibraRefusal $bad '@project.staleApproval'
Assert-VibraListing $before
$bad = Invoke-VibraObservation 'wrong-revision' ($edit + @('--write', '--expect-approval', $pin, '--expect-revision', $wrong)) 1 '@command.diagnostics'
Assert-VibraRefusal $bad '@tool.stalePlan'
Assert-VibraListing $before
$testsFile = Join-Path $copy 'tests/main.vib'
$saved = [IO.File]::ReadAllBytes($testsFile)
try {
    Write-Bytes $testsFile ($saved + $Lf)
    $changed = @(Get-Listing $copy)
    $bad = Invoke-VibraObservation 'changed-test' ($edit + @('--write', '--expect-approval', $pin)) 1 '@command.diagnostics'
    Assert-VibraRefusal $bad '@project.staleApproval'
    Assert-VibraApproval $bad '@stale'
    if ('tests/main.vib' -cnotin $bad.approvals[0].causes.subject) { throw 'Missing test cause.' }
    Assert-VibraListing $changed
} finally {
    Write-Bytes $testsFile $saved
}
Assert-VibraListing $before
$written = Invoke-VibraObservation 'apply' $write
Assert-VibraPlan $written $true
if ($written.workspaceRevision -cne $revision -or $written.payload.resultingRevision -ceq $revision -or
    (ConvertTo-CanonicalJson $written.payload.plan.edits) -cne (ConvertTo-CanonicalJson $preview.payload.plan.edits)) {
    throw 'The write must match the preview and change the revision.'
}
Assert-VibraListing $after
Assert-VibraTests (Invoke-VibraObservation 'pass-selected' $selected) 1 0
Assert-VibraTests (Invoke-VibraObservation 'pass-all' @('test', '--expect-approval', $pin)) 7 0
$final = Invoke-VibraObservation 'repaired' @('check', '--expect-approval', $pin)
Assert-VibraApproval $final
Assert-VibraListing $after
if ($final.workspaceRevision -cne $written.payload.resultingRevision) { throw 'Unstable revision.' }
$build = Invoke-VibraObservation 'build' @('build', '@gate', '--target', $triple)
Assert-VibraApproval $build
$pair = $build.payload
$slot = Get-Sha256Hex $Utf8.GetBytes("vibraBuildSlotV1`0@gate`0$triple")
if ($build.workspaceRevision -cne $final.workspaceRevision -or $pair.target -cne '@gate' -or
    $pair.triple -cne $triple -or $pair.executable -cnotmatch "^\.vibra-build/$slot/g[0-9a-f]{32}/program\.exe$") {
    throw 'Build selected a different project, entry, platform or generation.'
}
$file = Join-Path $copy $pair.executable
$manifest = Join-Path (Split-Path -Parent $file) 'program.build.vibon'
$directory = Join-Path $copy ".vibra-build/$slot"
$record = Read-Text (Join-Path $directory 'current.vibon')
$exeBytes = [IO.File]::ReadAllBytes($file)
$identity = 'sha256:' + (Get-Sha256Hex $exeBytes)
$manifestBytes = [IO.File]::ReadAllBytes($manifest)
$manifestHash = 'sha256:' + (Get-Sha256Hex $manifestBytes)
Write-Bytes (Join-Path $root 'evidence/program.build.vibon') $manifestBytes
$generation = Split-Path -Leaf (Split-Path -Parent $file)
$selection = @(
    '{'
    '  format = @buildSelection.v1'
    '  target = @gate'
    "  triple = `"$triple`""
    "  generation = `"$generation`""
    "  executableDigest = `"$identity`""
    "  manifestDigest = `"$manifestHash`""
    '}'
    ''
) -join "`n"
if ($identity -cne $pair.artifactIdentity -or !$pair.manifest.Contains("artifactIdentity = `"$identity`"") -or
    !$pair.manifest.Contains("semanticIdentity = `"$($pair.semanticIdentity)`"") -or
    !$record.Equals($selection, [StringComparison]::Ordinal) -or
    (Test-Path -LiteralPath (Join-Path $directory 'previous.vibon'))) {
    throw 'Expected a single fresh generation naming both raw file digests.'
}
# Render only a copy of the compact response, outside the repaired project.
# The file selected by the build must already contain these exact bytes.
$previewRoot = Join-Path $root 'manifest preview'
$compact = Join-Path $previewRoot 'response.vibon'
Write-Text $compact $pair.manifest
$layout = Invoke-VibraObservation 'manifest-preview' @('fmt', 'response.vibon') -Directory $previewRoot
# Chapter 05 Formatting. The scratch directory has no snapshot, so the
# approval assessment is incomplete even though limits.complete is true.
$preview = $layout.payload
if ($null -ne $layout.workspaceRevision -or $preview.complete -or $preview.voids.Count -or
    $preview.path -cne 'response.vibon' -or !$preview.changed -or $preview.written -or
    $preview.durable -or !$preview.text) {
    throw 'Expected a syntax-only preview with no revision, write or approval effects.'
}
if (!(Read-Text $compact).Equals($pair.manifest, [StringComparison]::Ordinal)) {
    throw 'The preview changed the compact input.'
}
$formatted = $Utf8.GetBytes($preview.text)
if (![Linq.Enumerable]::SequenceEqual[byte]($formatted, $manifestBytes)) {
    throw "Manifest $manifestHash differs from the preview sha256:$(Get-Sha256Hex $formatted)."
}
Write-Output "Verified the response manifest against $($manifestBytes.Length) published bytes."
Write-Bytes (Join-Path $root 'distribution/gate.exe') $exeBytes
Write-Text (Join-Path $root 'evidence/artifact.txt') $identity
Write-Output "Verified repair and build $identity $manifestHash"
