#!/usr/bin/env bash
# Check command selection and failure propagation without installing a toolchain.
set -euo pipefail
script="$PWD/.github/scripts/check-layer.sh"
tmp=$(mktemp -d "${RUNNER_TEMP:?}/ci-layer.XXXXXX")
cd "$tmp"
mkdir -p .github/scripts bin
export PATH="$PWD/bin:$PATH"
cat > bin/cargo <<'EOF'
#!/usr/bin/env bash
echo "cargo $*"
[[ "$*" != "test "* || ${FAIL_TESTS:-} != yes ]]
EOF
chmod +x bin/cargo
for helper in build-runtime install-cli check-source-inputs check-source-audits; do
    echo 'echo "$0 $*"' > ".github/scripts/$helper.sh"
done
export PACKAGES="vibra-codegen" RUNNER_OS=Linux
bash "$script" > simple
grep -F 'cargo test --locked --offline -p vibra-codegen --all-features --all-targets' simple
grep -F 'check-source-audits.sh' simple
if grep -E 'build-runtime|install-cli' simple; then exit 1; fi

export PACKAGES="vibra-build vibra-cli vibra-conformance vibra-types" RUNNER_OS=Windows
bash "$script" > mixed
for setup in 'build-runtime.sh system' 'build-runtime.sh harness' 'install-cli.sh'; do
    test "$(grep -Fc "$setup" mixed)" = 1
done
for targets in 'vibra-cli' 'vibra-conformance' 'vibra-build -p vibra-types'; do
    grep -F "cargo test --locked --offline -p $targets --all-features --all-targets" mixed
done
if grep -F 'check-source-' mixed; then exit 1; fi
if FAIL_TESTS=yes bash "$script" > failed; then exit 1; fi
