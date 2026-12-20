# shellcheck shell=bash
# Sourced by the Android lifecycle runner after the fixture node restart.
worker_network_snapshot() {
    local report=$1 route_status=0
    {
        date -u +%FT%TZ
        timeout 15 adb -s emulator-5554 shell ip route get 10.0.2.2 || route_status=$?
        printf 'guest-route-exit=%s\n' "$route_status"
    } >"$report" 2>&1
    node_action loopback "$(basename "$report" .txt)" || true
}

worker_catch_up() {
    local reports=$1 phase_status=0
    worker_network_snapshot "$reports/worker-network-before.txt"
    peer_phase worker catchUpScheduled || phase_status=$?
    if ((phase_status != 0)); then
        worker_network_snapshot "$reports/worker-network-failed.txt"
        return "$phase_status"
    fi
    peer_phase worker catchUpSearchOutbox
}
