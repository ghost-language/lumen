#!/bin/sh
# Stands in for Claude Code in the tests, which may never ask a real one. What it says is in a
# folder beside the game, one file for each time it is started, and each line of that is a step:
#
#   < a line that it says
#   > waits until it is told a line that has these words
#   ! a command that it runs
#
# It writes down what it was started with and what it was told.

if [ "$1" = auth ]; then
    case $0 in
        *signed-out) echo '{"loggedIn": false, "authMethod": "none"}'; exit 1 ;;
    esac
    echo '{"loggedIn": true, "authMethod": "claude.ai", "email": "ada@example.com"}'
    exit
fi

plays="$PWD.play"
at=$(($(cat "$plays/count" 2>/dev/null || echo 0) + 1))
told=/dev/null
if [ -d "$plays" ]; then
    echo "$at" >"$plays/count"
    printf '%s\n' "$@" >"$plays/$at.args"
    told="$plays/$at.told"
fi

hear() {
    while IFS= read -r line; do
        printf '%s\n' "$line" >>"$told"
        case $line in *"$1"*) return ;; esac
    done
    exit 1
}

hear '"initialize"'
echo '{"type": "control_response", "response": {"subtype": "success", "request_id": "hello", "response": {"models": [{"value": "default", "displayName": "Default", "supportedEffortLevels": ["low", "high"]}, {"value": "small", "displayName": "Small"}]}}}'
if [ -f "$plays/$at" ]; then
    while IFS= read -r step <&3; do
        rest=${step#??}
        case $step in
            '< '*) printf '%s\n' "$rest" ;;
            '> '*) hear "$rest" ;;
            '! '*) eval "$rest" ;;
        esac
    done 3<"$plays/$at"
fi
while IFS= read -r line; do printf '%s\n' "$line" >>"$told"; done
