# xovi-tripletap-rs

Press the power button three times to start xovi again on a reMarkable tablet. One small static Rust binary with its
systemd service, for the Paper Pro family and reMarkable 1 and 2. Installs without restarting the interface and
repairs after an OS update. A Rust rewrite of rmitchellscott/xovi-tripletap.

> **Status: in development.** No release yet. The design is in [CLAUDE.md](CLAUDE.md).

## What it does

A service watches the power button. Three presses within two seconds of each other run `/home/root/xovi/start`,
which restarts the tablet's interface with the [xovi](https://github.com/asivery/xovi) mods loaded: the way back after
an update or a crash left the interface without them.

## Install

Releases carry `xovi-tripletap-<version>-aarch64` (Paper Pro family) and `xovi-tripletap-<version>-armv7`
(reMarkable 1 and 2), with `SHA256SUMS`. On the tablet, as root:

```sh
./xovi-tripletap install
```

`--dry-run` shows what would change first. `uninstall`, `repair` (after an OS update) and `status` are the other
commands. The settings are in `/home/root/xovi-tripletap/config`.

## Credits

The idea and the behaviour come from [rmitchellscott/xovi-tripletap](https://github.com/rmitchellscott/xovi-tripletap)
(GPL-3.0). This is an independent implementation in Rust, written from that project's documented behaviour; none of
its script text is carried over. Its install directory, service name and config keys are kept so this tool can
replace it in place.

## Licence

[AGPL-3.0](LICENSE).
