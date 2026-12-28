#!/usr/bin/env bash
# Exercise real git blobs, the Rust parser, Cargo and libtest in a tiny workspace.
set -euo pipefail
script="$PWD/.github/scripts/check-focused.sh"
tmp=$(mktemp -d "${RUNNER_TEMP:?}/ci-tests.XXXXXX")
mkdir -p "$tmp/.github/ci-tests" "$tmp/crates/vibra-lower/tests/it"
cp -R .github/ci-tests/{Cargo.toml,Cargo.lock,src} "$tmp/.github/ci-tests/"
cp rust-toolchain.toml "$tmp/"
cd "$tmp"
export GITHUB_STEP_SUMMARY="$tmp/summary" PACKAGES=vibra-lower
git init -q -b fixture
printf '[workspace]\nmembers = ["crates/vibra-lower"]\nresolver = "3"\n[profile.test]\nopt-level = 1\n' > Cargo.toml
printf '[package]\nname = "vibra-lower"\nversion = "0.0.0"\nedition = "2024"\n' > crates/vibra-lower/Cargo.toml
cat > crates/vibra-lower/build.rs <<'EOF'
fn main() {
    println!("cargo:rustc-env=PROBE_OPT={}", std::env::var("OPT_LEVEL").unwrap());
}
EOF
echo 'mod cases;' > crates/vibra-lower/tests/it/main.rs
file=crates/vibra-lower/tests/it/cases.rs
cat > "$file" <<'EOF'
fn helper() -> u8 { 1 }
/// A documented test
#[test] fn selected() { assert_eq!(helper(), 0); assert_eq!(env!("PROBE_OPT"), "1"); }
#[test] fn another() { assert_eq!(helper(), 2); assert_eq!(env!("PROBE_OPT"), "1"); }
#[test] fn unrelated() { panic!("suite ran"); }
EOF
cargo generate-lockfile --offline
snapshot() {
    git add crates
    git -c user.name=fixture -c user.email=fixture@example.invalid -c commit.gpgsign=false commit -qm fixture
}
snapshot
sed -i 's/helper(), [02]/helper(), 1/' "$file"
snapshot
bash "$script" > selected.log
grep -F '2 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out' selected.log

# A single test compiles at level 0. Restore its expectation for the full run.
sed -i '/fn selected()/s/"1"/"0"/' "$file"
snapshot
bash "$script" > single.log
grep -F '1 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out' single.log
sed -i '/fn selected()/s/"0"/"1"/' "$file"

# A helper edit must run the entire suite and expose the unrelated failure.
sed -i 's/{ 1 }/{ 1u8 }/' "$file"
snapshot
if bash "$script" > suite.log 2>&1; then exit 1; fi
grep -F 'test cases::unrelated ... FAILED' suite.log
grep -F 'test cases::selected ... ok' suite.log

# An unavailable module should never turn zero executed tests into success.
sed -i '1i#![cfg(any())]' "$file"
snapshot
sed -i 's/helper(), 1/helper(), 3/' "$file"
snapshot
if bash "$script" > absent.log 2>&1; then exit 1; fi
grep -F 'Missing passing result for cases::selected' absent.log

# Unknown conformance modules require both archives and the installed CLI.
export PACKAGES=vibra-conformance
dir=crates/vibra-conformance/tests/it
mkdir -p "$dir" .github/scripts
echo 'echo "$1" >> installs' > .github/scripts/build-runtime.sh
echo 'echo cli >> installs' > .github/scripts/install-cli.sh
sed -i 's/vibra-lower/vibra-conformance/g' Cargo.toml
sed 's/vibra-lower/vibra-conformance/g' crates/vibra-lower/Cargo.toml > crates/vibra-conformance/Cargo.toml
file="$dir/cases.rs"
cat > "$dir/main.rs" <<'EOF'
mod cases;
mod architecture_boundary {
    #[test] fn the_cli_does_not_depend_on_codegen_for_run_or_test() {}
    #[test] fn interpreter_commands_cannot_select_the_build_driver() {}
}
mod coverage { mod gaps { #[test] fn atk_native_gaps_complete_and_true() {} } }
EOF
echo '#[test] fn edited() { assert_eq!(2 + 2, 3); }' > "$file"
echo '#[test] fn expensive() {}' >> "$file"
cargo generate-lockfile --offline
snapshot
sed -i 's/2, 3/2, 4/' "$file"
snapshot
bash "$script" > installed.log
grep -F '4 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out' installed.log
test "$(cat installs)" = $'system\ncli\nharness'
: > installs

# An exact source-reader edit skips installation. A change outside the
# body of that same test must still build both archives and test everything.
echo 'mod diagnostic_registry;' >> "$dir/main.rs"
file="$dir/diagnostic_registry.rs"
echo '#[test] fn reads_table() { assert_eq!(3 + 4, 0); }' > "$file"
snapshot
sed -i 's/4, 0/4, 7/' "$file"
snapshot
bash "$script" > reader.log
test ! -s installs
grep -F 'test diagnostic_registry::reads_table ... ok' reader.log
grep -F '3 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out' reader.log
echo '// Outside the test body.' >> "$file"
snapshot
bash "$script" > all.log
test "$(cat installs)" = $'system\ncli\nharness'
grep -F '6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out' all.log
sed -i 's/atk_native_gaps_complete_and_true/renamed/' "$dir/main.rs"
snapshot
if bash "$script" > missing.log 2>&1; then exit 1; fi
grep -F 'Missing passing result for coverage::gaps::atk_native_gaps_complete_and_true' missing.log
