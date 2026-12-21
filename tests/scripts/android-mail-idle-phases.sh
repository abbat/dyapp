#!/bin/bash
set -euo pipefail

policy=${1:?idle policy required}
report=${2:?report directory required}
case "$policy" in doze | standby) ;; *) exit 2 ;; esac

phase() {
    local name=$1
    local output="$report/idle-mail-$name.txt"
    python3 -B /app/tests/scripts/android_instrumentation.py --report "$output" --deadline 300 -- \
        adb -s emulator-5554 shell am instrument -w -r -e idleMailPhase "$name" \
        -e class com.dyapp.MailIdlePolicyTests com.dyapp.test/androidx.test.runner.AndroidJUnitRunner &&
        python3 -B /app/tests/scripts/check-instrumentation-results.py "$output" 1
}

cleanup() {
    local status=$?
    if ! phase cleanup && ((status == 0)); then status=1; fi
    exit "$status"
}
trap cleanup EXIT

phase prepare
timeout 15 adb -s emulator-5554 exec-out run-as com.dyapp cat files/idle-mail.json \
    >"$report/idle-mail-message.json"
test -s "$report/idle-mail-message.json"
python3 -B /app/tests/scripts/android-mail-idle.py "$policy" "$report"
phase verify
