# Windows x64. From the research checkout root in PowerShell 7.
# Supply an actual Python 3 executable. Use a new checkout for a second run.
param([string]$Python = "python")
$ErrorActionPreference = "Stop"
$PSNativeCommandUseErrorActionPreference = $true
$rev = "585c7679c7a8cae4d8729ac799e15022b58caee6"
$here = $PSScriptRoot
if ((git rev-parse HEAD:crates) -ne (git rev-parse "$($rev):crates")) { throw "Different compiler revision" }
foreach ($path in "lab", "measure", "stock", "local", "timed", "counts", "pub") {
    if (Test-Path "tmp/$path") { throw "Use a fresh checkout without tmp/$path" }
}
git diff --quiet $rev -- Cargo.toml Cargo.lock rust-toolchain.toml crates stdlib docs/spec examples/m2-baseline
if ($LASTEXITCODE) { throw "The source inputs must match the reference revision" }
New-Item -ItemType Directory tmp/lab,tmp/stock | Out-Null
git archive --format=tar -o tmp/lab/tree.tar $rev Cargo.toml Cargo.lock rust-toolchain.toml crates stdlib docs/spec examples/m2-baseline
tar -xf tmp/lab/tree.tar -C tmp/lab
cargo info stats_alloc@0.1.10
cargo build --locked --offline --release -p vibra-nexus-bridge --target-dir target/nexus-system
cargo build --locked --offline --release -p vibra-cli -j 5
Copy-Item target/release/vibra.exe tmp/stock
& $Python crates/vibra-build/package_archive.py target/nexus-system/release tmp/stock
function Save-LabCli([string]$Name) {
    Copy-Item -Recurse ../stock "../$Name"
    Copy-Item target/release/vibra.exe "../$Name"
}
Push-Location tmp/lab
try {
    & $Python -B "$here/setup.py"
    & $Python -B "$here/fixtures.py"
    cargo build --locked --offline --release -p vibra-cli -j 6
    Save-LabCli local
    & $Python -B "$here/instrument.py"
    cargo build --locked --offline --release -p vibra-cli -j 6
    Save-LabCli timed
    & $Python -B "$here/count.py"
    cargo build --offline --release -p vibra-cli -j 6
    Save-LabCli counts
    & $Python -B "$here/collect.py" parity
    & $Python -B "$here/collect.py" times
    & $Python -B "$here/collect.py" alloc
    & $Python -B "$here/publication.py"
    cargo build --locked --offline --release -p vibra-cli -j 6
    Save-LabCli pub
    & $Python -B "$here/collect.py" publication
    & $Python -B "$here/edits.py"
    & $Python -B "$here/empty.py"
    Copy-Item "$here/summary.py" ../measure
    & $Python -B ../measure/summary.py
} finally {
    Pop-Location
}
