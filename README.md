# xovi-tripletap-rs

Press the power button three times to start xovi again on a reMarkable tablet. One small static Rust binary with its
systemd service, for the Paper Pro family and reMarkable 1 and 2. Installs without restarting the interface and
repairs after an OS update. A Rust rewrite of rmitchellscott/xovi-tripletap.

> **Status: tested on a Paper Pro Move (OS 3.29.1), 2026-12-18.** Installed over the original; the triple press
> started xovi before and after a reboot. Not yet tested: other models, and `repair` after an OS update. The design
> is in [CLAUDE.md](CLAUDE.md).

## What it does

A service watches the power button. Three presses within two seconds of each other run `/home/root/xovi/start`,
which restarts the tablet's interface with the [xovi](https://github.com/asivery/xovi) mods loaded: the way back after
an update or a crash left the interface without them.

The sequence works again five minutes after the last action finished, and not at all when the interface already
started three times in the last ten minutes: each action restarts the interface, and the tablet reboots itself when
the interface starts too often. The service reads those starts from the system journal. A command it runs (xovi's
start, or one of your own from the config) is stopped after two minutes.

## Install

Releases carry `xovi-tripletap-<version>-aarch64` (Paper Pro family) and `xovi-tripletap-<version>-armv7`
(reMarkable 1 and 2), with `SHA256SUMS`. Check the download (its checksum, and that this repository's release
workflow built it), copy it to the tablet, and install it there as root:

```sh
sha256sum -c --ignore-missing SHA256SUMS
# optional, with the GitHub CLI: shows that this repository's release workflow built the file
gh attestation verify xovi-tripletap-<version>-aarch64 --repo MaymiPR/xovi-tripletap-rs
scp xovi-tripletap-<version>-aarch64 root@<tablet>:/tmp/xovi-tripletap
/tmp/xovi-tripletap install --dry-run   # on the tablet: what would change
/tmp/xovi-tripletap install
```

`status` prints one line of what is in place, `repair` puts the service back after an OS update, and `uninstall`
removes it. The settings are in `/home/root/xovi-tripletap/config` (`TRIGGER_ACTION`, `TIME_THRESHOLD`,
`REQUIRED_PRESSES`, `PRE_START_COMMANDS`, `POST_START_COMMANDS`, and optionally `INPUT_DEVICE`).

## What it changes on the tablet

- `/home/root/xovi-tripletap/`: the binary, `version.txt`, and `config` and `config.default` when they are missing.
- `/etc/systemd/system/xovi-tripletap.service` and its link in `multi-user.target.wants`, written so they survive a
  reboot. On the Paper Pro family, where `/` is read-only and `/etc` is an overlay, they are written into the root
  partition's own `/etc` from a private mount namespace, without unmounting `/etc` (xovi's mounts stay) and without
  making `/` writable for anything else.
- Its own service restarts; the interface does not.

An OS update installs a new root partition without these files: `status` then says `repair=needed`, and `repair`
writes them again from `/home`.

## Going back to the original

If the original was installed, its files in the same folder are left alone, so its own `enable.sh` puts its service
back. Do not use `uninstall` for that: it deletes the whole `/home/root/xovi-tripletap` folder.

## Security

**What it does.** It runs as root and reads the power button. The configured number of presses runs xovi's start
script, which restarts the tablet's interface, and the commands named in `config`.

**What it does not.** Those commands run as root: whoever can write `config` can run anything on the tablet. Only
root may write it, as the installer leaves it.

**What you do.** Check each download against `SHA256SUMS`, keep `config` owned by root, and run `status` after every
OS update.

A way to make it write outside the files it names, or run something an attacker chose, is a security bug: please
report it privately, as [SECURITY.md](SECURITY.md) describes, not in a public issue.

## Credits

The idea and the behaviour come from [rmitchellscott/xovi-tripletap](https://github.com/rmitchellscott/xovi-tripletap)
(GPL-3.0). This is an independent implementation in Rust, written from that project's documented behaviour; none of
its script text is carried over. Its install directory, service name and config keys are kept so this tool can
replace it in place.

## Licence

[AGPL-3.0](LICENSE).
