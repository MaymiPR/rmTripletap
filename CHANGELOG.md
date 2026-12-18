# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Tags are v and the version, for example `v1.2.3`.

## [Unreleased]

## [1.0.0] - 2026-12-18

### Added

- `xovi-tripletap run`: watches the power button and starts xovi (or toggles it) after the configured number of
  presses, waiting first for the interface to be idle on OS 3.28 and later. Reads the original project's config keys.
- `install`, `repair`, `uninstall` (each with `--dry-run`) and `status`: the service is installed lastingly without
  unmounting `/etc` and without restarting the interface.
- A button sequence triggers only five minutes after the last action finished, and is refused when the interface
  started three times in the last ten minutes (read from the journal); each command it runs is stopped after two
  minutes, and the service stops restarting after five failed starts in ten minutes.
- The lasting writes reach the root partition's own `/etc` from a private view, and the partition is made read-only
  again afterwards even when the kernel first refuses it as busy.
- The last line of each command and the status line are stable `key=value` lines for scripts, and `status` exits 3
  when a repair is needed ([docs/INTERFACE.md](docs/INTERFACE.md)).
- Static binaries for the Paper Pro family (`aarch64`) and reMarkable 1 and 2 (`armv7`), with `SHA256SUMS`.
- Release files carry a build provenance attestation, so `gh attestation verify` shows that this repository's
  release workflow built them.

### Known limits

- Tested on a Paper Pro Move (OS 3.29.1): installed over the original, the triple press before and after a reboot,
  and 1.0.0 installed over 0.1.0. Not yet tested: other models, `repair` after a real OS update, and the retry that
  makes the root partition read-only again on a tablet (CI covers it on mounts shaped like the tablet's).
- `version.txt` holds the bare version (`1.0.0`), where the original wrote `v1.1.1`.
