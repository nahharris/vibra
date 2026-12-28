# Inspect the exact files left by link.exe. No executable is loaded or run.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Left,
    [Parameter(Mandatory)][string]$Right,
    [Parameter(Mandatory)][long]$LeftStart,
    [Parameter(Mandatory)][long]$LeftEnd,
    [Parameter(Mandatory)][long]$RightStart,
    [Parameter(Mandatory)][long]$RightEnd
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Read-VibraPeFields {
    param([Parameter(Mandatory)][string]$File)
    $stream = [System.IO.File]::OpenRead($File)
    try {
        $reader = [System.Reflection.PortableExecutable.PEReader]::new($stream)
        try {
            $headers = $reader.PEHeaders
            $pe = $headers.PEHeader
            $coff = $headers.CoffHeader
            if (!$headers.IsConsoleApplication -or $coff.Machine.ToString() -ne 'Amd64') {
                throw "expected an x64 console application at $File"
            }
            if ($pe.CertificateTableDirectory.Size -ne 0) {
                throw "expected the unsigned link output at $File"
            }
            # Machine and NumberOfSections precede the four-byte stamp.
            $stamp = $headers.CoffHeaderStartOffset + 4
            $fields = [ordered]@{
                'COFF stamp offset' = ('0x{0:x}' -f $stamp)
                'COFF stamp' = ('0x{0:x8}' -f $coff.TimeDateStamp)
                'COFF stamp unsigned decimal' = ([int64]$coff.TimeDateStamp -band 4294967295L)
                'PE checksum' = ('0x{0:x8}' -f $pe.CheckSum)
                'linker' = "$($pe.MajorLinkerVersion).$($pe.MinorLinkerVersion)"
                'certificate bytes' = $pe.CertificateTableDirectory.Size
                'debug directory bytes' = $pe.DebugTableDirectory.Size
            }
            [int]$debugOffset = 0
            if (!$headers.TryGetDirectoryOffset($pe.DebugTableDirectory, [ref]$debugOffset)) {
                throw "Cannot locate the debug directory in $File"
            }
            $index = 0
            $repro = 0
            foreach ($entry in $reader.ReadDebugDirectory()) {
                $id = "debug[$index] $($entry.Type)"
                # Each IMAGE_DEBUG_DIRECTORY contains its stamp four
                # bytes into the 28-byte record, separate from the payload.
                $fields["$id stamp offset"] = ('0x{0:x}' -f ($debugOffset + 28 * $index + 4))
                if ([int]$entry.Type -eq 16) { $repro += 1 }
                $fields["$id stamp"] = ('0x{0:x8}' -f $entry.Stamp)
                $fields["$id offset"] = ('0x{0:x}' -f $entry.DataPointer)
                $fields["$id size"] = $entry.DataSize
                if ($entry.Type.ToString() -eq 'CodeView') {
                    $data = $reader.ReadCodeViewDebugDirectoryData($entry)
                    $fields["$id path"] = $data.Path
                    $fields["$id GUID"] = $data.Guid.ToString()
                    $fields["$id age"] = $data.Age
                }
                $index += 1
            }
            if ($repro -ne 1) { throw "Expected one IMAGE_DEBUG_TYPE_REPRO entry in $File" }
            $fields['reproducible link entries'] = $repro
            foreach ($section in $headers.SectionHeaders) {
                $id = "$($section.Name) at 0x$('{0:x}' -f $section.PointerToRawData)"
                $bytes = [byte[]]::new($section.SizeOfRawData)
                $stream.Position = $section.PointerToRawData
                $stream.ReadExactly($bytes, 0, $bytes.Length)
                $fields[$id] = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes))
            }
            return $fields
        } finally {
            $reader.Dispose()
        }
    } finally {
        $stream.Dispose()
    }
}

$first = Read-VibraPeFields -File $Left
$second = Read-VibraPeFields -File $Right
if ($LeftStart -gt $LeftEnd -or $LeftEnd -ge $RightStart -or $RightStart -gt $RightEnd) {
    throw 'Cannot distinguish the link times of the two builds.'
}
function Write-VibraStampObservation {
    param($Fields, [long]$Start, [long]$End)
    $stamp = $Fields['COFF stamp unsigned decimal']
    $within = $stamp -ge $Start -and $stamp -le $End
    Write-Output "COFF stamp $stamp at $($Fields['COFF stamp offset']) within [$Start, $End] = $within"
}
Write-VibraStampObservation $first $LeftStart $LeftEnd
Write-VibraStampObservation $second $RightStart $RightEnd
foreach ($key in (@($first.Keys) + @($second.Keys) | Sort-Object -Unique)) {
    if ($first[$key] -ceq $second[$key]) {
        Write-Output "$key = $($first[$key])"
    } else {
        Write-Output "different $key = $($first[$key]) vs $($second[$key])"
    }
}
