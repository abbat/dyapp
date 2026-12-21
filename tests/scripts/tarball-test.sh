#!/bin/bash
# Runs the manual's tarball installation on a clean Debian 12, as far as a container without
# systemd allows: user, files and modes, then the node started as the unit's ExecStart would.
set -euo pipefail
cd /tmp
tar -xzf /deb/dyappd-*-linux-gnu.tar.gz
cd dyappd-*-linux-gnu
test "$(ls)" = "$(printf 'LICENSE\ndyappd\ndyappd.service\ndyappd.toml')"
# The manual's commands, in its order.
install -m 0755 dyappd /usr/local/bin/dyappd
install -D -m 0644 dyappd.toml /etc/dyappd/dyappd.toml
mkdir -p /etc/systemd/system # present on a host with systemd
install -m 0644 dyappd.service /etc/systemd/system/dyappd.service
useradd --system --user-group --home-dir /var/lib/dyappd --shell /usr/sbin/nologin dyappd
install -d -o dyappd -g dyappd -m 0750 /var/lib/dyappd
grep -qx "ExecStart=/usr/local/bin/dyappd --config /etc/dyappd/dyappd.toml" \
    /etc/systemd/system/dyappd.service
grep -qx "User=dyappd" /etc/systemd/system/dyappd.service
# Leave the unpacked example config behind before exercising implicit lookup.
cd /tmp
# A plain command, so "${node[@]} &" leaves the node itself in $!.
node=(setpriv --reuid dyappd --regid dyappd --init-groups --no-new-privs
    env RUST_LOG=info DYAPPD_NETWORK_ID_POW_BITS=8
    /usr/local/bin/dyappd)
as_node() { "${node[@]}" "$@"; }
# The implicit status path must match a daemon started with an explicit service config.
# Insert the root key before the packaged TOML tables.
sed -i '1i listen = ["127.0.0.1:33446"]' /etc/dyappd/dyappd.toml
as_node keygen | grep -q "^12D3Koo"
test "$(stat -c %a /var/lib/dyappd/node.key)" = 600
coproc DAEMON { exec "${node[@]}" --config /etc/dyappd/dyappd.toml 2>&1; }
pid=$DAEMON_PID
exec {node_log}<&"${DAEMON[0]}"
trap 'kill "$pid" 2>/dev/null || true' EXIT
deadline=$((SECONDS + 30))
ready=false
while remaining=$((deadline - SECONDS)) && ((remaining > 0)) &&
    IFS= read -r -t "$remaining" -u "$node_log" line; do
    printf '%s\n' "$line" >>/tmp/node.log
    if [[ $line == *listening*'/ip4/127.0.0.1/tcp/33446'* ]]; then
        ready=true
        break
    fi
done
if [[ $ready != true ]]; then
    cat /tmp/node.log
    exit 1
fi
# The listener event precedes the first successful Info response used by status.
deadline=$((SECONDS + 30))
ready=false
while remaining=$((deadline - SECONDS)) && ((remaining > 0)) && kill -0 "$pid"; do
    if timeout "${remaining}s" "${node[@]}" info 127.0.0.1:33446 >/tmp/info.txt 2>&1; then
        ready=true
        break
    fi
done
if [[ $ready != true ]]; then
    echo "dyappd did not answer Info on the configured listener" >&2
    cat /tmp/node.log /tmp/info.txt >&2
    exit 1
fi
if ! as_node status >/tmp/status.txt 2>&1 || ! grep -qx "node running" /tmp/status.txt; then
    cat /tmp/node.log /tmp/status.txt >&2
    exit 1
fi
# An explicit file takes precedence even while the canonical service is answering.
printf 'listen = ["127.0.0.1:1"]\n' >/tmp/alternate-dyappd.toml
alternate_status=0
as_node --config /tmp/alternate-dyappd.toml status >/tmp/alternate-status.txt || alternate_status=$?
test "$alternate_status" = 3
grep -qx "node stopped" /tmp/alternate-status.txt
kill -TERM "$pid"
timeout 30s tail --pid="$pid" -f /dev/null
wait "$pid"
trap - EXIT
exec {node_log}<&-
status=0
as_node status >/tmp/status.txt || status=$?
test "$status" = 3
grep -qx "node stopped" /tmp/status.txt
echo "dyappd tarball installs on Debian 12 and runs as dyappd"
