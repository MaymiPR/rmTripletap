//! Reading the power button and counting its presses, and the checks around a trigger: the board's input device,
//! the OS version, and whether the interface has finished drawing.

/// The power button's key code (`KEY_POWER`) and the event type of keys (`EV_KEY`).
pub const KEY_POWER: u16 = 116;
pub const EV_KEY: u16 = 1;

/// One input event: its time in milliseconds since the epoch, its type, code and value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Event {
    pub ms: u64,
    pub kind: u16,
    pub code: u16,
    pub value: i32,
}

/// The size of the kernel's `struct input_event` for this build: a `timeval` of two longs, then two u16 and an i32.
pub const EVENT_SIZE: usize = 2 * std::mem::size_of::<usize>() + 8;

/// Reads one event from its bytes, as the kernel writes them for a program of this word size (little-endian).
pub fn parse_event(b: &[u8]) -> Option<Event> {
    parse_event_as(b, std::mem::size_of::<usize>())
}

fn parse_event_as(b: &[u8], long: usize) -> Option<Event> {
    if b.len() < 2 * long + 8 {
        return None;
    }
    let word = |at: usize| -> u64 {
        let mut v = [0u8; 8];
        v[..long].copy_from_slice(&b[at..at + long]);
        u64::from_le_bytes(v)
    };
    let sec = word(0);
    let usec = word(long);
    let at = 2 * long;
    Some(Event {
        ms: sec.saturating_mul(1000).saturating_add(usec / 1000),
        kind: u16::from_le_bytes([b[at], b[at + 1]]),
        code: u16::from_le_bytes([b[at + 2], b[at + 3]]),
        value: i32::from_le_bytes([b[at + 4], b[at + 5], b[at + 6], b[at + 7]]),
    })
}

/// Counts presses: a press within `gap_ms` of the one before adds to the sequence, a later one starts a new one, and
/// the press that completes a sequence triggers and starts over.
#[derive(Debug)]
pub struct Presses {
    gap_ms: u64,
    needed: u32,
    count: u32,
    last: Option<u64>,
}

impl Presses {
    pub fn new(gap_ms: u64, needed: u32) -> Self {
        Presses {
            gap_ms,
            needed,
            count: 0,
            last: None,
        }
    }

    /// Feeds one event; true when it completes a sequence. Only presses of the power button count (not releases or
    /// repeats); the event's own time is used, which keeps counting while the tablet sleeps between two presses.
    pub fn feed(&mut self, e: &Event) -> bool {
        if e.kind != EV_KEY || e.code != KEY_POWER || e.value != 1 {
            return false;
        }
        self.count = match self.last {
            Some(last) if e.ms >= last && e.ms - last <= self.gap_ms => self.count + 1,
            _ => 1,
        };
        self.last = Some(e.ms);
        if self.count >= self.needed {
            self.count = 0;
            self.last = None;
            return true;
        }
        false
    }
}

/// The least time from the end of one action to the next trigger. Each action restarts the interface, and the
/// tablet reboots itself on the fifth interface start within ten minutes, so triggers alone stay at two in that time.
pub const COOLDOWN_MS: u64 = 300_000;

/// The tablet's own limit: this many interface starts within [`START_WINDOW_S`] are allowed, the next reboots it.
pub const START_LIMIT: usize = 4;
pub const START_WINDOW_S: u64 = 600;

/// The journal's message id for "a unit was started" (`SD_MESSAGE_UNIT_STARTED`).
pub const UNIT_STARTED: &str = "39f53479d3a045ac8e11786248231fbf";

/// What a press did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fed {
    Nothing,
    /// A sequence is complete: run the action, then call [`Trigger::done`].
    Trigger,
    /// A sequence is complete within the cooldown after the last action: it is ignored.
    TooSoon,
}

/// Counts presses as [`Presses`] does, and lets a completed sequence trigger only `cooldown_ms` after the last
/// action ended.
#[derive(Debug)]
pub struct Trigger {
    presses: Presses,
    cooldown_ms: u64,
    last_end: Option<u64>,
}

impl Trigger {
    pub fn new(gap_ms: u64, needed: u32, cooldown_ms: u64) -> Self {
        Trigger {
            presses: Presses::new(gap_ms, needed),
            cooldown_ms,
            last_end: None,
        }
    }

    /// Feeds one event, by its own time. A clock set back since the last action does not hold the next one back.
    pub fn feed(&mut self, e: &Event) -> Fed {
        if !self.presses.feed(e) {
            return Fed::Nothing;
        }
        match self.last_end {
            Some(end) if e.ms >= end && e.ms - end < self.cooldown_ms => Fed::TooSoon,
            _ => Fed::Trigger,
        }
    }

    /// The action ended at `ms` (the same clock as the events'): the cooldown counts from here.
    pub fn done(&mut self, ms: u64) {
        self.last_end = Some(ms);
    }
}

/// The interface's starts in the journal's answer to
/// `journalctl -q -o short-unix --since=-600s MESSAGE_ID=<UNIT_STARTED> UNIT=xochitl.service`: one line each.
pub fn count_starts(journal: &str) -> usize {
    journal
        .lines()
        .filter(|l| {
            l.split_whitespace()
                .next()
                .is_some_and(|t| t.parse::<f64>().is_ok())
        })
        .count()
}

/// Whether one more interface start now would reach the tablet's limit; `None` when the journal could not be read.
pub fn start_refused(recent: Option<usize>) -> bool {
    recent.is_some_and(|n| n + 1 >= START_LIMIT)
}

/// The power button's device for a board (`/proc/device-tree/model`): the reMarkable 1 has it on event1.
pub fn input_for(model: &str) -> &'static str {
    if model.contains("reMarkable 1.0") {
        "/dev/input/event1"
    } else {
        "/dev/input/event0"
    }
}

/// The OS version from `/usr/share/remarkable/update.conf` (`RELEASE_VERSION=`) or `/etc/os-release`
/// (`IMG_VERSION=`).
pub fn os_version(update_conf: &str, os_release: &str) -> Option<String> {
    let find = |text: &str, key: &str| {
        text.lines().find_map(|l| {
            l.trim()
                .strip_prefix(key)
                .map(|v| v.trim_matches(|c| c == '"' || c == '\'').to_string())
        })
    };
    find(update_conf, "RELEASE_VERSION=")
        .or_else(|| find(os_release, "IMG_VERSION="))
        .filter(|v| !v.is_empty())
}

/// Whether dotted version `v` is at least `min`, comparing the digits of each part.
pub fn at_least(v: &str, min: &str) -> bool {
    let parts = |s: &str| -> Vec<u64> {
        s.split('.')
            .map(|p| {
                p.chars()
                    .filter(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse()
                    .unwrap_or(0)
            })
            .collect()
    };
    let (a, b) = (parts(v), parts(min));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (
            a.get(i).copied().unwrap_or(0),
            b.get(i).copied().unwrap_or(0),
        );
        if x != y {
            return x > y;
        }
    }
    true
}

/// From 3.28 on the interface can crash when it is stopped while it is drawing, so a trigger waits for it to be idle
/// first; an unknown version waits too.
pub fn waits_for_idle(version: Option<&str>) -> bool {
    version.map(|v| at_least(v, "3.28")).unwrap_or(true)
}

/// A thread's CPU time (user plus system ticks) and whether it is running, from its `stat` line.
pub fn thread_activity(stat: &str) -> Option<(u64, bool)> {
    // the name in parentheses can hold spaces; the fields after its closing parenthesis start with the state
    let rest = &stat[stat.rfind(')')? + 1..];
    let f: Vec<&str> = rest.split_whitespace().collect();
    let state = *f.first()?;
    let utime: u64 = f.get(11)?.parse().ok()?;
    let stime: u64 = f.get(12)?.parse().ok()?;
    Some((utime + stime, state == "R"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(ms: u64) -> Event {
        Event {
            ms,
            kind: EV_KEY,
            code: KEY_POWER,
            value: 1,
        }
    }

    fn sequence(t: &mut Trigger, at: u64) -> Fed {
        [
            t.feed(&press(at)),
            t.feed(&press(at + 300)),
            t.feed(&press(at + 600)),
        ][2]
    }

    #[test]
    fn the_cooldown_counts_from_the_end_of_the_action() {
        let mut t = Trigger::new(2000, 3, COOLDOWN_MS);
        assert_eq!(sequence(&mut t, 1_000_000), Fed::Trigger);
        // the action takes 90 s; until it ends nothing is recorded, then the cooldown starts
        let end = 1_000_600 + 90_000;
        t.done(end);
        let mut fired = Vec::new();
        for seq in 1..6u64 {
            fired.push(sequence(&mut t, end + seq * 10_000));
        }
        assert_eq!(fired, [Fed::TooSoon; 5]);
        // 300 s after the press but less than 300 s after the end: still too soon
        assert_eq!(sequence(&mut t, 1_000_000 + COOLDOWN_MS), Fed::TooSoon);
        assert_eq!(sequence(&mut t, end + COOLDOWN_MS), Fed::Trigger);
        // a clock set back does not hold the next trigger back
        t.done(end + COOLDOWN_MS + 600);
        assert_eq!(sequence(&mut t, 5), Fed::Trigger);
    }

    #[test]
    fn triggers_alone_stay_below_the_tablets_limit() {
        // pressing as soon as allowed, with actions that take no time: starts within any 600 s window
        let mut t = Trigger::new(2000, 3, COOLDOWN_MS);
        let mut starts = Vec::new();
        let mut at = 0u64;
        while at < 3_600_000 {
            if sequence(&mut t, at) == Fed::Trigger {
                starts.push(at + 600);
                t.done(at + 600);
            }
            at += 1_000;
        }
        let most = starts
            .iter()
            .map(|s| {
                starts
                    .iter()
                    .filter(|o| **o >= *s && **o < s + START_WINDOW_S * 1000)
                    .count()
            })
            .max();
        assert_eq!(most, Some(2));
        assert!(
            most.unwrap() < START_LIMIT - 1,
            "room for one other start in the same window"
        );
    }

    #[test]
    fn a_trigger_is_refused_when_its_start_would_reach_the_limit() {
        let journal = "1765000000.123456 host systemd[1]: Started xochitl.\n\
                       1765000100.5 host systemd[1]: Started xochitl.\n";
        assert_eq!(count_starts(journal), 2);
        assert_eq!(count_starts(""), 0);
        assert_eq!(count_starts("-- No entries --\n"), 0);
        assert!(!start_refused(Some(0)) && !start_refused(Some(2)));
        assert!(
            start_refused(Some(3)) && start_refused(Some(7)),
            "a fourth start in 600 s is refused"
        );
        assert!(
            !start_refused(None),
            "an unreadable journal leaves the cooldown as the only limit"
        );
    }

    #[test]
    fn three_presses_within_the_gap_trigger_once() {
        let mut p = Presses::new(2000, 3);
        assert!(!p.feed(&press(0)));
        assert!(
            !p.feed(&Event {
                value: 0,
                ..press(100)
            }),
            "a release does not count"
        );
        assert!(
            !p.feed(&Event {
                code: 115,
                ..press(200)
            }),
            "another key does not count"
        );
        assert!(!p.feed(&press(1500)));
        assert!(p.feed(&press(3400)));
        // the sequence starts over
        assert!(!p.feed(&press(3500)));
        assert!(!p.feed(&press(3600)));
        assert!(p.feed(&press(3700)));
    }

    #[test]
    fn a_gap_too_long_starts_a_new_sequence() {
        let mut p = Presses::new(2000, 3);
        assert!(!p.feed(&press(0)));
        assert!(!p.feed(&press(1000)));
        assert!(!p.feed(&press(3001)), "3001 is 2001 after the last press");
        assert!(!p.feed(&press(4000)));
        assert!(p.feed(&press(5000)));
        // a clock that goes back starts over too
        let mut q = Presses::new(2000, 2);
        assert!(!q.feed(&press(10_000)));
        assert!(!q.feed(&press(9_000)));
        assert!(q.feed(&press(9_500)));
    }

    #[test]
    fn reads_events_of_both_word_sizes() {
        // 64-bit: sec 5, usec 250000, EV_KEY, KEY_POWER, value 1
        let mut b = Vec::new();
        b.extend(5u64.to_le_bytes());
        b.extend(250_000u64.to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(116u16.to_le_bytes());
        b.extend(1i32.to_le_bytes());
        assert_eq!(
            parse_event_as(&b, 8),
            Some(Event {
                ms: 5250,
                kind: 1,
                code: 116,
                value: 1
            })
        );
        let mut s = Vec::new();
        s.extend(7u32.to_le_bytes());
        s.extend(1000u32.to_le_bytes());
        s.extend(1u16.to_le_bytes());
        s.extend(116u16.to_le_bytes());
        s.extend(0i32.to_le_bytes());
        assert_eq!(
            parse_event_as(&s, 4),
            Some(Event {
                ms: 7001,
                kind: 1,
                code: 116,
                value: 0
            })
        );
        assert_eq!(parse_event_as(&s[..15], 4), None);
        assert_eq!(
            EVENT_SIZE,
            if cfg!(target_pointer_width = "64") {
                24
            } else {
                16
            }
        );
    }

    #[test]
    fn boards_versions_and_threads() {
        assert_eq!(input_for("reMarkable 1.0\0"), "/dev/input/event1");
        assert_eq!(input_for("reMarkable Chiappa"), "/dev/input/event0");
        assert_eq!(
            os_version("[General]\nRELEASE_VERSION=3.29.1.0\n", ""),
            Some("3.29.1.0".into())
        );
        assert_eq!(
            os_version("", "ID=codex\nIMG_VERSION=\"3.27.0.4\"\n"),
            Some("3.27.0.4".into())
        );
        assert_eq!(os_version("", ""), None);
        assert!(
            waits_for_idle(Some("3.29.1.0"))
                && waits_for_idle(Some("3.28"))
                && waits_for_idle(None)
        );
        assert!(!waits_for_idle(Some("3.27.9")) && !waits_for_idle(Some("2.15")));
        assert!(
            at_least("10.0", "3.28") && !at_least("3.2", "3.28") && at_least("3.28.0.1", "3.28")
        );
        let stat = "1234 (QSGRender thread) S 1 1234 1234 0 -1 4194560 100 0 0 0 250 31 0 0 20 0 9 0 100 0 0";
        assert_eq!(thread_activity(stat), Some((281, false)));
        assert_eq!(
            thread_activity("9 (x) R 1 2 3 4 5 6 7 8 9 10 1 2"),
            Some((3, true))
        );
        assert_eq!(thread_activity("garbage"), None);
    }
}
