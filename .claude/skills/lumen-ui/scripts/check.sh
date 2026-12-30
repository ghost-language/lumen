#!/usr/bin/env bash
# Holds the interface of Lumen Studio to the guides in docs/. With names of scenes it only looks at those. Without any it
# runs all tests of the app, which has the checks among them.
set -u
cd "$(dirname "$0")/../../../.." || exit 1
if [ $# -gt 0 ]; then
    LUMEN_UI_SCENES=$(IFS=,; echo "$*")
    export LUMEN_UI_SCENES
    for scene in "$@"; do
        grep -q "\"$scene\"" crates/studio/src/app.rs || { echo "There is no scene \"$scene\". They are in SCENES in crates/studio/src/app.rs."; exit 2; }
    done
fi
[ $# = 0 ] && only="" || only="consistent heard"
# shellcheck disable=SC2086
said=$(cargo test --quiet -p studio --bin Lumen-Studio -- $only 2>&1)
status=$?
if [ $status = 0 ]; then
    echo "All is as the guides say${1:+ in: $*}$([ $# = 0 ] && echo ", and all tests of the app pass")."
    # A few scenes can't tell what is gone from the list, so only a whole run is the answer.
    [ $# = 0 ] || echo "Run this without scenes before you are done."
elif ! grep -q '^test result' <<<"$said"; then
    grep -A12 '^error' <<<"$said" | head -60
    echo "It doesn't build, so nothing was checked."
else
    # What is wrong, without what the test program says around it.
    grep -v -e '^running' -e '^note:' -e '^thread ' -e '^test result' -e '^error' -e '^failures' \
        -e '^    tests::' -e '^ALSA' -e 'has been running for over' -e '^---- tests::consistent' -e '^[.F]*\( [0-9/]*\)\?$' \
        -e ' --- FAILED$' <<<"$said" | awk '!seen[$0]++'
    grep '^test result' <<<"$said" | sed 's/^test result: FAILED\. /Of the tests, /; s/; 0 ignored.*\|; 0 measured.*//'
fi
exit $status
