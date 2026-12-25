//! SXS-W910 wireless macro pad (Shenzhen Yixintong) on its 2.4 GHz receiver B6A4:4101, product
//! string "K100 Keyboard".
//!
//! Protocol captured from the vendor software and checked on the device by its owner (#1140).
//! Interface 2, vendor collection FF01:0001, feature report 06 (41 bytes):
//!
//!   set  06 00 01 81 SQ 00 00 00 03 00 ..       SQ = any sequence number, echoed back
//!   get  06 00 01 81 SQ 00 00 00 03 01 ST ..    20-70 ms later; ST bit 7 charging, bits 0..6 level
//!
//! All zeros after the report id: the pad is switched off. Only this status request is sent.
//!
//! Mice of the same maker answer the same request with 00 (FURYCUBE: 10) in byte 2, as the original C++
//! BatteryHub reads them (GPL-3.0, src/drivers/gamebooster.cpp: checked there on a GAMEBOOSTER GB-WM18W,
//! receiver and cable, and captured on a FURYCUBE G11). On the cable byte 9 stays 0. The others have the
//! same collection in their owners' reports; all are listed only once they answer.
use std::sync::atomic::{AtomicU8, Ordering};

use crate::device::{DeviceKind, DeviceStatus, PollContext};
use crate::hid::{self, HidColl, HidDev};
use crate::util::sleep_ms;

const VID: u16 = 0xB6A4;
const PID: u16 = 0x4101;

struct Mouse {
    id: (u16, u16),
    name: &'static str,
    cable: bool,
    selector: u8,
}

const fn mouse(vid: u16, pid: u16, name: &'static str, cable: bool, selector: u8) -> Mouse {
    Mouse { id: (vid, pid), name, cable, selector }
}

const MICE: [Mouse; 12] = [
    mouse(0x36A4, 0x4000, "GAMEBOOSTER GB-WM18W", true, 0),
    mouse(0x36A4, 0x4001, "GAMEBOOSTER GB-WM18W", false, 0),
    mouse(0xB6A4, 0x4000, "OMW950", true, 0),
    mouse(0xB6A4, 0x4001, "OMW950", false, 0), // #1232; an Attack Shark X2 Pro has the id too
    mouse(0xB6A4, 0x40C1, "AULA SC580 EVO", false, 0),
    mouse(0xB6A4, 0x40A1, "Fantech KANATA WG9RD", false, 0),
    mouse(0xB6A4, 0x4091, "EWEADN G2 SE", false, 0),
    mouse(0xB6A4, 0x4100, "W908 wireless mouse", true, 0),
    mouse(0x36A4, 0x4080, "EGA M15", true, 0),
    mouse(0x36A4, 0x4081, "GPW-II wireless mouse", false, 0),
    mouse(0xB832, 0x0010, "FURYCUBE G11", true, 0x10),
    mouse(0xB832, 0x0011, "FURYCUBE G11", false, 0x10),
];
const REPORT: u8 = 0x06;
const LEN: u16 = 41;

fn request(selector: u8, seq: u8) -> [u8; 9] {
    [REPORT, 0x00, selector, 0x81, seq, 0, 0, 0, 0x03]
}

/// `(level, charging)` from the reply to `request`.
fn parse(r: &[u8], request: [u8; 9], cable: bool) -> Option<(i32, bool)> {
    if r.len() < 12 || r[..9] != request || (r[9] != 0x01 && !cable) {
        return None;
    }
    let level = i32::from(r[10] & 0x7F);
    (1..=100).contains(&level).then_some((level, r[10] & 0x80 != 0))
}

fn read(c: &HidColl, selector: u8, cable: bool) -> Option<(i32, bool)> {
    static SEQ: AtomicU8 = AtomicU8::new(1);
    let d = HidDev::open(c).or_else(|| HidDev::open_feature_only(c))?;
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let request = request(selector, seq);
    if !d.set_feature(&request) {
        return None;
    }
    // The FURYCUBE's own app waits about 310 ms.
    (0..if selector == 0x10 { 8 } else { 4 }).find_map(|_| {
        sleep_ms(50);
        parse(&d.get_feature(REPORT)?, request, cable)
    })
}

fn poll_mice(ctx: &mut PollContext) {
    for m in &MICE {
        let (vid, pid) = m.id;
        if ctx.is_claimed(vid, pid) {
            continue;
        }
        let colls = ctx.find(vid, pid, |c| c.page() == 0xFF01 && c.usage() == 0x0001 && c.feat_len() == LEN);
        let Some((c, (percent, charging))) = colls.iter().find_map(|c| Some((c, read(c, m.selector, m.cable)?))) else { continue };
        let key = format!("sxs:{}", m.name);
        if ctx.out.iter().any(|o| o.key == key) {
            ctx.claim(vid, pid); // on the cable as well: listed once
            continue;
        }
        let s = DeviceStatus {
            key,
            name: if hid::product_string(c).to_ascii_uppercase().contains("X2PRO") { "Attack Shark X2 Pro" } else { m.name }.into(),
            kind: DeviceKind::Mouse,
            via: if m.cable { "USB cable" } else { "2.4 GHz receiver" }.into(),
            hw: Some((vid, pid)),
            grace_sec: 1800,
            percent,
            charging,
            ..Default::default()
        };
        ctx.add(s, vid, pid);
    }
}

pub fn poll(ctx: &mut PollContext) {
    poll_mice(ctx);
    if ctx.is_claimed(VID, PID) {
        return;
    }
    let colls = ctx.find(VID, PID, |c| c.page() == 0xFF01 && c.usage() == 0x0001 && c.feat_len() == LEN);
    if colls.is_empty() {
        return;
    }
    let base = DeviceStatus {
        key: "sxs_w910".into(),
        name: "SXS-W910 macro pad".into(),
        kind: DeviceKind::Keyboard,
        via: "2.4 GHz receiver".into(),
        hw: Some((VID, PID)),
        grace_sec: 60,
        ..Default::default()
    };
    let s = match colls.iter().find_map(|c| read(c, 0x01, false)) {
        Some((percent, charging)) => DeviceStatus { percent, charging, ..base },
        None => DeviceStatus { connected: false, ..base },
    };
    ctx.add(s, VID, PID);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies() {
        let reply = |seq, st| [0x06, 0x00, 0x01, 0x81, seq, 0, 0, 0, 0x03, 0x01, st, 0];
        let asked = request(0x01, 7);
        assert_eq!(parse(&reply(7, 0xCB), asked, false), Some((75, true)));
        assert_eq!(parse(&reply(7, 0x58), asked, false), Some((88, false)));
        assert_eq!(parse(&reply(6, 0x58), asked, false), None); // an older reply
        assert_eq!(parse(&[0x06, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], asked, false), None); // switched off
        assert_eq!(parse(&asked, asked, false), None); // the request read back
        // Captured by the original on a GB-WM18W: charging on the cable, then the same without a link.
        let cable = [0x06, 0, 0, 0x81, 1, 0, 0, 0, 3, 0, 0xE4, 3, 0];
        assert_eq!(parse(&cable, request(0, 1), true), Some((100, true)));
        assert_eq!(parse(&cable, request(0, 1), false), None);
        // The FURYCUBE G11's capture.
        assert_eq!(parse(&[0x06, 0, 0x10, 0x81, 1, 0, 0, 0, 3, 1, 0x1F, 8, 0], request(0x10, 1), false), Some((31, false)));
    }
}
