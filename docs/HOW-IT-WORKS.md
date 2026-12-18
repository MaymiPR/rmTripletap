# How xovi-tripletap-rs works

What the tool writes on the tablet, its limits on how often it acts, what happens after an OS update, and how to go
back to the original. The design and what is proven where are in [CLAUDE.md](../CLAUDE.md).

## What it changes on the tablet

- `/home/root/xovi-tripletap/`: the binary, `version.txt`, and `config` and `config.default` when they are missing.
- `/etc/systemd/system/xovi-tripletap.service` and its link in `multi-user.target.wants`, written so they survive a
  reboot. On the Paper Pro family, where `/` is read-only and `/etc` is an overlay, they are written into the root
  partition's own `/etc` from a private mount namespace, without unmounting `/etc` (xovi's mounts stay) and without
  making `/` writable for anything else. Every file is written whole: a temporary file, then a rename.
- Its own service restarts; the interface does not.

## How often it acts

Each action restarts the interface, and the tablet reboots itself when the interface starts too often (four starts in
ten minutes are allowed). So a sequence works again only five minutes after the last action ended, and is refused when
the system journal shows three starts of the interface in the last ten minutes; the log says which. A command it runs
(xovi's start, or one of your own from the config) is stopped after two minutes, together with what it started. The
service itself stops restarting after five failed starts in ten minutes.

## After an OS update

An OS update installs a new root partition without the service: `status` then says `repair=needed`, and `repair`
writes it again from `/home`. Until then the triple press does nothing.

## Going back to the original

If the original was installed, its files in the same folder are left alone, so its own `enable.sh` puts its service
back. Do not use `uninstall` for that: it deletes the whole `/home/root/xovi-tripletap` folder.
