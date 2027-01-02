#!/bin/bash
set -euo pipefail
bash /app/tests/scripts/check-container-isolation.sh
mkdir -p /tmp/ai
export DYAPP_CHECK_LOG_DIR="/reports/$HOSTNAME/check-output"
run_instrumentation() {
    local report=$1 deadline=$2
    shift 2
    python3 /app/tests/scripts/android_instrumentation.py --report "$report" --deadline "$deadline" -- \
        adb -s emulator-5554 shell am instrument -w -r "$@" com.dyapp.test/androidx.test.runner.AndroidJUnitRunner ||
        exit "$?"
}
record_artifacts() {
    local report=${1:?report directory required}
    python3 -B /app/tests/scripts/android_runtime_inventory.py \
        --output "$report/android-artifacts.json" \
        --application /app/build/android/lifecycle/app-base.apk \
        --application /app/build/android/lifecycle/app-upgrade.apk \
        --application /app/build/android/lifecycle/app-startup.apk \
        --test /app/build/android/app/outputs/apk/androidTest/debug/app-debug-androidTest.apk \
        --test /app/build/android/lifecycle/benchmark-startup.apk
}
run_startup() {
    local report_dir="/reports/$HOSTNAME"
    mkdir -p "$report_dir"
    timeout 300 adb -s emulator-5554 install --no-streaming -r /app/build/android/lifecycle/app-startup.apk
    timeout 300 adb -s emulator-5554 install --no-streaming -r /app/build/android/lifecycle/benchmark-startup.apk
    timeout 60 adb -s emulator-5554 shell input keyevent KEYCODE_WAKEUP
    timeout 60 adb -s emulator-5554 shell wm dismiss-keyguard
    python3 /app/tests/scripts/android_instrumentation.py \
        --report "$report_dir/startup-instrumentation.txt" --deadline 1800 -- \
        adb -s emulator-5554 shell am instrument -w -r \
        com.dyapp.startup/androidx.test.runner.AndroidJUnitRunner
    python3 /app/tests/scripts/check-instrumentation-results.py "$report_dir/startup-instrumentation.txt" 1
    adb -s emulator-5554 exec-out cat \
        /sdcard/Android/data/com.dyapp.startup/files/cold-start-samples.json \
        >"$report_dir/cold-start-samples.json"
    python3 -B /app/tools/scripts/record-android-startup.py \
        --apk /app/build/android/lifecycle/app-startup.apk \
        --samples "$report_dir/cold-start-samples.json" \
        --output "$report_dir/cold-start-android.json"
}
case "${1:?suite required}" in
build)
    # The checkout is read-only and Gradle writes into its project: build a copy whose build/
    # is the mounted /app/build, so the outputs and caches stay there between runs.
    mkdir -p /tmp/ai/src
    cp -a /app/Cargo.toml /app/Cargo.lock /app/.cargo /app/proto /app/rust /app/clients /app/vendor /tmp/ai/src/
    cp -f /app/detekt.yml /app/detekt-baseline.xml /app/.editorconfig /tmp/ai/src/
    ln -s /app/build /tmp/ai/src/build
    cd /tmp/ai/src
    echo '3b8a25775a69158b5ad2b1d17a80a88dc7b40a352a73eb27d06c612a7ce68e98  clients/android/gradle/wrapper/gradle-wrapper.jar' | sha256sum -c -
    # The debug core is x86_64 only: the emulator is the only device these packages run on.
    # shellcheck source=tests/scripts/android-gradle-retry.sh
    source /app/tests/scripts/android-gradle-retry.sh
    run_gradle_with_mirror "/reports/build-provenance/$HOSTNAME" clients/android \
        ./gradlew --no-daemon --stacktrace -Pdyapp.debugAbis=x86_64 \
        :app:assembleDebug :app:assembleDebugAndroidTest :app:compileDebugUnitTestKotlin :app:lintDebug \
        :app:assembleRelease :benchmark:assembleRelease
    # Preserve both versions, signed by this container's same debug keystore.
    apk_dir=build/android/app/outputs/apk/debug
    lifecycle_dir=build/android/lifecycle
    mkdir -p "$lifecycle_dir"
    cp -f "$apk_dir/app-debug.apk" "$lifecycle_dir/app-base.apk"
    base_code=$(timeout 60 apkanalyzer manifest version-code "$lifecycle_dir/app-base.apk")
    if ! [[ "$base_code" =~ ^[1-9][0-9]*$ ]]; then
        echo "Invalid Android lifecycle base APK versionCode: $base_code" >&2
        exit 1
    fi
    upgrade_code=$((base_code + 1))
    (cd clients/android && ./gradlew --offline --no-daemon -Pdyapp.prebuiltRust \
        -Pdyapp.debugAbis=x86_64 "-Pdyapp.testUpgradeVersionCode=$upgrade_code" :app:assembleDebug)
    cp -f "$apk_dir/app-debug.apk" "$lifecycle_dir/app-upgrade.apk"
    actual_code=$(timeout 60 apkanalyzer manifest version-code "$lifecycle_dir/app-upgrade.apk")
    if [[ "$actual_code" != "$upgrade_code" ]]; then
        echo "Android lifecycle upgrade APK versionCode is $actual_code, expected $upgrade_code" >&2
        exit 1
    fi
    # Host dyappd for the emulator runner's loopback node.
    cargo build --locked -p dyapp-bootstrap --bin dyappd
    cargo build --locked -p dyapp-client --example android_photo_fixture --example android_search_pages
    printf '%s\n' "$DYAPP_GRADLE_CENTRAL_MIRROR" >build/android/gradle-central-mirror
    for package in app benchmark; do
        if [[ $package == app ]]; then
            input="build/android/app/outputs/apk/release/app-release-unsigned.apk"
        else
            input="build/android/benchmark/outputs/apk/release/benchmark-release.apk"
        fi
        "${ANDROID_SDK_ROOT:?}/build-tools/36.0.0/apksigner" sign --ks /home/appuser/.android/debug.keystore \
            --ks-pass pass:android --key-pass pass:android \
            --out "build/android/lifecycle/$package-startup.apk" "$input"
    done
    ;;
unit)
    mkdir -p /tmp/ai/src/clients /tmp/build/android
    cp -rf /app/clients/android /tmp/ai/src/clients/android
    cp -f /app/detekt.yml /app/detekt-baseline.xml /app/.editorconfig /tmp/ai/src/
    ln -s /tmp/build /tmp/ai/src/build
    cp -rf /app/build/android/app /tmp/build/android/app
    cd /tmp/ai/src/clients/android
    report_dir="/reports/$HOSTNAME"
    mkdir -p "$report_dir"
    save_reports() {
        local code=$? crash
        for crash in /tmp/ai/src/clients/android/hs_err*.log; do
            if [[ -f $crash ]]; then
                head -60 "$crash"
                cp -f "$crash" "$report_dir/"
            fi
        done
        cp -rf /tmp/build/android/app/test-results "$report_dir/" 2>/dev/null || true
        exit "$code"
    }
    trap save_reports EXIT
    sh ./gradlew --offline --no-daemon --version >"$report_dir/gradle-version.txt"
    cat "$report_dir/gradle-version.txt"
    # No `tasks --all`: realising every task fails on AGP 9.5's release Compose Preview task.
    # Offline Gradle must use the repository that warmed its cache in the build container.
    if [[ -f /app/build/android/gradle-central-mirror ]]; then
        read -r DYAPP_GRADLE_CENTRAL_MIRROR </app/build/android/gradle-central-mirror
        export DYAPP_GRADLE_CENTRAL_MIRROR
    fi
    # The Rust sources are not copied here: reuse the core and bindings of the build suite.
    sh ./gradlew --offline --no-daemon --rerun-tasks -Pdyapp.prebuiltRust :app:testDebugUnitTest
    python3 /app/tests/scripts/check-junit-results.py /tmp/build/android/app/test-results/testDebugUnitTest
    python3 -B /app/tests/scripts/check-jna-transform.py --work "$report_dir/jna-transform"
    ;;
emulator)
    export ANDROID_USER_HOME=/home/appuser/.android
    mkdir -p "$ANDROID_USER_HOME"
    # /avd is a disk volume (see compose.ui.yml); --force drops the previous run's AVD.
    system_image="${DYAPP_EMULATOR_IMAGE:-system-images;android-31;default;x86_64}"
    echo no | avdmanager create avd --force -n test_device -k "$system_image" -p /avd/test_device
    adb -a -P 5037 nodaemon server >/tmp/ai/adb.log 2>&1 &
    if [[ ${DYAPP_ANDROID_RELEASE_INSTALL:-0} == 1 ]]; then
        exec emulator -avd test_device -port 5554 -accel on -no-window -no-audio \
            -no-metrics -no-boot-anim -no-snapshot -gpu swiftshader_indirect -feature -Vulkan
    fi
    # Loopback dyappd for the publish test; the guest reaches this container's 127.0.0.1 at 10.0.2.2.
    # Media serves the profile photos a publish uploads; without it the node replies Unsupported.
    node_listen='["127.0.0.1:33445"]'
    export DYAPPD_LISTEN="${DYAPPD_LISTEN:-$node_listen}" DYAPPD_EXTERNAL='["10.0.2.2:33445"]' \
        DYAPPD_STORAGE_DIR=/reports/node/storage DYAPPD_NETWORK_ID_POW_BITS=8 \
        DYAPPD_SEARCH_MIN_PROFILE_POW_BITS=4 \
        DYAPPD_ROLES='["store", "search", "media"]'
    # The UI container forges this index after the suite, so it lives on the shared volume.
    rm -rf /reports/node && mkdir -p /reports/node
    # Only the worker lane requests a production-proof key; test traffic always uses 8.
    proof_bits="${DYAPP_TEST_NODE_KEY_ID_POW_BITS:-8}"
    if [[ "$proof_bits" == 22 ]]; then
        fixture=/app/tests/fixtures/android-worker-node
        read -r fixture_sha _ <"$fixture/key.sha256"
        mkdir -m 700 /reports/node/storage
        export DYAPPD_STORAGE_KEY=/reports/node/storage/node.key
        python3 -B /app/tests/scripts/android_node_fixture.py \
            --source "$fixture/node.key" --destination /reports/node/storage/node.key \
            --sha256 "$fixture_sha"
        # A present, pinned key forces the native recovery path, never random proof search.
        DYAPPD_NETWORK_ID_POW_BITS=22 /app/build/debug/dyappd keygen \
            >/reports/node/keygen.log 2>&1
        DYAPPD_NETWORK_ID_POW_BITS=22 /app/build/debug/dyappd probe-key \
            >/reports/node/probe-key.txt
        [[ "$(cat /reports/node/probe-key.txt)" == "$(cat "$fixture/node.id")" ]]
    else
        DYAPPD_NETWORK_ID_POW_BITS="$proof_bits" \
            /app/build/debug/dyappd keygen >/reports/node/keygen.log 2>&1
    fi
    control=/app/tests/scripts/android-node-control.sh
    bash "$control" init /reports/node
    bash "$control" serve /reports/node /app/build/debug/dyappd &
    python3 -B /app/tests/scripts/mailbox_refusal_fixture.py /app/build/debug/dyappd "$control" \
        /reports/node/mailbox-refusal.log >/reports/node/mailbox-refusal-host.log 2>&1 &
    mkdir -p /reports/node/photo-host
    bash "$control" init /reports/node/photo-host
    bash "$control" serve /reports/node/photo-host \
        /app/build/debug/examples/android_photo_fixture /ip4/127.0.0.1/tcp/33445 \
        /reports/node/photo-host/client.sqlite3 --listen &
    python3 -B /app/tests/scripts/sticker_media_fixture.py "$DYAPPD_STORAGE_DIR" \
        >/reports/node/sticker-expiry.log 2>&1 &
    mkfifo /reports/node/search-pages-ready
    /app/build/debug/examples/android_search_pages >/reports/node/search-pages-ready \
        2>/reports/node/search-pages.log &
    if [[ -n ${DYAPP_ANDROID_IDLE_POLICY:-} ]]; then
        python3 -B /app/tests/scripts/android-mail-idle.py probe >/reports/idle-network-probe.txt 2>&1 &
    fi
    mkfifo /reports/node/dns-ready
    python3 -B /app/tests/scripts/android_dns_fixture.py --ready /reports/node/dns-ready \
        >/reports/node/dns-fixture.log 2>&1 &
    timeout 30 head -n 1 /reports/node/dns-ready >/reports/node/dns-ready.json
    exec emulator -avd test_device -port 5554 -accel "${EMULATOR_ACCEL:-off}" -no-window -no-audio -no-metrics \
        -no-boot-anim -no-snapshot -gpu swiftshader_indirect -memory 2048 -cores 2 \
        -feature -Vulkan
    ;;
permissions)
    report_dir="/reports/$HOSTNAME"
    mkdir -p "$report_dir"
    collect_permission_reports() {
        local code=$?
        timeout 30 adb -s emulator-5554 logcat -d >"$report_dir/logcat.txt" 2>&1 || true
        exit "$code"
    }
    trap collect_permission_reports EXIT
    record_artifacts "$report_dir"
    timeout 300 adb -s emulator-5554 install --no-streaming -r /app/build/android/lifecycle/app-base.apk
    timeout 300 adb -s emulator-5554 install --no-streaming -r /app/build/android/app/outputs/apk/androidTest/debug/app-debug-androidTest.apk
    bash /app/tests/scripts/android-lan-permission-phases.sh modern "$report_dir" \
        "10.0.2.2:33445" "198.51.100.2:33445"
    ;;
ui)
    report_dir="/reports/$HOSTNAME"
    mkdir -p "$report_dir"
    safety_capture_started=0
    collect_ui_reports() {
        code=$?
        if [[ $code != 0 ]]; then
            timeout 60 adb -s emulator-5554 exec-out screencap -p \
                >"$report_dir/failure.png" 2>/dev/null || true
            timeout 30 adb -s emulator-5554 shell dumpsys window \
                >"$report_dir/window.txt" 2>&1 || true
            timeout 30 adb -s emulator-5554 shell ip route get 10.0.2.2 \
                >"$report_dir/loopback-route.txt" 2>&1 || true
            grep -E 'mCurrentFocus|mFocusedApp' "$report_dir/window.txt" || true
        fi
        timeout 30 adb -s emulator-5554 logcat -d \
            >"$report_dir/logcat.txt" 2>&1 || true
        if [[ $safety_capture_started == 1 ]] &&
            ! python3 -B /app/tests/scripts/android_safety_evidence.py "$report_dir" "$code" &&
            [[ $code == 0 ]]; then
            code=1
        fi
        exit "$code"
    }
    trap collect_ui_reports EXIT
    record_artifacts "$report_dir"
    timeout 300 adb -s emulator-5554 install --no-streaming -r /app/build/android/lifecycle/app-base.apk
    timeout 300 adb -s emulator-5554 install --no-streaming -r /app/build/android/app/outputs/apk/androidTest/debug/app-debug-androidTest.apk
    # A freshly booted emulator may still show the lock screen or a system ANR dialog over
    # the app; AppUITests requires the app to own the active window.
    timeout 60 adb -s emulator-5554 shell settings put global hide_error_dialogs 1
    timeout 60 adb -s emulator-5554 shell input keyevent KEYCODE_WAKEUP
    timeout 60 adb -s emulator-5554 shell wm dismiss-keyguard
    # The keyboard opening after typed text moves the layout under the next tap. Compose tests
    # type through semantics, so they need no keyboard.
    timeout 60 adb -s emulator-5554 shell ime disable com.android.inputmethod.latin/.LatinIME
    # The broadcast waits for every receiver; a software-emulated API 31 needs minutes.
    timeout 300 adb -s emulator-5554 shell am broadcast -a android.intent.action.CLOSE_SYSTEM_DIALOGS
    phase=${DYAPP_ANDROID_UI_PHASE:-all}
    case "$phase" in all | primary | lifecycle) ;; *) exit 2 ;; esac
    if ! timeout 15 adb -s emulator-5554 shell ip route get 10.0.2.2 \
        >"$report_dir/initial-route.txt" 2>&1; then
        # Boot completion can precede guest networking in either API 31 lane.
        timeout 30 adb -s emulator-5554 shell svc wifi disable
        timeout 30 adb -s emulator-5554 shell svc wifi enable
    fi
    if [[ -n ${DYAPP_ANDROID_IDLE_POLICY:-} ]]; then
        bash /app/tests/scripts/android-mail-idle-phases.sh "$DYAPP_ANDROID_IDLE_POLICY" "$report_dir"
        exit 0
    fi
    bash /app/tests/scripts/android-lan-permission-phases.sh legacy "$report_dir" "10.0.2.2:33445"
    if [[ $phase != lifecycle ]]; then
        # am instrument has no retries: rerun the failed tests twice; failures before a passing
        # run are flaky (practice B5). A failed run that names no test reruns the whole suite.
        # These fixtures run below or in the permission lane with their required arguments.
        phase_only=com.dyapp.LocalNetworkPermissionPhaseTests
        phase_only+=,com.dyapp.RetainedPeerPhaseTests,com.dyapp.WorkerPeerPhaseTests
        phase_only+=,com.dyapp.SearchTests#forgedResultsAreDroppedAndListed,com.dyapp.SearchPaginationTests
        phase_only+=,com.dyapp.EmployerSearchTests
        phase_only+=,com.dyapp.NativeIncomingPngPhaseTests,com.dyapp.ProfilePublicationRestartTests
        phase_only+=,com.dyapp.OwnerApprovalVisualTests,com.dyapp.OwnerApprovalImeTests,com.dyapp.ReceiveVisualTests
        phase_only+=,com.dyapp.LinkReviewVisualTests,com.dyapp.ReceivedViewsVisualTests
        phase_only+=,com.dyapp.UpdateNoticeVisualTests,com.dyapp.PresenceVisualTests,com.dyapp.SearchRecoveryVisualTests
        phase_only+=,com.dyapp.ChatLinksVisualTests
        phase_only+=,com.dyapp.ProfileShareVisualTests
        phase_only+=,com.dyapp.DeviceDirectoryVisualTests,com.dyapp.ReadmeVisualTests,com.dyapp.ContactSafetyVisualTests
        phase_only+=,com.dyapp.SystemAppLockTests,com.dyapp.GuestFingerprintEnrollmentTests
        phase_only+=,com.dyapp.NativeAccessibilityAuditTests,com.dyapp.AccessibilityAuditFixtureTests
        phase_only+=,com.dyapp.MailNetworkValidationTests,com.dyapp.MailIdlePolicyTests,com.dyapp.NativeOutboxRetryTests
        failed=() only=() minimum=3
        safety_capture_started=1
        for attempt in 1 2 3; do
            # Retry only finished JUnit failures, never an uncertain remote invocation.
            run_instrumentation "$report_dir/instrumentation.txt" 900 -e notClass "$phase_only" "${only[@]}"
            identity_args=()
            if [[ $attempt == 1 && ${#only[@]} -eq 0 ]]; then
                identity_args=(--expected-from-source /app/clients/android/app/src/androidTest/kotlin --not-class "$phase_only")
            fi
            if python3 /app/tests/scripts/check-instrumentation-results.py \
                "$report_dir/instrumentation.txt" "$minimum" "${identity_args[@]}"; then
                break
            fi
            [[ $attempt != 3 ]] || exit 1
            cp -f "$report_dir/instrumentation.txt" "$report_dir/instrumentation-$attempt.txt"
            failed+=("$report_dir/instrumentation-$attempt.txt")
            # The same pattern as check-flaky.py; adb shell passes the list to a device shell,
            # so it is single-quoted for nested classes ($).
            tests=$(sed -nE 's/^[0-9]+\) ([A-Za-z0-9_]+)\(([A-Za-z0-9_.$]+)\)$/\2#\1/p' \
                "$report_dir/instrumentation-$attempt.txt" | paste -sd, -)
            listed=$(grep -cE '^[0-9]+\) ' "$report_dir/instrumentation-$attempt.txt" || true)
            if [[ -n $tests && $(tr , '\n' <<<"$tests" | wc -l) == "$listed" ]]; then
                only=(-e class "'$tests'") minimum=1
            else
                only=() minimum=3
            fi
        done
        python3 /app/tests/scripts/check-flaky.py "${failed[@]}"
    fi
    if [[ $phase != primary ]]; then
        report="$report_dir/outbox-retry.txt"
        run_instrumentation "$report" 900 -e class com.dyapp.NativeOutboxRetryTests
        python3 /app/tests/scripts/check-instrumentation-results.py "$report" 1
        # Explicit phases own the real host peer; never retry an uncertain submission.
        node_action() {
            timeout 30 bash /app/tests/scripts/android-node-control.sh command /reports/node "$1" \
                >"$report_dir/${2:-node}-$1.txt"
        }
        sha256sum /app/build/debug/examples/android_photo_fixture >"$report_dir/photo-host-binary.sha256"
        stop_photo_host() {
            timeout 30 bash /app/tests/scripts/android-node-control.sh command /reports/node/photo-host stop \
                >"$report_dir/photo-host-stop.txt"
        }
        png_phase() {
            local phase=$1 deadline=300 report
            [[ $phase != prepare ]] || deadline=900
            report="$report_dir/instrumentation-incoming-png-$phase.txt"
            (run_instrumentation "$report" "$deadline" \
                -e incomingPngPhase "$phase" -e class com.dyapp.NativeIncomingPngPhaseTests) || return
            python3 /app/tests/scripts/check-instrumentation-results.py "$report" 1
        }
        # shellcheck source=tests/scripts/android-png-phases.sh
        source /app/tests/scripts/android-png-phases.sh
        # Separate invocations exercise isolated and actual-worker native registries.
        peer_phase() {
            local fixture=$1 phase=$2 argument test_class deadline=300
            local report="$report_dir/$fixture-peer-${3:-$phase}.txt"
            case "$fixture:$phase" in
            worker:prepare | worker:catchUpScheduled | worker:catchUpSearchOutbox) deadline=900 ;;
            esac
            case "$fixture" in
            retained)
                argument=retainedPeerPhase
                test_class=RetainedPeerPhaseTests
                ;;
            worker)
                argument=workerPeerPhase
                test_class=WorkerPeerPhaseTests
                ;;
            *) return 2 ;;
            esac
            run_instrumentation "$report" "$deadline" \
                -e "$argument" "$phase" -e class "com.dyapp.$test_class" || return
            python3 /app/tests/scripts/check-instrumentation-results.py "$report" 1
        }
        probe_worker_job() {
            timeout 60 adb -s emulator-5554 shell cmd jobscheduler get-job-state \
                --user current com.dyapp "$1" >"$report_dir/worker-$2-job.txt" 2>&1 &&
                test -s "$report_dir/worker-$2-job.txt"
        }
        reboot_worker() {
            probe_worker_job 1 before-reboot || return
            python3 /app/tests/scripts/android_lifecycle.py --job-id 2 \
                --report "$report_dir/worker-reboot.json" >"$report_dir/worker-reboot.txt" 2>&1 || return
            probe_worker_job 1 after-reboot
        }
        upgrade_worker() {
            timeout 300 adb -s emulator-5554 install --no-streaming -r \
                /app/build/android/lifecycle/app-upgrade.apk \
                >"$report_dir/worker-upgrade.txt" 2>&1 || return
            # Probe before instrumentation/Application.onCreate can recreate a lost registration.
            probe_worker_job 1 upgrade || return
            probe_worker_job 2 upgrade-search || return
            peer_phase worker upgraded
        }
        offline_worker_phases() {
            peer_phase worker prepareSearchOutbox || return
            # Exercise the independent PNG lifecycle while the signed search update matures.
            run_png_phases || return
            node_action stop || return
            if peer_phase worker queue &&
                peer_phase worker verifySearchOutbox verifySearchOutbox-before-reboot &&
                reboot_worker &&
                peer_phase worker verifySearchOutbox verifySearchOutbox-after-reboot &&
                upgrade_worker; then
                node_action start || return
                # shellcheck source=tests/scripts/android-worker-network.sh
                source /app/tests/scripts/android-worker-network.sh
                worker_catch_up "$report_dir"
            else
                node_action start || true
                return 1
            fi
        }
        for fixture in retained worker; do
            if peer_phase "$fixture" prepare && peer_phase "$fixture" reopen; then
                if [[ $fixture == worker ]] && ! offline_worker_phases; then
                    peer_phase worker cleanup || true
                    exit 1
                fi
                peer_phase "$fixture" cleanup
            else
                peer_phase "$fixture" cleanup || true
                exit 1
            fi
        done
    fi
    if [[ $phase != primary ]]; then
        timeout 30 adb -s emulator-5554 shell am force-stop com.dyapp
        python3 -B /app/tests/scripts/android-publication-interruption.py \
            "$report_dir/publication-restart-interrupt.txt"
        for publication_phase in resume reopen; do
            timeout 30 adb -s emulator-5554 shell am force-stop com.dyapp
            report="$report_dir/publication-restart-$publication_phase.txt"
            run_instrumentation "$report" 300 -e publicationRestartPhase "$publication_phase" \
                -e class com.dyapp.ProfilePublicationRestartTests
            python3 /app/tests/scripts/check-instrumentation-results.py "$report" 1
        done
        report="$report_dir/worker-mail-network.txt"
        run_instrumentation "$report" 360 -e workerMailNetwork true \
            -e class com.dyapp.MailNetworkValidationTests
        python3 /app/tests/scripts/check-instrumentation-results.py "$report" 1
    fi
    if [[ $phase != lifecycle ]]; then
        # Start the separate signed search fixture and read its bound port and public test IDs.
        timeout 30 head -n 1 /reports/node/search-pages-ready >"$report_dir/search-pages-ready.json"
        search_pages_args=$(python3 -B -c '
import json, sys
fixture = json.load(open(sys.argv[1]))
prefix, port = fixture["address"].rsplit("/", 1)
assert prefix == "/ip4/127.0.0.1/tcp" and 0 < int(port) < 65536
peers = [fixture[key] for key in ("returning", "newcomer", "invalid")]
assert all(len(peer) == 64 and all(char in "0123456789abcdef" for char in peer) for peer in peers)
print(f"10.0.2.2:{int(port)}", *peers)
' "$report_dir/search-pages-ready.json")
        read -r search_pages_node returning newcomer invalid <<<"$search_pages_args"
        run_instrumentation "$report_dir/search-pages.txt" 300 -e searchPagesNode "$search_pages_node" \
            -e returningPeer "$returning" -e newcomerPeer "$newcomer" -e invalidPeer "$invalid" \
            -e class com.dyapp.SearchPaginationTests
        python3 /app/tests/scripts/check-instrumentation-results.py "$report_dir/search-pages.txt" 1
        run_instrumentation "$report_dir/search-employer.txt" 300 -e searchPagesNode "$search_pages_node" \
            -e returningPeer "$returning" -e class com.dyapp.EmployerSearchTests
        python3 /app/tests/scripts/check-instrumentation-results.py "$report_dir/search-employer.txt" 1
        # Forged-result fixture: with every indexed signature flipped, a search must list no profile.
        python3 /app/tests/scripts/forge-search-index.py /reports/node/storage
        run_instrumentation "$report_dir/forged.txt" 300 -e forged 1 \
            -e class com.dyapp.SearchTests#forgedResultsAreDroppedAndListed
        python3 /app/tests/scripts/check-instrumentation-results.py "$report_dir/forged.txt" 1
        timeout 60 adb -s emulator-5554 exec-out run-as com.dyapp cat files/ui-ready.png >"$report_dir/ready.png"
        test -s "$report_dir/ready.png"
        run_startup
    fi
    ;;
*)
    echo "Unknown suite: $1" >&2
    exit 2
    ;;
esac
