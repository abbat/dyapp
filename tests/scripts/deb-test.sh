#!/bin/bash
# Installs the package on a clean Debian 12 and starts the node as the package's user.
set -euo pipefail
deb=$(ls /deb/dyappd_*.deb)
# A link-local resolver gets a warning on configure, another one none. The container's
# resolv.conf is a mount, so it is rewritten in place and restored.
cp -f /etc/resolv.conf /tmp/resolv.conf
echo "nameserver 169.254.169.254" >/etc/resolv.conf
dpkg -i "$deb" >/dev/null 2>/tmp/dpkg.log
grep -q "nameserver 169.254.169.254 .* link-local" /tmp/dpkg.log || {
    cat /tmp/dpkg.log
    exit 1
}
echo "nameserver 10.0.0.2" >/etc/resolv.conf
dpkg -i "$deb" >/dev/null 2>/tmp/dpkg.log
if grep -q link-local /tmp/dpkg.log; then
    cat /tmp/dpkg.log
    exit 1
fi
cat /tmp/resolv.conf >/etc/resolv.conf
# Debian 12's systemd knows every directive; an unknown key is only a warning, so any output fails.
if ! verify=$(systemd-analyze verify --man=no /lib/systemd/system/dyappd.service 2>&1) ||
    [ -n "$verify" ]; then
    echo "$verify"
    exit 1
fi
getent passwd dyappd | grep -q ':/var/lib/dyappd:/usr/sbin/nologin$'
test "$(stat -c %U /var/lib/dyappd)" = dyappd
# No systemd in the container: run what ExecStart runs, as User= would. A low proof of work keeps
# keygen fast.
# A plain command, so "${node[@]} &" leaves the node itself in $!.
node=(setpriv --reuid dyappd --regid dyappd --init-groups --no-new-privs
    env RUST_LOG=info DYAPPD_NETWORK_ID_POW_BITS=8 CREDENTIALS_DIRECTORY=/run/creds
    /usr/bin/dyappd)
as_node() { "${node[@]}" "$@"; }
if as_node >/tmp/node.log 2>&1; then exit 1; fi
grep -q "dyappd keygen" /tmp/node.log || {
    cat /tmp/node.log
    exit 1
}
# The packaged default: the key piped to systemd-creds, which the unit decrypts into a credential
# readable by the service user only. Here the pipe ends in that credential directly.
grep -qx LoadCredentialEncrypted=node.key /lib/systemd/system/dyappd.service
mkdir -p /run/creds
as_node keygen - >/run/creds/node.key 2>/tmp/keygen.log
grep -q "^12D3Koo" /tmp/keygen.log
chgrp dyappd /run/creds/node.key
chmod 0440 /run/creds/node.key
test ! -e /var/lib/dyappd/node.key
"${node[@]}" >/tmp/node.log 2>&1 &
sleep 3
test "$(cat /proc/$!/comm)" = dyappd
# Not dumpable: the files in /proc/<pid> of such a process belong to root.
test "$(stat -c %U /proc/$!/status)" = root || {
    cat /tmp/node.log
    exit 1
}
grep -qx LimitCORE=0 /lib/systemd/system/dyappd.service
# The running node picks up a deny entry within 10 seconds; root may not touch the stores.
as_node deny add 203.0.113.9/24 deb test >/dev/null
if /usr/bin/dyappd status 2>/dev/null; then exit 1; fi
sleep 11
as_node status >/tmp/status.txt 2>&1 || true
grep -qx "node running" /tmp/status.txt || {
    cat /tmp/node.log /tmp/status.txt
    exit 1
}
kill $! || {
    cat /tmp/node.log
    exit 1
}
wait $! || true
grep -q "listening" /tmp/node.log || {
    cat /tmp/node.log
    exit 1
}
# Loaded at start and once after the change.
test "$(grep -c "deny list loaded" /tmp/node.log)" = 2 || {
    cat /tmp/node.log
    exit 1
}
as_node deny list | grep -q "^203.0.113.0/24	.*	deb test$"
# Stopped: status exits 3 and still reads the stores.
if as_node status >/tmp/status.txt; then exit 1; fi
grep -qx "node stopped" /tmp/status.txt
grep -qx "deny_entries 1" /tmp/status.txt
test "$(as_node id)" = "$(cat /tmp/keygen.log)"
dpkg -r dyappd >/dev/null
echo "dyappd package installs on Debian 12, runs as dyappd and removes"
