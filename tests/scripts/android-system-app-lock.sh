#!/bin/bash
# Keep adb emu commands on the loopback of the disposable emulator container.
set -euo pipefail
bash /runner/tests/scripts/check-container-isolation.sh
report=/visual-runtime/system-app-lock
mkdir -p "$report"
adb=(adb -s emulator-5554)
application=/app/build/android/lifecycle/app-base.apk
instrumentation=/app/build/android/app/outputs/apk/androidTest/debug/app-debug-androidTest.apk
python3 -B /runner/tests/scripts/android_runtime_inventory.py \
    --output "$report/android-artifacts.json" --application "$application" --test "$instrumentation"
timeout 30 "${adb[@]}" shell getprop ro.build.fingerprint >"$report/emulator-build.txt"
timeout 30 "${adb[@]}" shell input keyevent KEYCODE_WAKEUP
timeout 30 "${adb[@]}" shell wm dismiss-keyguard
timeout 300 "${adb[@]}" install --no-streaming "$application"
timeout 300 "${adb[@]}" install --no-streaming "$instrumentation"
python3 -B /runner/tests/scripts/android-system-app-lock.py \
    --report "$report/system-prompt.txt" --fixture-pin 384729
