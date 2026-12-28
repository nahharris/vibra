#!/usr/bin/env bash
# Exercise real git blobs, the Rust parser, Cargo and libtest in a tiny workspace.
set -euo pipefail
script="$PWD/.github/scripts/check-focused.sh"
tmp=$(mktemp -d "${RUNNER_TEMP:?}/ci-tests.XXXXXX")
mkdir -p "$tmp/.github/ci-tests" "$tmp/crates/sample/tests/it"
cp -R .github/ci-tests/{Cargo.toml,Cargo.lock,src} "$tmp/.github/ci-tests/"
cp rust-toolchain.toml "$tmp/"
cd "$tmp"
export GITHUB_STEP_SUMMARY="$tmp/summary" PACKAGES=sample
git init -q -b fixture
printf '[workspace]\nmembers = ["crates/sample"]\nresolver = "3"\n' > Cargo.toml
printf '[package]\nname = "sample"\nversion = "0.0.0"\nedition = "2024"\n' > crates/sample/Cargo.toml
echo 'mod cases;' > crates/sample/tests/it/main.rs
file=crates/sample/tests/it/cases.rs
cat > "$file" <<'EOF'
fn helper() -> u8 { 1 }
/// A documented test
#[test] fn selected() { assert_eq!(helper(), 0); }
#[test] fn another() { assert_eq!(helper(), 2); }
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

# A helper edit must run the entire suite and expose the unrelated failure.
sed -i 's/{ 1 }/{ 1u8 }/' "$file"
snapshot
if bash "$script" > suite.log 2>&1; then exit 1; fi
grep -F 'test cases::unrelated ... FAILED' suite.log

# An unavailable module should never turn zero executed tests into success.
sed -i '1i#![cfg(any())]' "$file"
snapshot
sed -i 's/helper(), 1/helper(), 3/' "$file"
snapshot
if bash "$script" > absent.log 2>&1; then exit 1; fi
grep -F 'Missing passing result for cases::selected' absent.log
