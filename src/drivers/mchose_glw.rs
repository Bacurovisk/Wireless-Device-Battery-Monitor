//! MCHOSE keyboards on the common 2.4 GHz receiver 3837:3033 (product string "MCHOSE <model> 2.4G":
//! G75 V2, G87 V2, K99 V3, and the K87S, which speaks another protocol and is not read).
//!
//! Protocol as documented by the original C++ BatteryHub (GPL-3.0, src/drivers/mchose_keyboard.cpp),
//! read off MCHOSE's own M HUB web driver ("Channel:Keyboard" GLW class: _simpleGetCommand /
//! getFuncConfig / parseBaseFuncConfigStruct) and confirmed there on a real G75 V2 receiver;
//! implemented here from those facts. "GLW" frames on the id-less 64-byte collection 0001:0000 (the
//! FF31:0074 collection answers the same frames):
//!
//!   request  55 CC 00 SS LL OO OO 00 ...   (64 bytes, no report id)
//!            SS = checksum = (LL + offset + payload) & FF; reads have no payload
//!   reply    AA CC 00 SS LL OO OO 00 | payload from byte 8
//!   05       "func config" read, offset 0, 56 bytes: payload[32] bits 0..6 = level %, bit 7 = charging
//!
//! Only this read is sent. A request wakes a sleeping keyboard (and on receivers such as the K99 V3
//! 3837:3033, waking it emits an InputHid wake event that turns the display back on, the same class
//! of issue as #954). While nobody has used the PC for USER_AWAY, a receiver that has already been
//! asked is left alone and its last reading is kept dimmed; while the user is at the PC, the
//! receiver is asked at most every ASK_EVERY, preferring the vendor collection FF31:0074 over the
//! generic desktop collection 0001:0000. A receiver that never answered (a K87S, or a dead link) is
//! not shown.
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::device::{DeviceKind, DeviceStatus, PollContext};
use crate::hid::{self, HidColl, HidDev};
use crate::util::{Deadline, sleep_ms};

const VID: u16 = 0x3837;
/// The common receiver and the Mix 87-III's (3837:300D: the original C++ BatteryHub 1.1.3, not tried
/// on hardware).
const MODELS: [(u16, &str); 2] = [(0x3033, "MCHOSE keyboard"), (0x300D, "MCHOSE Mix 87-III")];
const FLAG_REQUEST: u8 = 0x55;
const FLAG_REPLY: u8 = 0xAA;
pub const CMD_FUNC_CONFIG: u8 = 0x05;
const PAYLOAD: usize = 8;
const BATTERY: usize = 32;
const READ_SIZE: u8 = 56;
const ASK_EVERY: Duration = Duration::from_secs(10 * 60);
const USER_AWAY: Duration = Duration::from_secs(30);

fn is_vendor(page: u16, usage: u16) -> bool {
    page == 0xFF31 && usage == 0x0074
}

fn is_glw_collection(c: &HidColl) -> bool {
    c.in_len() == 65
        && c.out_len() == 65
        && (is_vendor(c.page(), c.usage()) || (c.page() == 0x0001 && c.usage() == 0x0000))
}

/// Prefer the vendor-defined collection (FF31:0074) over the generic desktop collection (0001:0000).
fn prefer_vendor(colls: &mut [HidColl]) {
    colls.sort_by_key(|c| u8::from(!is_vendor(c.page(), c.usage())));
}

/// Whether the receiver may be queried now.
///
/// The first read always runs (so startup and one-shot reads such as `batteryhub-json` work).
/// Thereafter, while nobody has used the PC for `USER_AWAY`, the receiver is left alone so a
/// sleeping keyboard is neither woken nor kept awake (#954).
fn should_ask(asked_elapsed: Option<Duration>, idle: Duration) -> bool {
    match asked_elapsed {
        None => true,
        Some(elapsed) => idle < USER_AWAY && elapsed >= ASK_EVERY,
    }
}

fn status_for(
    base: DeviceStatus,
    last: ((i32, bool), u64),
    silent: bool,
    just_answered: bool,
    idle: Duration,
) -> DeviceStatus {
    if silent {
        DeviceStatus { connected: false, ..base }
    } else {
        let ((percent, charging), measured_at) = last;
        DeviceStatus {
            percent,
            charging,
            asleep: !just_answered && idle >= USER_AWAY,
            measured_at: Some(measured_at),
            ..base
        }
    }
}

/// Read request (report id 0 first): `cmd`, `size` bytes at offset 0.
pub fn request(cmd: u8, size: u8) -> [u8; 9] {
    // checksum = size + offset (0) with no payload
    [0x00, FLAG_REQUEST, cmd, 0x00, size, size, 0x00, 0x00, 0x00]
}

/// (level %, charging) from a func-config reply (report id 0 stripped by the reader).
pub fn parse_func_config(r: &[u8]) -> Option<(i32, bool)> {
    if r.len() < PAYLOAD + BATTERY + 1 || r[0] != FLAG_REPLY || r[1] != CMD_FUNC_CONFIG || r[5] != 0 || r[6] != 0 {
        return None;
    }
    let size = r[4] as usize;
    if size < BATTERY + 1 || PAYLOAD + size > r.len() {
        return None;
    }
    let sum = r[4..8].iter().chain(&r[PAYLOAD..PAYLOAD + size]).fold(0u8, |a, &b| a.wrapping_add(b));
    if sum != r[3] {
        return None;
    }
    let b = r[PAYLOAD + BATTERY];
    let level = (b & 0x7F) as i32;
    (level <= 100).then_some((level, b & 0x80 != 0))
}

/// "MCHOSE G75 V2 2.4G" -> "MCHOSE G75 V2".
pub fn display_name(product: &str, fallback: &str) -> String {
    let n = product.trim().trim_end_matches(" 2.4G").trim();
    if n.is_empty() { fallback.into() } else { n.to_string() }
}

fn query(c: &HidColl) -> Option<(i32, bool)> {
    let d = HidDev::open(c)?;
    for attempt in 0..2 {
        if attempt > 0 {
            sleep_ms(150);
        }
        d.flush();
        if !d.write(&request(CMD_FUNC_CONFIG, READ_SIZE)) {
            continue;
        }
        let end = Deadline::in_ms(500);
        while !end.passed() {
            let Some(r) = d.read(end.left_ms()) else { break };
            if let Some(v) = parse_func_config(&r) {
                return Some(v);
            }
        }
    }
    None
}

struct State {
    asked: Option<Instant>,
    last: Option<((i32, bool), u64)>,
    silent: bool,
}

static STATE: Mutex<[State; 2]> = Mutex::new([
    State { asked: None, last: None, silent: false },
    State { asked: None, last: None, silent: false },
]);

pub fn poll(ctx: &mut PollContext) {
    for (at, (pid, fallback)) in MODELS.into_iter().enumerate() {
        poll_model(ctx, at, pid, fallback);
    }
}

fn poll_model(ctx: &mut PollContext, at: usize, pid: u16, fallback: &str) {
    if ctx.is_claimed(VID, pid) {
        return;
    }
    let mut colls = ctx.find(VID, pid, is_glw_collection);
    prefer_vendor(&mut colls);
    let Some(first) = colls.first() else { return };
    let idle = super::aula::idle();
    let mut states = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let st = &mut states[at];
    let ask = should_ask(st.asked.map(|t| t.elapsed()), idle);
    let mut fresh = None;
    if ask {
        st.asked = Some(Instant::now());
        fresh = colls.iter().find_map(query);
        if fresh.is_some() {
            st.last = fresh.map(|reading| (reading, crate::history::now_secs()));
            st.silent = false;
        } else {
            st.silent = true;
        }
    }
    let Some(last) = st.last else { return }; // never answered
    let silent = st.silent;
    drop(states);
    let base = DeviceStatus {
        key: format!("mchose:3837:{pid:04x}"),
        name: display_name(&hid::product_string(first), fallback),
        kind: DeviceKind::Keyboard,
        via: "2.4 GHz receiver".into(),
        hw: Some((VID, pid)),
        grace_sec: 1800,
        ..Default::default()
    };
    let s = status_for(base, last, silent, fresh.is_some(), idle);
    ctx.add(s, VID, pid);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(battery: u8) -> Vec<u8> {
        let mut r = vec![0u8; 64];
        r[..8].copy_from_slice(&[FLAG_REPLY, CMD_FUNC_CONFIG, 0x00, 0x00, READ_SIZE, 0x00, 0x00, 0x00]);
        r[PAYLOAD + 3] = 0x12; // some other func-config byte
        r[PAYLOAD + BATTERY] = battery;
        let sum = r[4..8].iter().chain(&r[PAYLOAD..PAYLOAD + READ_SIZE as usize]).fold(0u8, |a, &b| a.wrapping_add(b));
        r[3] = sum;
        r
    }

    #[test]
    fn request_frame() {
        assert_eq!(request(CMD_FUNC_CONFIG, 56), [0x00, 0x55, 0x05, 0x00, 56, 56, 0x00, 0x00, 0x00]);
    }

    #[test]
    fn replies() {
        assert_eq!(parse_func_config(&reply(85)), Some((85, false))); // the test G75 V2 on battery
        assert_eq!(parse_func_config(&reply(0x80 | 60)), Some((60, true)));
        let mut bad = reply(85);
        bad[3] ^= 1;
        assert_eq!(parse_func_config(&bad), None); // checksum
        let mut other = reply(85);
        other[1] = 0x01;
        assert_eq!(parse_func_config(&other), None);
        let mut req = reply(85);
        req[0] = FLAG_REQUEST; // our own request echoed
        assert_eq!(parse_func_config(&req), None);
        assert_eq!(parse_func_config(&reply(0x7F)), None); // 127 %
    }

    #[test]
    fn names() {
        assert_eq!(display_name("MCHOSE G75 V2 2.4G", "MCHOSE keyboard"), "MCHOSE G75 V2");
        assert_eq!(display_name("MCHOSE K99 V3 2.4G", "MCHOSE keyboard"), "MCHOSE K99 V3");
        assert_eq!(display_name("", "MCHOSE keyboard"), "MCHOSE keyboard");
    }

    #[test]
    fn receiver_is_left_alone_while_the_user_is_away() {
        assert!(should_ask(None, USER_AWAY)); // first read always runs
        assert!(!should_ask(Some(ASK_EVERY), USER_AWAY)); // away: do not wake keyboard
        assert!(!should_ask(Some(ASK_EVERY + Duration::from_secs(600)), USER_AWAY + Duration::from_secs(60)));
        assert!(!should_ask(Some(Duration::from_secs(60)), Duration::from_secs(1))); // too soon
        assert!(should_ask(Some(ASK_EVERY), Duration::from_secs(1))); // active & interval elapsed

        let base = DeviceStatus { key: "mchose:3837:3033".into(), ..Default::default() };
        let last = ((37, false), 1234);

        let away = status_for(base.clone(), last, false, false, USER_AWAY);
        assert_eq!((away.connected, away.asleep, away.percent, away.measured_at), (true, true, 37, Some(1234)));

        let just_read = status_for(base.clone(), last, false, true, USER_AWAY);
        assert_eq!((just_read.connected, just_read.asleep, just_read.percent), (true, false, 37));

        let active = status_for(base.clone(), last, false, false, Duration::from_secs(1));
        assert_eq!((active.connected, active.asleep, active.percent), (true, false, 37));

        let off = status_for(base, last, true, false, USER_AWAY);
        assert!(!off.connected);
    }

    #[test]
    fn vendor_collection_is_tried_before_generic_desktop() {
        let generic = HidColl { usage_page: 0x0001, usage_id: 0x0000, input_len: 65, output_len: 65, ..Default::default() };
        let vendor = HidColl { usage_page: 0xFF31, usage_id: 0x0074, input_len: 65, output_len: 65, ..Default::default() };
        assert!(is_glw_collection(&generic));
        assert!(is_glw_collection(&vendor));
        let mut colls = vec![generic, vendor];
        prefer_vendor(&mut colls);
        assert_eq!((colls[0].page(), colls[0].usage()), (0xFF31, 0x0074));
        assert_eq!((colls[1].page(), colls[1].usage()), (0x0001, 0x0000));
    }
}
