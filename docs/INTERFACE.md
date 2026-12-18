# The stable interface

From version 1.0.0 on, what scripts may rely on: the commands and flags, the last line of each command that changes
the tablet, the status line, the exit codes, and the files and config keys. A change to any of them is a new major
version; a new field is not.

## Commands and flags

```text
xovi-tripletap install [--dry-run]
xovi-tripletap repair [--dry-run]
xovi-tripletap uninstall [--dry-run]
xovi-tripletap status | run | version | help
```

`-n` is the same as `--dry-run`; `--version` and `-V` are the same as `version`. `run` is what the service runs.

## Lines for scripts

Each is one line on standard output: the tool's name, one word, then `key=value` fields separated by single spaces.
Values hold no spaces. A later version may add fields at the end: read the keys you know and ignore the others.

The last line of `install`, `repair` and `uninstall`:

```text
xovi-tripletap <installed|repaired|uninstalled> restart=no [dry-run=yes]
```

| Field | Values |
|---|---|
| `restart` | Always `no`: this tool never restarts the interface. The field matches rmfakecloud-proxy's line. |
| `dry-run` | `yes` when `--dry-run` was given and nothing was changed; absent otherwise. |

The line of `status`:

```text
xovi-tripletap status version=<v> installed=<yes|no> unit=<yes|no|until-restart|after-restart> enabled=<yes|no> active=<yes|no> repair=<needed|no>
```

| Field | Values |
|---|---|
| `version` | This binary's version, without a `v`. |
| `installed` | `yes` when the binary is in `/home/root/xovi-tripletap`. |
| `unit` | The service file and its link: `yes` in place, `no` missing, `until-restart` only in the running system, `after-restart` only in the lasting copy. |
| `enabled`, `active` | What systemd says of `xovi-tripletap.service`. |
| `repair` | `needed` when the binary is there and the service is not in full; `repair` fixes it. |

## Exit codes

| Code | Means |
|---|---|
| 0 | Done (for `status`: no repair needed). |
| 1 | Failed; the reason is on standard error. The last line above is then not printed. |
| 2 | The command line was not understood; the usage is on standard error. |
| 3 | `status` only: `repair=needed`. |

## Files and config

`/home/root/xovi-tripletap/` holds `xovi-tripletap`, `config`, `config.default` and `version.txt` (the bare version,
for example `1.0.0`). The config keys are `TRIGGER_ACTION`, `TIME_THRESHOLD`, `REQUIRED_PRESSES`,
`PRE_START_COMMANDS`, `POST_START_COMMANDS` and `INPUT_DEVICE`, as in the README.
