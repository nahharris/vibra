#!/usr/bin/env bash
# Run only on hosted runners. Keep the Actions agent and its log channel
# outside the restriction. The comparison and all its children run inside.
set -euo pipefail
test "${GITHUB_ACTIONS:-}" = true
installation=$(cd "${1:?expected the installed toolchain directory}" && pwd -P)
test -x "$installation/vibra"
root=$(mktemp -d "$RUNNER_TEMP/vibra-offline.XXXXXXXX")
echo "pairs=$root/compared-pairs" >> "$GITHUB_OUTPUT"
echo "Retaining both checkouts under $root for the rest of this job"
revision=$(git rev-parse HEAD)
echo "commit=$revision image=$ImageOS $ImageVersion"
left="$root/a"
right="$root/second checkout with a longer path"
for tree in "$left" "$right"; do
    git clone --quiet --local --no-checkout . "$tree"
    git -C "$tree" checkout --quiet --detach "$revision"
    test "$(git -C "$tree" rev-parse HEAD)" = "$revision"
    test -z "$(git -C "$tree" status --porcelain --untracked-files=all)"
done

case "$RUNNER_OS" in
    Linux)
        triple=x86_64-unknown-linux-gnu
        test "$(id -u)" != 0
        # Only namespace creation needs privilege. Shed it before executing
        # Python or any program in the checkout. Keep no external interfaces.
        isolate=(sudo -n /usr/bin/unshare --net -- /usr/bin/setpriv
                 --reuid="$(id -u)" --regid="$(id -g)" --clear-groups
                 --no-new-privs -- /usr/bin/env "HOME=$HOME" "PATH=$PATH" "TMPDIR=$root")
        ;;
    macOS)
        triple=aarch64-apple-darwin
        isolate=(/usr/bin/sandbox-exec -p '(version 1) (allow default) (deny network*)')
        ;;
    *) echo "No Unix offline gate for $RUNNER_OS" >&2; exit 1 ;;
esac

"${isolate[@]}" "$(command -v python3)" -I -B .github/scripts/reproduce.py \
    "$installation/vibra" "$triple" "$left" "$right"
