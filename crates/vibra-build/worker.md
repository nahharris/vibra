# Source-only Windows development runtime

Use a Windows x64 machine with the normal pinned Visual Studio and SDK
tools. Build the three products from the same trusted checkout and lock
file. Use a new local destination. The compiler installation and temporary
directory must be under your control. Digest checks catch accidental
mismatches and do not authenticate an installation.

```powershell
cargo build --release --locked --offline -p vibra-cli
cargo build --release --locked --offline -p vibra-nexus-bridge --target-dir target/system
cargo rustc --release --locked --offline -p vibra-nexus-bridge --features dev-runtime --crate-type cdylib --target-dir target/worker
New-Item -ItemType Directory target/local
Copy-Item target/release/vibra-dev.exe target/local
python crates/vibra-build/package_archive.py target/system/release target/local
python crates/vibra-build/package_worker.py target/worker/release target/local
python crates/vibra-build/worker_test.py target/local/vibra-dev.exe conformance/cases/TOOL/V2-TOOL-worker-entry/tree
```

From a trusted project, start the resulting `vibra-dev.exe --session @app`
and send `worker` for each run. The process holds the compiler session only.
Windows loads the staged runtime beside each short-lived child. The
[launch contract](../../docs/spec/05-tooling.md#local-native-development)
requires a fresh directly emitted PE image, current descriptor, standard admission and
cleanup. There is no live redefinition or executable cache. Keep the DLL,
entry object and import library independent from the release installer.
