//! MCHOSE X9 headset on its 2.4 GHz dongle (3837:6045), the V9 Turbo+ (3837:600A) and the
//! V9 Turbo (3837:600D), which answer the same read: `55 65 64 02` (100 %), matching M HUB, on
//! its owner's hardware in HaloBattery (MIT, github.com/HeyOkay/HaloBattery) issue #193 / pull
//! request #215. The V9 Turbo (3837:600D) was additionally checked on hardware: it reported 60 %,
//! the same level M HUB showed for the headset.
//!
//! Protocol as documented by HeadsetControl (GPL-3.0, github.com/Sapd/HeadsetControl,
//! lib/devices/mchose_x9.hpp: from a USB capture of M HUB, checked against its percentage); implemented
//! here from those facts. Vendor collection FF90:0001, report 55, 64 bytes each way:
//!
//!   request  55 65 01 00 ...
//!   reply    55 65 LL SS ...     LL = level in percent; SS = 02 on battery, 03 charging, 04 full
//!
//! The charging and full states are those of the same exchange on the ATK N9 V2 (atk_n9v2.rs); an X9
//! sent `55 65 64 03` in the recording in issue #147. Other values (1A = headset off) are refused.
//! Only this read is sent.
//!
//! The V9 Turbo+'s dongle says `55 65 00 1A` once, at the moment the headset goes off, and its level when
//! it comes back (captured by its owner, #1305), while it leaves our reads unanswered. So a small thread
//! keeps a second, read-only handle open and notes both.
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::device::{DeviceKind, DeviceStatus, PollContext};
use crate::hid::{HidColl, HidDev};

const VID: u16 = 0x3837;
const MODELS: [(u16, &str, &str); 4] = [
    (0x6009, "mchose:v9turbo6009", "MCHOSE V9 Turbo Headset"),
    (0x6045, "mchose:x9", "MCHOSE X9"),
    (0x600A, "mchose:v9turbo", "MCHOSE V9 Turbo+"),
    (0x600D, "mchose:v9turbo600d", "MCHOSE V9 Turbo"),
];
const REQUEST: [u8; 3] = [0x55, 0x65, 0x01];
const ON_BATTERY: u8 = 0x02;
const CHARGING: u8 = 0x03;
const FULL: u8 = 0x04;
const REPLY_MS: u64 = 1500;
/// The V9 Turbo+'s dongle takes no request for minutes while the headset plays (#1305), so its silence
/// is never "off": a headset that is off says so (state 1A), and the dongle goes with its receiver.
const SILENT_PID: u16 = 0x600A;
const OFF: u8 = 0x1A;
/// What the V9 Turbo+ said last (None = off), and when; None before its first answer.
static LAST: Mutex<Said> = Mutex::new(None);
type Said = Option<Option<((i32, bool, bool), u64)>>;

/// A connected status without a level from this device means "no answer yet": the saved level is shown.
pub fn shows_saved_level(vid: u16, pid: u16) -> bool {
    (vid, pid) == (VID, SILENT_PID)
}

/// The collection the listener reads, and when a poll last saw it. Its thread ends after STALE without one.
static LISTENED: Mutex<Option<(String, Instant)>> = Mutex::new(None);
const STALE: Duration = Duration::from_secs(4 * 3600);

/// A level or "off" in a report; None for anything else.
fn said(r: &[u8]) -> Option<Option<(i32, bool, bool)>> {
    if parse_off(r) { Some(None) } else { parse(r).map(Some) }
}

fn note(answer: Option<Option<(i32, bool, bool)>>) -> Said {
    settle(&mut LAST.lock().unwrap_or_else(|e| e.into_inner()), answer, crate::history::now_secs())
}

fn listen(c: HidColl) {
    const READ_MS: u32 = 30_000;
    let wanted = || LISTENED.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|(path, seen)| *path == c.path && seen.elapsed() < STALE);
    if let Some(d) = HidDev::open_read_only(&c) {
        let mut fails = 0;
        while fails < 10 && wanted() {
            let started = Instant::now();
            let report = d.read(READ_MS);
            // A timeout takes the whole READ_MS; a read that fails at once means a dead handle.
            if report.is_none() && started.elapsed() < Duration::from_millis(u64::from(READ_MS) / 2) {
                fails += 1;
                crate::util::sleep_ms(500);
            } else {
                fails = 0;
            }
            if let Some(answer) = report.and_then(|r| said(&r)) {
                note(Some(answer));
            }
        }
    }
    let mut listened = LISTENED.lock().unwrap_or_else(|e| e.into_inner());
    if listened.as_ref().is_some_and(|(path, _)| *path == c.path) {
        *listened = None;
    }
}

/// Starts the listener when there is none for this collection.
fn keep_listening(c: &HidColl) {
    let mut listened = LISTENED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((path, seen)) = listened.as_mut().filter(|(_, seen)| seen.elapsed() < STALE)
        && *path == c.path
    {
        *seen = Instant::now();
        return;
    }
    let own = c.clone();
    let started = std::thread::Builder::new().name("mchose listener".into()).stack_size(64 * 1024).spawn(move || listen(own)).is_ok();
    *listened = started.then(|| (c.path.clone(), Instant::now()));
}

fn parse_off(r: &[u8]) -> bool {
    r.len() >= 4 && r[..2] == REQUEST[..2] && r[3] == OFF
}

/// What is known after `answer` (None = silence, Some(None) = off).
fn settle(last: &mut Said, answer: Option<Option<(i32, bool, bool)>>, now: u64) -> Said {
    if let Some(level) = answer {
        *last = Some(level.map(|l| (l, now)));
    }
    *last
}

/// (level, charging, full) from a reply (report id included).
pub fn parse(r: &[u8]) -> Option<(i32, bool, bool)> {
    let ok = r.len() >= 4 && r[..2] == REQUEST[..2] && matches!(r[3], ON_BATTERY | CHARGING | FULL) && r[2] <= 100;
    ok.then(|| (r[2] as i32, r[3] == CHARGING, r[3] == FULL))
}

pub fn poll(ctx: &mut PollContext) {
    for (pid, key, name) in MODELS {
        poll_model(ctx, pid, key, name);
    }
}

fn poll_model(ctx: &mut PollContext, pid: u16, key: &str, name: &str) {
    if ctx.is_claimed(VID, pid) {
        return;
    }
    let colls = ctx.find(VID, pid, |c| c.page() == 0xFF90 && c.usage() == 0x0001 && c.in_len() == 64 && c.out_len() == 64);
    if colls.is_empty() {
        return;
    }
    let base = DeviceStatus {
        key: key.into(),
        name: name.into(),
        kind: DeviceKind::Headset,
        via: "2.4 GHz dongle".into(),
        hw: Some((VID, pid)),
        grace_sec: 600,
        ..Default::default()
    };
    if pid == SILENT_PID {
        keep_listening(&colls[0]);
        let s = match note(colls.iter().find_map(|c| HidDev::open(c)?.ask(&REQUEST, REPLY_MS, said))) {
            Some(Some(((percent, charging, full), at))) => DeviceStatus { percent, charging, full, measured_at: Some(at), ..base },
            Some(None) => DeviceStatus { connected: false, ..base },
            None => base,
        };
        ctx.add(s, VID, pid);
        return;
    }
    let s = match colls.iter().find_map(|c| HidDev::open(c)?.ask(&REQUEST, REPLY_MS, parse)) {
        Some((percent, charging, full)) => DeviceStatus { percent, charging, full, ..base },
        None => DeviceStatus { connected: false, ..base },
    };
    ctx.add(s, VID, pid);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_silent_v9_turbo_keeps_its_level_until_it_says_off() {
        let level = (80, false, false);
        let mut last = None;
        assert_eq!(settle(&mut last, None, 5), None);
        assert_eq!(settle(&mut last, Some(Some(level)), 10), Some(Some((level, 10))));
        assert_eq!(settle(&mut last, None, 100_000), Some(Some((level, 10))));
        assert!(parse_off(&[0x55, 0x65, 0x00, 0x1A]) && !parse_off(&[0x55, 0x65, 0x64, 0x02]));
        assert_eq!(settle(&mut last, Some(None), 100_001), Some(None));
        assert_eq!(settle(&mut last, None, 100_002), Some(None));
    }

    #[test]
    fn frames_the_v9_turbo_sends_by_itself() {
        // #1305: switched off, then on again (first another status frame, then the level).
        let mut last = Some(Some(((100, false, false), 1)));
        for (frame, expected) in
            [([0x55, 0x65, 0x00, 0x1A], Some(None)), ([0x55, 0x11, 0x02, 0x00], Some(None)), ([0x55, 0x65, 0x64, 0x02], Some(Some(((100, false, false), 9))))]
        {
            assert_eq!(settle(&mut last, said(&frame), 9), expected);
        }
    }

    #[test]
    fn replies() {
        assert_eq!(parse(&[0x55, 0x65, 76, 0x02, 0]), Some((76, false, false)));
        assert_eq!(parse(&[0x55, 0x65, 100, 0x03, 0]), Some((100, true, false))); // issue #147
        assert_eq!(parse(&[0x55, 0x65, 100, 0x04, 0]), Some((100, false, true)));
        assert_eq!(parse(&[0x55, 0x65, 0, 0x1A, 0]), None); // off
        assert_eq!(parse(&[0x55, 0x65, 1, 0x00, 0]), None); // the request, or another field
        assert_eq!(parse(&[0x55, 0x65, 101, 0x02, 0]), None);
        assert_eq!(parse(&[0x55, 0x66, 76, 0x02, 0]), None);
    }
}
