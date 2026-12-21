#!/bin/bash
# Keep each attempt for diagnosis and print only the last attempt to CI.
run_gradle_with_mirror() {
    local report_dir=$1 project_dir=$2 attempt log status
    shift 2
    mkdir -p "$report_dir" || return
    export DYAPP_GRADLE_CENTRAL_MIRROR=0
    for attempt in 1 2 3; do
        log="$report_dir/gradle-build-${attempt}.log"
        if (cd "$project_dir" && "$@") >"$log" 2>&1; then
            cat "$log"
            return
        else
            status=$?
        fi
        if [[ $attempt == 3 ]] ||
            ! grep -Fq 'https://repo.maven.apache.org/maven2/' "$log" ||
            ! grep -Fq 'Received status code 429 from server' "$log"; then
            cat "$log" || true
            return "$status"
        fi
        echo "Maven Central throttled Gradle; retrying with its Google Cloud mirror."
        export DYAPP_GRADLE_CENTRAL_MIRROR=1
        sleep "$((attempt * 15))" || return
    done
}
