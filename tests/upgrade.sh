#!/usr/bin/env bash
# Installs an earlier release and then this build over it, on a machine with systemd (CI's runner), as root: an
# upgrade must keep the config, write the new version, leave the service in place and running, and change nothing
# else. The runner's / is writable, as on a reMarkable 1 or 2, so this covers the plain write; tests/overlay.sh covers
# the Paper Pro's overlay. Its output is the README's example of a real install.
#
#   sudo tests/upgrade.sh /path/to/the/earlier/binary /path/to/this/binary
set -euo pipefail
old=${1:?the earlier binary}
new=${2:?this build}
dir=/home/root/xovi-tripletap
want=$("$new" version)
fail() { echo "FAIL: $*"; exit 1; }
cleanup() { "$dir/xovi-tripletap" uninstall >/dev/null 2>&1 || true; rm -f /tmp/xovi-tripletap /run/fake-power-button; }
trap cleanup EXIT

# the runner has no power button: the service watches a pipe nobody writes to, so it runs and waits
mkdir -p "$dir"
mkfifo /run/fake-power-button
# a pipe opens only once something holds its other end: this script holds it while the test runs
exec 3<>/run/fake-power-button
printf 'TRIGGER_ACTION="start"\nTIME_THRESHOLD=2\nREQUIRED_PRESSES=3\nINPUT_DEVICE="/run/fake-power-button"\n' > "$dir/config"
config_before=$(sha256sum "$dir/config")

echo "== the earlier release: $("$old" version)"
cp "$old" /tmp/xovi-tripletap
/tmp/xovi-tripletap install
"$dir/xovi-tripletap" status | tee /tmp/status
grep -q "installed=yes unit=yes enabled=yes active=yes repair=no" /tmp/status || fail "the earlier release is not in place"

echo "== this build over it: $want"
cp "$new" /tmp/xovi-tripletap
echo '$ xovi-tripletap install --dry-run'
/tmp/xovi-tripletap install --dry-run | tee /tmp/dry
[ "$(tail -n 1 /tmp/dry)" = "xovi-tripletap installed restart=no dry-run=yes" ] || fail "the dry run's last line"
echo '$ xovi-tripletap install'
/tmp/xovi-tripletap install | tee /tmp/install
[ "$(tail -n 1 /tmp/install)" = "xovi-tripletap installed restart=no" ] || fail "the install's last line"
echo '$ xovi-tripletap status'
"$dir/xovi-tripletap" status | tee /tmp/status
grep -q "^xovi-tripletap status version=$want installed=yes unit=yes enabled=yes active=yes repair=no" /tmp/status || fail "the upgrade is not in place"
[ "$(cat "$dir/version.txt")" = "$want" ] || fail "version.txt is not $want"
[ "$(sha256sum "$dir/config")" = "$config_before" ] || fail "the upgrade changed the config"
cmp -s "$new" "$dir/xovi-tripletap" || fail "the installed binary is not this build"
for _ in 1 2 3 4 5 6 7 8 9 10; do
    journalctl -u xovi-tripletap.service -n 1 --no-pager -o cat > /tmp/journal
    grep -q "watching /run/fake-power-button" /tmp/journal && break
    sleep 1
done
cat /tmp/journal
grep -q "watching /run/fake-power-button" /tmp/journal || fail "the service does not watch the button"

# without the service file (as after an OS update) status says repair=needed and exits 3
mv /etc/systemd/system/xovi-tripletap.service /tmp/unit.saved
rc=0; "$dir/xovi-tripletap" status > /tmp/status || rc=$?
mv /tmp/unit.saved /etc/systemd/system/xovi-tripletap.service
[ "$rc" = 3 ] || fail "status exited $rc with a repair needed, not 3"
grep -q " repair=needed$" /tmp/status || fail "status does not say repair=needed: $(cat /tmp/status)"

echo '$ xovi-tripletap uninstall --dry-run'
"$dir/xovi-tripletap" uninstall --dry-run
echo "ok   an install of $want over $("$old" version) is an ordinary upgrade"
