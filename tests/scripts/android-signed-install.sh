#!/usr/bin/env bash
set -euo pipefail

apk=${1:?usage: android-signed-install.sh APK VERSION SDK}
expected_version=${2:?expected release version}
expected_sdk=${3:?expected emulator API level}
app=com.dyapp
device=${ANDROID_SERIAL:-emulator-5554}
adb_device=(adb -s "$device")

summary=$(timeout 60 apkanalyzer apk summary "$apk")
read -r package code version extra <<<"$summary"
[[ "$package" == "$app" && "$code" =~ ^[1-9][0-9]*$ && "$version" == "$expected_version" && -z "$extra" ]]

resources=$(timeout 60 "${ANDROID_SDK_ROOT:?}/build-tools/36.0.0/aapt2" dump resources "$apk")
for resource in mipmap/ic_launcher drawable/ic_launcher_{background,foreground,monochrome}; do
    if ! grep -Eq "^[[:space:]]*resource 0x[[:xdigit:]]+[[:space:]]+(com[.]dyapp:)?$resource([[:space:]]|$)" \
        <<<"$resources"; then
        echo "Signed release APK is missing launcher resource $resource" >&2
        exit 1
    fi
done

sdk=$(timeout 30 "${adb_device[@]}" shell getprop ro.build.version.sdk | tr -d '\r')
if [[ "$sdk" != "$expected_sdk" ]]; then
    printf 'Android release expected emulator API %s, got %s\n' "$expected_sdk" "$sdk" >&2
    exit 1
fi
printf 'Android release emulator API %s\n' "$sdk"

packages=$(timeout 30 "${adb_device[@]}" shell pm list packages "$app")
if grep -Fxq "package:$app" <<<"$packages"; then
    echo "Release install check requires a device without $app" >&2
    exit 1
fi
timeout 300 "${adb_device[@]}" install --no-streaming "$apk"
installed=$(timeout 30 "${adb_device[@]}" shell dumpsys package "$app")
grep -Eq "^[[:space:]]*versionCode=$code([[:space:]]|$)" <<<"$installed"
grep -E '^[[:space:]]*versionName=' <<<"$installed" |
    tr -d '[:blank:]' | grep -Fxq "versionName=$version"

launch=$(timeout 60 "${adb_device[@]}" shell am start -W -n "$app/$app.MainActivity")
printf '%s\n' "$launch"
grep -Fxq 'Status: ok' <<<"$launch"
grep -Fxq -e "Activity: $app/.MainActivity" -e "Activity: $app/$app.MainActivity" <<<"$launch"

# The first-run lock setup is rendered only after AppLockStore.mode succeeds through UniFFI.
hierarchy_path=/data/local/tmp/dyapp-release-startup.xml
deadline=$((SECONDS + 60))
while ((SECONDS < deadline)); do
    if hierarchy=$(timeout "$((deadline - SECONDS + 1))" "${adb_device[@]}" shell \
        "uiautomator dump $hierarchy_path >/dev/null && cat $hierarchy_path") &&
        grep -Eq '<node [^>]*text="(Protect the app|Защитите приложение)"[^>]*package="com[.]dyapp"' <<<"$hierarchy"; then
        echo 'Android release reached first-run lock setup'
        exit 0
    fi
done
echo 'Android release did not reach first-run lock setup after reading the core lock mode' >&2
exit 1
