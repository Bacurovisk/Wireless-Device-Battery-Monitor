//! The official Ping add-on: pings the user's servers and says the slowest (or each) as a reading.
//! BatteryHub shows it in the widgets' own style; the icon and the hover card, with a bar for every
//! answer, are drawn here.
#[path = "../../draw.rs"]
mod draw;
#[path = "../../shared.rs"]
mod shared;
#[path = "../../words.rs"]
mod words;
mod card;
mod lang;
mod ping;
mod window;
use draw::{Ask, Take};
use ping::LOST;
use shared::{Got, Host};
use std::ffi::c_void;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use words::{n_, tr};

/// How often the widget may change: the pace of the Components.
const EVERY: Duration = Duration::from_secs(2);
/// From this ping (ms) on it is slow, when nothing else is chosen.
const SLOW: u32 = 100;

/// When the hover card was drawn last: while it is open, every reading is said.
static LOOKED: Mutex<Option<Instant>> = Mutex::new(None);

fn slow() -> i32 {
    shared::number("Slow", SLOW).clamp(1, 9999) as i32
}

/// The reading as BatteryHub takes it (docs/ADDONS.md, "Readings").
fn reading(logs: &[Vec<i32>], each: bool, slow: i32, red: bool) -> String {
    let worst = ping::worst(logs);
    // Room for the longest ping of late, so that the widget keeps its width.
    let most = logs.iter().flat_map(|l| l.iter().rev().take(60)).copied().max().unwrap_or(0).max(10);
    let wide = "8".repeat(most.to_string().len());
    let (text, room) = match logs {
        [] => (card::figure(Some(LOST)), String::new()),
        _ if each => (logs.iter().map(|l| card::figure(ping::now(l))).collect::<Vec<_>>().join(" · "), vec![wide; logs.len()].join(" · ")),
        _ => (card::with_unit(worst), format!("{wide} {}", tr("ms"))),
    };
    // The ring is full at a slow ping, and red (when the user wants that) from there on or without an answer.
    let over = worst.is_some_and(|ms| ms == LOST || ms > slow);
    let fill = worst.map_or(0, |ms| if over { 100 } else { ms * 100 / slow });
    format!(r#"{{"readings":[{{"widget":"ping","text":"{text}","fill":{fill},"hot":{hot},"beside":false,"room":["{room}"]}}]}}"#, hot = over && red)
}

/// # Safety
/// Called by BatteryHub with a valid folder and callbacks (see shared.rs).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bh_addon_run(folder: *const u16, len: usize, ctx: *mut c_void, poll: shared::Poll, emit: shared::Emit) {
    shared::init(&unsafe { shared::folder(folder, len) }, &[]);
    let host = Host { ctx, poll, emit };
    shared::watch_panics("ping");
    shared::log("ping", "started");
    let mut said = String::new();
    // The first answers are there after a moment.
    let mut due = Instant::now() + Duration::from_millis(400);
    ping::follow();
    if host.say(&format!(r#"{{"menu":[{{"command":"servers","name":"{}","glyph":"E70F"}}]}}"#, n_("Servers..."))) {
        loop {
            match host.wait(due.saturating_duration_since(Instant::now()).as_millis() as u32 + 1) {
                Got::End => break,
                Got::Command(c) if c == "servers" => window::open(),
                Got::Command(_) => {}
                // The time has come, or a setting was changed: that shows at once.
                Got::Nothing => {
                    ping::follow();
                    let timed = due <= Instant::now();
                    if timed {
                        due = Instant::now() + EVERY;
                    }
                    let logs: Vec<Vec<i32>> = ping::servers().iter().map(|s| s.log()).collect();
                    let line = reading(&logs, shared::flag("Each", false), slow(), shared::flag("Red", true));
                    // A card that is open shows more than the reading: it is drawn again with every one.
                    let open = timed && LOOKED.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed() < EVERY * 3);
                    if (line != said || open) && !host.say(&line) {
                        break;
                    }
                    said = line;
                }
            }
        }
    }
    window::close();
    ping::end();
}

/// The icon and the hover card (docs/ADDONS.md, "Drawing").
///
/// # Safety
/// `ask` is valid for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bh_addon_draw(ask: *const Ask, ctx: *mut c_void, take: Take) -> i32 {
    let a = unsafe { &*ask };
    match a.view {
        2 => {
            let Some(look) = card::Look::new(a.colors(), a.light != 0, a.scale) else { return 0 };
            *LOOKED.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
            let servers: Vec<_> = ping::servers().iter().map(|s| (s.name.clone(), s.log())).collect();
            let c = card::card(a.name(), &servers, slow(), ping::every().as_secs(), &look);
            let done = draw::hand(ctx, take, &c.px, (c.w, c.h), 0, 0, &[], false);
            draw::give_back(c.px);
            done
        }
        3 | 4 if a.h > 0 && a.h <= 256 => {
            let px: Vec<u32> = card::icon(a.h).a.iter().map(|&a| a as u32 * 0x0101_0101).collect();
            draw::hand(ctx, take, &px, (a.h, a.h), 0, 0, &[], false)
        }
        _ => 0,
    }
}

const MANIFEST: &str = r#"{
 "name":"Ping","description":"Ping of your servers, with a bar for every answer","icon":"E9D9",
 "offers":{"settings":true,"shortcuts":false,"scroll":false,"show":true,"position":true,"lock":true,"hover":true,"click":false,"network":true},
 "settings":[
  {"kind":"cycle","key":"Each","glyph":"E90E","name":"On the taskbar","values":[0,1],"names":["The slowest","Each server"],"default":0},
  {"kind":"cycle","key":"PingEvery","glyph":"E916","name":"Ping every","values":[1,2,5,10],"suffix":" s","default":1},
  {"kind":"cycle","key":"Slow","glyph":"E7BA","name":"Slow from","values":[30,50,80,100,150],"suffix":" ms","default":100},
  {"kind":"toggle","key":"Red","glyph":"E790","name":"Red when slow","default":1}],
 "note":"The list of servers is in the menu: right-click a widget, Ping, Servers...",
 "widgets":[{"key":"ping","name":"Ping","glyph":"E9D9","card":"sys:ping"}]}"#;

/// What BatteryHub lists of this add-on (see src/addons/widget.rs).
///
/// # Safety
/// `buf` has room for `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bh_addon_manifest(buf: *mut u8, cap: usize) -> usize {
    let n = MANIFEST.len().min(cap);
    unsafe { std::ptr::copy_nonoverlapping(MANIFEST.as_ptr(), buf, n) };
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_is_said_in_batteryhubs_protocol() {
        let logs = [vec![20, 21], vec![34], vec![120, LOST]];
        assert_eq!(reading(&logs[..2], false, 80, true), r#"{"readings":[{"widget":"ping","text":"34 ms","fill":42,"hot":false,"beside":false,"room":["88 ms"]}]}"#);
        assert_eq!(reading(&logs, true, 40, true), r#"{"readings":[{"widget":"ping","text":"21 · 34 · 120","fill":100,"hot":true,"beside":false,"room":["888 · 888 · 888"]}]}"#);
        assert_eq!(reading(&[vec![LOST]], false, 80, true), r#"{"readings":[{"widget":"ping","text":"—","fill":100,"hot":true,"beside":false,"room":["88 ms"]}]}"#);
        // Up to 100 ms the ring fills up, then it is full and red.
        for (ms, said) in [(50, r#""fill":50,"hot":false"#), (100, r#""fill":100,"hot":false"#), (101, r#""fill":100,"hot":true"#)] {
            assert!(reading(&[vec![ms]], false, SLOW as i32, true).contains(said), "{ms}");
        }
        assert!([101, LOST].into_iter().all(|ms| reading(&[vec![ms]], false, 100, false).contains(r#""fill":100,"hot":false"#)));
        assert_eq!(reading(&[], false, 80, true), r#"{"readings":[{"widget":"ping","text":"—","fill":0,"hot":false,"beside":false,"room":[""]}]}"#);
    }

    /// Every text of the add-on is in every language, with its placeholders.
    #[test]
    fn every_language_is_complete() {
        let pairs = |text: &'static str| text.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once(" = ")).collect::<Vec<_>>();
        let english = pairs(lang::ALL.iter().find(|l| l.0 == "en").unwrap().1);
        for (code, text) in lang::ALL {
            let here = pairs(text);
            assert_eq!(here.iter().map(|p| p.0).collect::<Vec<_>>(), english.iter().map(|p| p.0).collect::<Vec<_>>(), "{code}");
            for (key, said) in here {
                assert!(!said.trim().is_empty(), "{code}: {key}");
                for hole in ["{n}", "{level}", "{max}", " · "] {
                    assert_eq!(key.contains(hole), said.contains(hole), "{code}: {key}");
                }
            }
        }
        let known = |t: &str| english.iter().any(|p| p.0 == t);
        for source in [MANIFEST, include_str!("lib.rs"), include_str!("card.rs"), include_str!("window.rs")] {
            for mark in ["tr(\"", "trf(\"", "n_(\"", "\"name\":\"", "\"description\":\"", "\"note\":\""] {
                for part in source.split(mark).skip(1) {
                    let text = part.split('"').next().unwrap();
                    assert!(known(text) || !text.starts_with(|c: char| c.is_alphabetic() || c == '{') || text == "{}" || text.contains('\\'), "not in lang/en.txt: {text}");
                }
            }
        }
        assert!(["The slowest", "Each server"].into_iter().all(known));
    }
}
