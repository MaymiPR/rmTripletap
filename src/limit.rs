//! Running a command with a time limit: the button's action, xovi's start and stop, and the configured commands
//! before and after. A command still running at the limit is stopped with everything it started.

use std::os::unix::process::CommandExt;
use std::process::{Command, ExitStatus};
use std::time::{Duration, Instant};

/// How long one command may run.
pub const COMMAND_LIMIT: Duration = Duration::from_secs(120);

/// Runs `cmd` in a process group of its own and waits for it at most `limit`; past that the whole group is killed.
pub fn run(cmd: &mut Command, limit: Duration) -> Result<ExitStatus, String> {
    let mut child = cmd.process_group(0).spawn().map_err(|e| e.to_string())?;
    let start = Instant::now();
    loop {
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            return Ok(st);
        }
        if start.elapsed() >= limit {
            let group = child.id() as libc::pid_t;
            // SAFETY: a plain system call; the group is the one this child leads
            unsafe {
                libc::kill(-group, libc::SIGKILL);
            }
            let _ = child.wait();
            return Err(format!("stopped after {} s", limit.as_secs_f32()));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_past_its_limit_is_stopped_with_what_it_started() {
        let start = Instant::now();
        let mark = std::env::temp_dir().join(format!("limit-test-{}", std::process::id()));
        let _ = std::fs::remove_file(&mark);
        let script = format!("(sleep 2; touch {}) & sleep 30", mark.display());
        let e = run(
            Command::new("/bin/sh").args(["-c", &script]),
            Duration::from_millis(300),
        )
        .unwrap_err();
        assert!(e.starts_with("stopped after"), "{e}");
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "{:?}",
            start.elapsed()
        );
        std::thread::sleep(Duration::from_secs(3));
        assert!(!mark.exists(), "a process the command started outlived it");
    }

    #[test]
    fn a_command_within_its_limit_gives_its_status() {
        let st = run(
            Command::new("/bin/sh").args(["-c", "exit 3"]),
            Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(st.code(), Some(3));
    }
}
