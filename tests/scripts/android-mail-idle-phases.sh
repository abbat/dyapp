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
adb_device=(adb -s emulator-5554 shell)
{
    sdk=$(timeout 30 "${adb_device[@]}" getprop ro.build.version.sdk)
    fingerprint=$(timeout 30 "${adb_device[@]}" getprop ro.build.fingerprint)
    deep=$(timeout 30 "${adb_device[@]}" dumpsys deviceidle enabled deep)
    standby=$(timeout 30 "${adb_device[@]}" dumpsys -t 8 usagestats)
    printf 'sdk=%s\nfingerprint=%s\ndeep_doze_enabled=%s\n' "$sdk" "$fingerprint" "$deep"
    awk '/mAppIdleEnabled=(true|false)/ { print }' <<<"$standby"
    if [[ $sdk != 31 || $deep != 1 ]] || ! grep -Eq '(^|[[:space:]])mAppIdleEnabled=true([[:space:]]|$)' <<<"$standby"; then
        echo 'Android periodic mail requires API 31 with Doze and App Standby enabled' >&2
        exit 1
    fi
} | tee "$report/idle-policy-capabilities.txt"

trap cleanup EXIT
phase prepare
timeout 15 adb -s emulator-5554 exec-out run-as com.dyapp cat files/idle-mail.json \
    >"$report/idle-mail-message.json"
test -s "$report/idle-mail-message.json"
python3 -B /app/tests/scripts/android-mail-idle.py "$policy" "$report"
phase verify
