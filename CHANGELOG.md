# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Tags are bare versions, for example `1.2.3`.

## [Unreleased]

### Added

- `xovi-tripletap run`: watches the power button and starts xovi (or toggles it) after the configured number of
  presses, waiting first for the interface to be idle on OS 3.28 and later. Reads the original project's config keys.
- `install`, `repair`, `uninstall` (each with `--dry-run`) and `status`: the service is installed lastingly without
  unmounting `/etc` and without restarting the interface.
