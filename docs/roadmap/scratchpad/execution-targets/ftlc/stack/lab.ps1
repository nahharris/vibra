# Dot-source from the disposable archive prepared by m3/replay.ps1.
function New-LabVariant([string]$ScriptName, [string]$Variant) {
    if ((Test-Path .git) -or !(Test-Path tree.tar) -or (Test-Path "../$Variant")) {
        throw "Expected the disposable archive and a fresh variant"
    }
    & $py -B "$stack/$ScriptName.py"
    if ($LASTEXITCODE) { throw "Probe patch failed" }
    cargo build --locked --offline --release -p vibra-cli -j 6
    if ($LASTEXITCODE) { throw "Probe build failed" }
    Copy-Item -Recurse ../stock "../$Variant" -ErrorAction Stop
    Copy-Item target/release/vibra.exe "../$Variant" -ErrorAction Stop
}
