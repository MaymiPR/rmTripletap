<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/branding/banner-dark.svg">
    <img src="docs/branding/banner-light.svg" width="100%"
      alt="rmTripletap: press the power button three times to start xovi again">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/MaymiPR/rmTripletap/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/MaymiPR/rmTripletap?color=0E7C66&label=release"></a>
  <a href="https://github.com/MaymiPR/rmTripletap/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/MaymiPR/rmTripletap/actions/workflows/ci.yml/badge.svg"></a>
  <img alt="Tested on: Paper Pro Move, software 3.29.1" src="https://img.shields.io/badge/tested%20on-Paper%20Pro%20Move%2C%203.29.1-1d2333">
  <a href="LICENSE"><img alt="License: AGPL v3" src="https://img.shields.io/badge/license-AGPL--3.0-0E7C66"></a>
  <a href="https://claude.com/claude-code"><img alt="Built with Claude Code" src="https://img.shields.io/badge/built%20with-Claude%20Code-D97757?logo=claude&logoColor=white"></a>
</p>

# rmTripletap

Press the power button three times to start xovi again on a reMarkable tablet. One small static Rust binary with its
systemd service, for the Paper Pro family and reMarkable 1 and 2. Installs without restarting the interface and
repairs after an OS update. A Rust rewrite of rmitchellscott/xovi-tripletap; the command and its service keep the
original's name, `xovi-tripletap`, so it replaces the original in place.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/hero-dark.svg">
    <img src="docs/screenshots/hero.svg" width="100%"
      alt="On a Paper Pro Move: an upgrade from 0.1.0 writes the binary and version.txt; status 1.0.0, all yes">
  </picture>
</p>

[xovi](https://github.com/asivery/xovi) loads mods into the tablet's interface. After an update or a crash the
interface can come back without them; three quick presses of the power button run xovi's own start script, which
restarts the interface with the mods loaded.

> **Tested on a Paper Pro Move, firmware 3.29.1** (2026-12-18): installed over the original, the triple press started
> xovi before and after a reboot, and 1.0.0 installed over 0.1.0 without restarting the interface. Not yet tested:
> other models, `repair` after a real OS update, and the retry that makes the root partition read-only again after
> a system file is written (an upgrade writes none).

rmTripletap is an independent project. It is not affiliated with, endorsed by or sponsored by reMarkable AS.
reMarkable is their name and only says which tablets the tool works with. Changing a reMarkable's system is at your
own risk.

## How it was built

The code, the tests and this documentation are made with Claude (Anthropic's AI), written from the documented
behaviour of [rmitchellscott/xovi-tripletap](https://github.com/rmitchellscott/xovi-tripletap): same folder, service
name and config keys, so it replaces the original in place. CI tests each change on Ubuntu, among others on mounts
shaped like the tablet's and with an install over the earlier release. Version 1.0.0 was tried on the maintainer's
own reMarkable before its release.

## Features

- **One binary.** Static, for `aarch64` (Paper Pro family) and `armv7` (reMarkable 1 and 2), with its systemd
  service. The original's config keys still work.
- **Never restarts the interface itself.** Installing, upgrading and repairing restart only its own service.
- **Safe for the tablet.** The tablet reboots itself when the interface starts too often. A sequence works again
  five minutes after the last action ended, and is refused when the interface already started three times in ten
  minutes. A command it runs is stopped after two minutes.
- **Waits for a quiet screen.** On OS 3.28 and later it waits for the interface to finish drawing before it
  restarts it.
- **Keeps your mods.** On the Paper Pro, where `/` is read-only, it writes its service from a private view without
  unmounting `/etc`, so xovi's own files stay in place.
- **Survives OS updates.** `status` says `repair=needed` after an update; `repair` writes the service back from
  `/home`.

## Quick start

Download `xovi-tripletap-<version>-aarch64` (Paper Pro family) or `-armv7` (reMarkable 1 and 2) and `SHA256SUMS`
from the [latest release](https://github.com/MaymiPR/rmTripletap/releases/latest). On your computer:

```sh
sha256sum -c --ignore-missing SHA256SUMS
gh attestation verify xovi-tripletap-<version>-aarch64 --repo MaymiPR/rmTripletap   # optional
scp xovi-tripletap-<version>-aarch64 root@<tablet>:/tmp/xovi-tripletap
```

On the tablet, as root:

```sh
/tmp/xovi-tripletap install --dry-run   # what would change; writes nothing
/tmp/xovi-tripletap install
/home/root/xovi-tripletap/xovi-tripletap status
```

Then press the power button three times within two seconds of each other.

## Usage

| Command | Does |
|---|---|
| `install` | Installs or upgrades the binary, its config and its service, and starts the service. |
| `repair` | Writes the service again after an OS update. |
| `status` | One line: the version, and whether the service is in place, enabled and running. |
| `uninstall` | Stops and removes the service and deletes `/home/root/xovi-tripletap`. |
| `run` | Watches the power button (what the service runs). |
| `version` | Prints the version. |

`--dry-run` with `install`, `repair` or `uninstall` says what would change and changes nothing. An upgrade keeps your
config and restarts only the service (the picture at the top). Three presses then show in the service's log:

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/trigger-dark.svg">
    <img src="docs/screenshots/trigger.svg" width="100%"
      alt="The service's log on a Paper Pro Move: watching event0, a button sequence, the interface idle, xovi starts">
  </picture>
</p>

After every OS update, run `status`; if it says `repair=needed` (and exits 3), run `repair`. The last line of each
command and the status line are stable `key=value` lines for scripts ([the interface](docs/INTERFACE.md)). The service's
log is in `journalctl -u xovi-tripletap`.

## Configuration

`/home/root/xovi-tripletap/config` (`config.default` beside it holds the defaults). After a change, run
`systemctl restart xovi-tripletap`.

| Key | Default | Means |
|---|---|---|
| `TRIGGER_ACTION` | `"start"` | `start` starts xovi; `toggle` stops xovi when it runs, else starts it. |
| `TIME_THRESHOLD` | `2` | The longest gap between two presses of one sequence, in seconds (`1.5` works too). |
| `REQUIRED_PRESSES` | `3` | How many presses make a sequence. |
| `PRE_START_COMMANDS` | `()` | Shell commands run before xovi starts, in order, for example `("/home/root/before.sh")`. |
| `POST_START_COMMANDS` | `()` | Shell commands run after xovi starts. |
| `INPUT_DEVICE` | `""` | The power button's device; empty means `event1` on a reMarkable 1, else `event0`. |

The commands run as root. Keep `config` owned by root.

## Documentation

| Document | For |
|---|---|
| [docs/HOW-IT-WORKS.md](docs/HOW-IT-WORKS.md) | Every file it writes, OS updates, going back to the original |
| [docs/INTERFACE.md](docs/INTERFACE.md) | The lines and exit codes scripts can rely on |
| [CHANGELOG.md](CHANGELOG.md) | Changes per version |
| [CLAUDE.md](CLAUDE.md) | The design, and what is proven where |

## Building from source

Rust stable. `scripts/check.sh` runs the lint, clippy and the unit tests; `scripts/build.sh` makes the static
binaries with `SHA256SUMS` (CI runs it, with Ubuntu's cross compilers).

## Contributing

Found a bug? Open an [issue](https://github.com/MaymiPR/rmTripletap/issues) with the version, your tablet's
model and software, and the output of `status`. To change the code, read [CONTRIBUTING.md](CONTRIBUTING.md).

## Security

**What it does.** It runs as root and reads the power button. A sequence runs xovi's start script, which restarts the
tablet's interface, and the commands named in `config`.

**What it does not.** Those commands run as root: whoever can write `config` can run anything on the tablet. Only
root may write it, as the installer leaves it.

**What you do.** Check each download against `SHA256SUMS` (and its attestation), keep `config` owned by root, and run
`status` after every OS update.

A way to make it write outside the files it names, or run something an attacker chose, is a security bug: please
report it privately, as [SECURITY.md](SECURITY.md) describes, not in a public issue.

## License

rmTripletap is free software under the [GNU Affero General Public License v3](LICENSE). The idea and the
behaviour come from [rmitchellscott/xovi-tripletap](https://github.com/rmitchellscott/xovi-tripletap) (GPL-3.0); this
is an independent implementation, and none of its script text is carried over.
