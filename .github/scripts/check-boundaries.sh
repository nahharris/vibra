#!/usr/bin/env bash
# Require both the dependency graph and production source checks on each host.
set -euo pipefail
for name in the_cli_does_not_depend_on_codegen_for_run_or_test \
            interpreter_commands_cannot_select_the_build_driver; do
    grep -F "test architecture_boundary::$name ... ok" "$RUNNER_TEMP/host-tests.log"
done
