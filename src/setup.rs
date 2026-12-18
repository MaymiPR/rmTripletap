//! Installing, repairing and removing the service, and the service itself.

use crate::persist::Op;

/// Where everything lives on the tablet. The directory, the unit's name and `version.txt` are the original project's,
/// so this tool replaces it in place and a tool that looks for it finds this one.
pub const DIR: &str = "/home/root/xovi-tripletap";
pub const BIN: &str = "/home/root/xovi-tripletap/xovi-tripletap";
pub const CONFIG: &str = "/home/root/xovi-tripletap/config";
pub const CONFIG_DEFAULT: &str = "/home/root/xovi-tripletap/config.default";
pub const VERSION_FILE: &str = "/home/root/xovi-tripletap/version.txt";
pub const UNIT_NAME: &str = "xovi-tripletap.service";
pub const UNIT: &str = "/etc/systemd/system/xovi-tripletap.service";
pub const WANTS: &str = "/etc/systemd/system/multi-user.target.wants/xovi-tripletap.service";
pub const XOVI_START: &str = "/home/root/xovi/start";
pub const XOVI_STOCK: &str = "/home/root/xovi/stock";

/// The service. `RequiresMountsFor` waits for the home partition, which holds the binary; after five failed starts
/// in ten minutes (a missing input device, say) systemd stops trying until the next boot or `systemctl restart`.
pub const UNIT_TEXT: &str = "\
[Unit]
Description=Start xovi with a triple press of the power button (xovi-tripletap-rs)
RequiresMountsFor=/home/root
StartLimitIntervalSec=600
StartLimitBurst=5

[Service]
Type=simple
ExecStart=/home/root/xovi-tripletap/xovi-tripletap run
Restart=always
RestartSec=10

[Install]
WantedBy=multi-user.target
";

/// The system files the service needs: its unit and the link that enables it.
pub fn installed_ops() -> Vec<Op<'static>> {
    vec![
        Op::Put {
            path: UNIT,
            data: UNIT_TEXT.as_bytes().to_vec(),
            mode: 0o644,
        },
        Op::Link {
            path: WANTS,
            target: UNIT,
        },
    ]
}

/// The same files gone.
pub fn removed_ops() -> Vec<Op<'static>> {
    vec![Op::Remove { path: WANTS }, Op::Remove { path: UNIT }]
}

/// The status line from what was found.
pub fn status_line(
    installed: bool,
    lasting: bool,
    running: bool,
    enabled: bool,
    active: bool,
) -> String {
    let yn = |b: bool| if b { "yes" } else { "no" };
    let unit = match (lasting, running) {
        (true, true) => "yes",
        (false, true) => "until-restart",
        (true, false) => "after-restart",
        (false, false) => "no",
    };
    let repair = repair_needed(installed, lasting, running);
    format!(
        "{TOOL} status version={} installed={} unit={unit} enabled={} active={} repair={}",
        env!("CARGO_PKG_VERSION"),
        yn(installed),
        yn(enabled),
        yn(active),
        if repair { "needed" } else { "no" }
    )
}

/// The name every line for scripts starts with: the binary's.
pub const TOOL: &str = "xovi-tripletap";

/// The last line of `install`, `repair` and `uninstall`, for scripts: the tool, what it did (past tense), then
/// `key=value` fields; a later version may add fields, so a reader ignores keys it does not know. This tool never
/// restarts the interface, so `restart` is always `no` (the same field as rmfakecloud-proxy's).
pub fn result_line(verb: &str, dry: bool) -> String {
    format!(
        "{TOOL} {verb} restart=no{}",
        if dry { " dry-run=yes" } else { "" }
    )
}

/// Whether `status` asks for a repair (and exits 3): the binary is there and the service is not, in full.
pub fn repair_needed(installed: bool, lasting: bool, running: bool) -> bool {
    installed && !(lasting && running)
}

#[cfg(target_os = "linux")]
pub use linux::{install, run, status, uninstall};

#[cfg(not(target_os = "linux"))]
mod elsewhere {
    pub fn tablet_only() -> Result<(), String> {
        Err("this command runs on the tablet (Linux) only".into())
    }
    pub fn run() -> Result<(), String> {
        tablet_only()
    }
    pub fn install(_: bool, _: bool) -> Result<(), String> {
        tablet_only()
    }
    pub fn uninstall(_: bool) -> Result<(), String> {
        tablet_only()
    }
    pub fn status() -> Result<bool, String> {
        Err("this command runs on the tablet (Linux) only".into())
    }
}
#[cfg(not(target_os = "linux"))]
pub use elsewhere::{install, run, status, uninstall};

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use crate::config::{self, Action, Config};
    use crate::limit::{self, COMMAND_LIMIT};
    use crate::persist;
    use crate::watch::{
        self, Fed, Trigger, COOLDOWN_MS, EVENT_SIZE, START_LIMIT, START_WINDOW_S, UNIT_STARTED,
    };
    use std::fs;
    use std::io::Read;
    use std::path::Path;
    use std::process::Command;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    fn systemctl(args: &[&str]) -> Result<(), String> {
        let st = Command::new("systemctl")
            .args(args)
            .status()
            .map_err(|e| format!("systemctl: {e}"))?;
        if st.success() {
            Ok(())
        } else {
            Err(format!("systemctl {} failed ({st})", args.join(" ")))
        }
    }

    fn quiet(args: &[&str]) -> bool {
        Command::new("systemctl")
            .args(args)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn report(what: &str, dry: bool, out: &persist::Outcome) {
        let verb = if dry { "would change" } else { "changed" };
        for p in &out.lasting {
            println!("{what}: {verb} {p} (lasting)");
        }
        for p in &out.running {
            if !out.lasting.contains(p) {
                println!("{what}: {verb} {p} (until the next restart)");
            }
        }
        if !out.changed() {
            println!("{what}: the system files are already in place");
        }
    }

    /// Writes a file in the home partition through a temporary file, so a reader never sees half of it.
    fn write_home(path: &str, data: &[u8], mode: u32, dry: bool) -> Result<(), String> {
        let changed = persist::apply(
            Path::new("/"),
            &[persist::Op::Put {
                path,
                data: data.to_vec(),
                mode,
            }],
            !dry,
        )
        .map_err(|e| format!("{path}: {e}"))?;
        if !changed.is_empty() {
            println!("{}: {path}", if dry { "would write" } else { "wrote" });
        }
        Ok(())
    }

    pub fn install(dry: bool, repair: bool) -> Result<(), String> {
        if repair {
            if !Path::new(BIN).exists() {
                return Err(format!("{BIN} is not there: install first"));
            }
        } else {
            let me = std::env::current_exe().map_err(|e| format!("this binary: {e}"))?;
            let same = fs::canonicalize(&me).ok() == fs::canonicalize(BIN).ok();
            if !same {
                let data = fs::read(&me).map_err(|e| format!("{}: {e}", me.display()))?;
                write_home(BIN, &data, 0o755, dry)?;
            }
            // the original project's files stay as they are (its pinned config.default among them), so going back
            // to it is its own enable script; this tool reads the same config keys
            if !Path::new(CONFIG_DEFAULT).exists() {
                write_home(CONFIG_DEFAULT, config::DEFAULT.as_bytes(), 0o644, dry)?;
            }
            if !Path::new(CONFIG).exists() {
                write_home(CONFIG, config::DEFAULT.as_bytes(), 0o644, dry)?;
            }
            write_home(
                VERSION_FILE,
                format!("{}\n", env!("CARGO_PKG_VERSION")).as_bytes(),
                0o644,
                dry,
            )?;
        }
        let out = persist::change(&installed_ops(), !dry)
            .map_err(|e| format!("the system files: {e}"))?;
        report(if repair { "repair" } else { "install" }, dry, &out);
        let verb = if repair { "repaired" } else { "installed" };
        if dry {
            println!("would run: systemctl daemon-reload; systemctl restart {UNIT_NAME}");
            println!("{}", result_line(verb, true));
            return Ok(());
        }
        systemctl(&["daemon-reload"])?;
        systemctl(&["restart", UNIT_NAME])?;
        println!(
            "xovi-tripletap {} is running; the interface was not restarted",
            env!("CARGO_PKG_VERSION")
        );
        println!("{}", result_line(verb, false));
        Ok(())
    }

    pub fn uninstall(dry: bool) -> Result<(), String> {
        if dry {
            println!("would run: systemctl stop {UNIT_NAME}");
        } else {
            let _ = Command::new("systemctl").args(["stop", UNIT_NAME]).status();
        }
        let out =
            persist::change(&removed_ops(), !dry).map_err(|e| format!("the system files: {e}"))?;
        report("uninstall", dry, &out);
        if dry {
            println!("would run: systemctl daemon-reload");
            if Path::new(DIR).exists() {
                println!("would remove: {DIR}");
            }
            println!("{}", result_line("uninstalled", true));
            return Ok(());
        }
        systemctl(&["daemon-reload"])?;
        if Path::new(DIR).exists() {
            fs::remove_dir_all(DIR).map_err(|e| format!("{DIR}: {e}"))?;
            println!("removed: {DIR}");
        }
        println!("{}", result_line("uninstalled", false));
        Ok(())
    }

    /// Prints the status line; true when it says `repair=needed`.
    pub fn status() -> Result<bool, String> {
        let out = persist::change(&installed_ops(), false)
            .map_err(|e| format!("the system files: {e}"))?;
        let lasting = out.lasting.is_empty();
        let running = out.running.is_empty();
        let enabled = quiet(&["is-enabled", "--quiet", UNIT_NAME]);
        let active = quiet(&["is-active", "--quiet", UNIT_NAME]);
        let installed = Path::new(BIN).exists();
        println!(
            "{}",
            status_line(installed, lasting, running, enabled, active)
        );
        Ok(repair_needed(installed, lasting, running))
    }

    fn now_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    pub fn run() -> Result<(), String> {
        let cfg = match fs::read_to_string(CONFIG) {
            Ok(text) => {
                let (cfg, problems) = config::parse(&text);
                for p in problems {
                    println!("config: {p}; the default is used");
                }
                cfg
            }
            Err(_) => {
                println!("config: {CONFIG} is not there; the defaults are used");
                Config::default()
            }
        };
        let model = fs::read_to_string("/proc/device-tree/model").unwrap_or_default();
        let input = cfg
            .input
            .clone()
            .unwrap_or_else(|| watch::input_for(&model).to_string());
        let mut dev = fs::File::open(&input).map_err(|e| format!("{input}: {e}"))?;
        println!(
            "watching {input}: {} presses within {} ms of each other {}",
            cfg.presses,
            cfg.gap_ms,
            if cfg.action == Action::Toggle {
                "toggle xovi"
            } else {
                "start xovi"
            }
        );
        let mut trigger_on = Trigger::new(cfg.gap_ms, cfg.presses, COOLDOWN_MS);
        let mut ignore_before = 0u64;
        let mut buf = vec![0u8; EVENT_SIZE * 64];
        loop {
            let n = dev.read(&mut buf).map_err(|e| format!("{input}: {e}"))?;
            if n == 0 {
                return Err(format!("{input} closed"));
            }
            for chunk in buf[..n].chunks_exact(EVENT_SIZE) {
                let Some(e) = watch::parse_event(chunk) else {
                    continue;
                };
                // presses made while the last trigger ran are not the start of a new sequence
                if e.ms < ignore_before {
                    continue;
                }
                match trigger_on.feed(&e) {
                    Fed::Trigger => {
                        let recent = recent_starts();
                        if watch::start_refused(recent) {
                            println!(
                                "the button sequence: refused, the interface started {} times in the last {} s and \
                                 the tablet restarts itself at {START_LIMIT}; try again later",
                                recent.unwrap_or(0),
                                START_WINDOW_S
                            );
                        } else {
                            if recent.is_none() {
                                println!("the interface's recent starts could not be read; the cooldown alone applies");
                            }
                            trigger(&cfg);
                            trigger_on.done(now_ms());
                        }
                        ignore_before = now_ms();
                    }
                    Fed::TooSoon => {
                        println!(
                            "the button sequence within {} s of the last action's end: ignored",
                            COOLDOWN_MS / 1000
                        )
                    }
                    Fed::Nothing => {}
                }
            }
        }
    }

    /// The interface's starts in the last ten minutes, from the journal (read only): systemd logs each start of
    /// `xochitl.service` with the message id `UNIT_STARTED`.
    fn recent_starts() -> Option<usize> {
        let since = format!("--since=-{START_WINDOW_S}s");
        let id = format!("MESSAGE_ID={UNIT_STARTED}");
        let o = Command::new("journalctl")
            .args([
                "-q",
                "--no-pager",
                "-o",
                "short-unix",
                &since,
                &id,
                "UNIT=xochitl.service",
            ])
            .output()
            .ok()?;
        o.status
            .success()
            .then(|| watch::count_starts(&String::from_utf8_lossy(&o.stdout)))
    }

    fn sh(cmd: &str, what: &str) {
        println!("{what}: {cmd}");
        match limit::run(Command::new("/bin/sh").args(["-c", cmd]), COMMAND_LIMIT) {
            Ok(s) if s.success() => {}
            Ok(s) => println!("{what} failed ({s}); going on"),
            Err(e) => println!("{what}: {e}; going on"),
        }
    }

    fn xovi_running() -> bool {
        Command::new("systemctl")
            .args(["show", "xochitl.service", "--property=Environment"])
            .output()
            .map(|o| {
                String::from_utf8_lossy(&o.stdout).contains("LD_PRELOAD=/home/root/xovi/xovi.so")
            })
            .unwrap_or(false)
    }

    fn trigger(cfg: &Config) {
        println!("the button sequence: running the action");
        let version = watch::os_version(
            &fs::read_to_string("/usr/share/remarkable/update.conf").unwrap_or_default(),
            &fs::read_to_string("/etc/os-release").unwrap_or_default(),
        );
        if watch::waits_for_idle(version.as_deref()) {
            wait_for_idle(Duration::from_millis(300), Duration::from_secs(6));
        }
        if cfg.action == Action::Toggle && xovi_running() {
            println!("xovi runs: stopping it");
            sh(XOVI_STOCK, "stock");
            return;
        }
        for c in &cfg.pre_start {
            sh(c, "before start");
        }
        if !Path::new(XOVI_START).exists() {
            println!("{XOVI_START} is not there: is xovi installed?");
            return;
        }
        sh(XOVI_START, "start");
        for c in &cfg.post_start {
            sh(c, "after start");
        }
    }

    fn xochitl_pid() -> Option<u32> {
        fs::read_dir("/proc").ok()?.flatten().find_map(|d| {
            let pid: u32 = d.file_name().to_str()?.parse().ok()?;
            let comm = fs::read_to_string(d.path().join("comm")).ok()?;
            (comm.trim() == "xochitl").then_some(pid)
        })
    }

    /// The interface's CPU time and whether one of its threads runs.
    fn activity(pid: u32) -> Option<(u64, bool)> {
        let mut total = 0;
        let mut running = false;
        for t in fs::read_dir(format!("/proc/{pid}/task")).ok()?.flatten() {
            if let Some((ticks, r)) = fs::read_to_string(t.path().join("stat"))
                .ok()
                .and_then(|s| watch::thread_activity(&s))
            {
                total += ticks;
                running |= r;
            }
        }
        Some((total, running))
    }

    /// Waits until the interface used no CPU for `quiet`, or `limit` passed.
    fn wait_for_idle(quiet: Duration, limit: Duration) {
        let Some(pid) = xochitl_pid() else { return };
        let start = Instant::now();
        let mut last = activity(pid);
        let mut since = Instant::now();
        while start.elapsed() < limit {
            std::thread::sleep(Duration::from_millis(50));
            let now = activity(pid);
            if now.is_none() || now != last || now.map(|a| a.1).unwrap_or(false) {
                since = Instant::now();
            }
            last = now;
            if since.elapsed() >= quiet {
                println!(
                    "the interface is idle after {} ms",
                    start.elapsed().as_millis()
                );
                return;
            }
        }
        println!(
            "the interface is still busy after {} ms; going on",
            limit.as_millis()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unit_runs_the_installed_binary_and_is_enabled_by_its_link() {
        assert!(UNIT_TEXT.contains(&format!("ExecStart={BIN} run")));
        assert!(
            UNIT_TEXT.contains("WantedBy=multi-user.target")
                && WANTS.contains("multi-user.target.wants")
        );
        // the start limit belongs to [Unit], before [Service]
        let unit_part = UNIT_TEXT.split("[Service]").next().unwrap();
        assert!(
            unit_part.contains("StartLimitIntervalSec=600")
                && unit_part.contains("StartLimitBurst=5")
        );
        let ops = installed_ops();
        assert_eq!(
            ops.iter().map(|o| o.path()).collect::<Vec<_>>(),
            [UNIT, WANTS]
        );
        assert_eq!(
            removed_ops().iter().map(|o| o.path()).collect::<Vec<_>>(),
            [WANTS, UNIT]
        );
        assert!(BIN.starts_with(DIR) && CONFIG.starts_with(DIR) && VERSION_FILE.starts_with(DIR));
    }

    #[test]
    fn every_line_for_scripts_is_the_tool_a_word_and_key_value_fields() {
        assert_eq!(
            result_line("installed", false),
            "xovi-tripletap installed restart=no"
        );
        assert_eq!(
            result_line("repaired", true),
            "xovi-tripletap repaired restart=no dry-run=yes"
        );
        for line in [
            result_line("uninstalled", true),
            status_line(true, true, false, true, true),
        ] {
            let mut words = line.split(' ');
            assert_eq!(words.next(), Some(TOOL));
            assert!(words.next().is_some_and(|w| !w.contains('=')));
            assert!(
                words.all(|w| w
                    .split_once('=')
                    .is_some_and(|(k, v)| !k.is_empty() && !v.is_empty())),
                "{line}"
            );
        }
    }

    #[test]
    fn the_status_line_says_when_a_repair_is_needed() {
        let ok = status_line(true, true, true, true, true);
        assert!(ok.starts_with("xovi-tripletap status version="), "{ok}");
        assert!(
            !repair_needed(true, true, true)
                && repair_needed(true, false, false)
                && !repair_needed(false, false, false)
        );
        assert!(
            ok.contains("installed=yes unit=yes enabled=yes active=yes repair=no"),
            "{ok}"
        );
        // after an OS update the home partition still has the binary, the system has no unit
        let after_update = status_line(true, false, false, false, false);
        assert!(after_update.contains("unit=no") && after_update.ends_with("repair=needed"));
        assert!(status_line(true, false, true, true, true).contains("unit=until-restart"));
        assert!(status_line(false, false, false, false, false).ends_with("repair=no"));
    }
}
