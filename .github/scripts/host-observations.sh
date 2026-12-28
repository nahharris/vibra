#!/usr/bin/env bash
# Extract libtest's successful test lines and --show-output sections for a
# module (trailing ::) or one exact name. Never accept a marker printed by
# another test. An ignored or renamed probe must fail the check.
set -euo pipefail
awk -v selector="$2" '
    function matches(name) {
        return selector ~ /::$/ ? index(name, selector) == 1 : name == selector
    }
    { sub(/\r$/, "") }
    # A probe can itself launch libtest and print "running 1 test" here.
    /^(successes|failures):$/ || /^test result:/ { show = 0 }
    /^test [^ ]+ \.\.\. ok$/ && matches($2) {
        passed[$2] = 1
        print
        next
    }
    /^---- [^ ]+ stdout ----$/ {
        show = ($2 in passed)
        if (show) observed = 1
    }
    show { print }
    END { if (!observed) exit 1 }
' "$1"
