# CLAUDE.md: instructions for working in rmTripletap

Press the power button three times to start xovi again on a reMarkable tablet. One small static Rust binary with its
systemd service, for the Paper Pro family and reMarkable 1 and 2. Installs without restarting the interface and
repairs after an OS update. A Rust rewrite of rmitchellscott/xovi-tripletap; the command and its service keep the
original's name, `xovi-tripletap`, so it replaces the original in place.

Read this page first, then [CONTRIBUTING.md](CONTRIBUTING.md).

## The check

```text
scripts/check.sh   lint, clippy (zero warnings), unit tests; the tablet build where the tools exist, else CI
scripts/build.sh   the static aarch64 and armv7 binaries into dist/, with SHA256SUMS (CI runs it)
```

## Rules

- Work on a branch and merge through a pull request with squash auto-merge once Lint and CI pass.
- Tests run on a computer without a tablet; anything that touches the tablet is behind `cfg(target_os = "linux")`.
- Nothing is installed on the maintainer's computer to build for the tablet: CI builds the binaries.
- Before the maintainer tags a release, a pull request renames `## [Unreleased]` in CHANGELOG.md to
  `## [x.y.z] - YYYY-MM-DD`: the release workflow takes the release notes from that section.

## Never

- Never write a host name, address, device id, account name or token of a real installation into a tracked file, a
  commit message, an issue or a log excerpt. Examples use `example.com` and `CHANGE_ME`.
- Never push a tag: releases are the maintainer's.
- Never touch the tablet's bootloader, partitions, A/B slots or firmware.
- Never rename the binary, the crate, the systemd unit or a tablet path: the product is rmTripletap, but the
  command, its service and its files keep the name `xovi-tripletap`, so it replaces the original in place.

## Design (for the session that builds it)

Built: `src/config.rs` (the config), `src/watch.rs` (events, press counting, idle wait inputs), `src/setup.rs` (the
commands and the service loop), `src/limit.rs` (commands with a time limit), `src/persist.rs` (lasting writes). Proven
in CI: the unit tests, and the lasting writes on real mounts shaped like the tablet's (`tests/overlay.sh`, as root).
Run on a Paper Pro Move (OS 3.29.1) on 2026-12-18: install over the original, the triple press, a reboot.

Safety rules, from the audit (SAF-11, SAF-06): each trigger restarts the interface, and the tablet allows four
interface starts in ten minutes (`StartLimitBurst=4` on `xochitl.service`; the fifth reboots it). So a completed
sequence triggers only 300 s after the last action ended (`watch::COOLDOWN_MS`, `Trigger::done`), and is refused
when the journal shows three starts of `xochitl.service` in the last 600 s (`journalctl -q -o short-unix
--since=-600s MESSAGE_ID=<SD_MESSAGE_UNIT_STARTED> UNIT=xochitl.service`, read only; an unreadable journal leaves
the cooldown alone); every command it runs (xovi's start and stop, the configured commands) runs in its own process group
and is killed with everything it started after 120 s (`limit::COMMAND_LIMIT`); the unit stops restarting after five
failed starts in ten minutes (`StartLimitBurst=5`, `StartLimitIntervalSec=600`). `persist::change_at` reads the
running system's files before the lasting write, so a first install still counts what changed.

### Licence care

The original, rmitchellscott/xovi-tripletap (v1.1.1, commit 46c6a959), is GPL-3.0. Write from its behaviour only, as
described here; carry over none of its script text or comments. AGPL-3.0 is compatible with GPL-3.0 in any case,
and the README credits the original.

### What the original does

- A service (`/etc/systemd/system/xovi-tripletap.service`, `Restart=always`, enabled into `multi-user.target`) runs a
  bash loop over `evtest` (a bundled binary) on `/dev/input/event0` (`event1` on a reMarkable 1). A key press of
  code 116 (`KEY_POWER`, value 1) within `TIME_THRESHOLD` seconds (default 2, whole seconds) of the previous one adds
  to a count; at `REQUIRED_PRESSES` (default 3) it triggers and starts over.
- A trigger: on OS 3.28 or later (or an unknown version) it first waits until the interface (`xochitl`) has used no
  CPU for about 300 ms, at most 6 s (stopping it while it draws can crash it). Then, for `TRIGGER_ACTION="start"`,
  the `PRE_START_COMMANDS`, `/home/root/xovi/start`, the `POST_START_COMMANDS`; for `"toggle"`, `/home/root/xovi/stock`
  when xochitl's unit environment has `LD_PRELOAD=/home/root/xovi/xovi.so`, else the start path.
- Files in `/home/root/xovi-tripletap`: `config` (shell variables and bash arrays, created from `config.default`),
  `version.txt`, its scripts and `evtest`. Its enable script, on a Paper Pro, remounts `/` writable and runs
  `umount -R /etc` before copying the unit in, which also drops xovi's drop-in from the running system; that is why
  rmfakecloud-rs's dispatcher restarts the interface through xovi's start after enabling it. Optional extras
  (qt-resource-rebuilder version switching) are out of scope.

### What rmfakecloud-rs relies on today (read-only for this repository; track A owns it)

- `src/link/tripletap.rs` pins the original's files by commit and sha256; the dispatcher (`tablet/link.sh`) writes
  them to `/home/root/xovi-tripletap`, runs its enable script, then restarts the interface. `tripletap-version` reports
  `version.txt` (characters `A-Za-z0-9.-`) when `systemctl is-enabled xovi-tripletap.service` succeeds.
- Keep the directory, the unit name and `version.txt`, so this tool replaces the original in place and that check
  keeps working. Switching the server to this tool (a new pin and dispatcher step) is track A's change.

### The plan

One static binary, `xovi-tripletap`, no C code, `libc` only on Linux:

- `run` (what the unit's `ExecStart` runs): reads the config (the same keys and the shell-like syntax, parsed, never
  executed as a script; `TIME_THRESHOLD` may be fractional; an optional `INPUT_DEVICE`), reads `struct input_event`
  records straight from the device (24 bytes on 64-bit, 16 on 32-bit), counts by the events' own timestamps (they keep
  counting across a sleep, unlike a monotonic clock), ignores presses made while a trigger ran, and runs commands with
  `/bin/sh -c`.
- `install [--dry-run]`: copies itself to `/home/root/xovi-tripletap/xovi-tripletap`, writes `config.default` and
  `config` only when missing (the original's files stay, so its own enable script is the way back), `version.txt`;
  writes the unit (`RequiresMountsFor=/home/root`) and its enable link as lasting writes (below); `daemon-reload`;
  restarts the service. It never restarts the interface.
- `repair`: the unit and link again from the installed binary, for after an OS update. `uninstall`: stop, remove both,
  `daemon-reload`, delete the directory. `status`: one `key=value` line with `repair=needed` (and exit 3) when the
  binary is there and the unit is not. Every line for scripts is in `docs/INTERFACE.md`.

### Lasting writes without `umount -R /etc` (proven in CI on real mounts and on a Paper Pro Move)

Facts read on a Paper Pro Move, OS 3.29.1: `/` is ext4, read-only; `/etc` is an overlay whose lower directory is the
root partition's own `/etc` and whose upper is a tmpfs (`/var/volatile/etc`), so anything written through it is gone
at the next boot; `/etc/dropbear` and xovi's tmpfs drop-in (`/etc/systemd/system/xochitl.service.d`) are mounted on
top. BusyBox userland.

The idea: a thread calls `unshare(CLONE_NEWNS)`, makes its mounts private, detaches every mount at or under `/etc` in
that namespace only, and remounts `/` writable there (`MS_REMOUNT` changes the superblock, which is global, and that
namespace's mount; the global `/` mount keeps its own read-only flag). Files written there go to the root partition's
`/etc`, the overlay's lower layer, which the next boot reads. The thread remounts `/` read-only and ends; the same
change is then written through the global `/etc` so systemd sees it now. On reMarkable 1 and 2 (`/` writable, no
overlay) one plain write is enough. After an OS update the other A/B slot boots without the unit; `/home` keeps the
binary and config, and `repair` puts the unit back (until then triple-tap does not run, as with the original).

### How the writes persist, and what is proven

- **Across a reboot.** The overlay's upper layer (`/var/volatile/etc`) is a tmpfs, empty at every boot; the lower layer
  is the root partition's own `/etc`. The lasting copy is written into that lower layer, so after a reboot the overlay
  shows it. The running copy, written through the overlay, only makes the change visible before that reboot.
- **After an OS update.** An update writes the new system to the other A/B root partition and boots it; that partition
  has none of these files. The home partition (`/home`, encrypted, kept by updates) still holds the binary and its
  config, so `repair` writes the system files again. Until then the tool does not run (as with the
  original). Nothing here touches the bootloader, the partitions or the A/B slots.
- **Proven in CI** (`tests/overlay.sh`, on Ubuntu's kernel, as root, on mounts shaped like the tablet's: a read-only
  ext4 root on a writable device, an overlay on its `etc` with a tmpfs upper layer, a tmpfs drop-in on top): the change
  lands in the root's own `etc` and in the running overlay; the drop-in stays mounted with its file; the root stays
  read-only for everyone else; the change is still there when the overlay is made anew with an empty upper layer.
- **Read on the tablet, read-only** (Paper Pro Move, OS 3.29.1, kernel 6.12): `/` is `/dev/root` (a plain ext4
  partition, no dm-verity), read-only both as a mount and as a superblock; `/etc` is the overlay above, with shared
  propagation; the drop-in tmpfs is on `/etc/systemd/system/xochitl.service.d`; mount namespaces and
  `/proc/thread-self` exist. The power button is `event0` (`44440000.bbnsm:pwrkey`). `update.conf` has no
  `RELEASE_VERSION`, so the OS version comes from `IMG_VERSION` in `/etc/os-release`.
- **Proven on the tablet** (Paper Pro Move, OS 3.29.1, 2026-12-18): the root partition becomes writable in the
  private namespace, the files land in both layers, and they are there after a real reboot. That build could not make
  the partition itself read-only again ("Resource busy": the running `/etc` overlay still held the files it had
  replaced); `/` stayed read-only for every program and was read-only after the reboot. Since then the tool drops
  those cached entries and tries again (`persist::read_only_again`); CI reproduces the refusal and checks the
  partition's own flag (`tests/overlay.sh`). On 2026-12-18 1.0.0 was also installed over 0.1.0 on the tablet; an
  upgrade writes no system file, so it did not exercise that retry. Unproven: that retry on the tablet, and `repair`
  after a real OS update.

### CI and testing

Nothing is installed on the maintainer's PC (his answer: "No, build on GitHub"); the PC runs clippy and the unit
tests for its own target. Linux-only code sits behind `cfg(target_os = "linux")` and is compiled and tested by CI on
Ubuntu; `scripts/build.sh` makes the static aarch64 and armv7 binaries. A test plan for the tablet goes to the lead,
who arranges it with track A: the files written, the commands, and how to undo it (the original's files are pinned by
rmfakecloud-rs and can be put back through the link).
