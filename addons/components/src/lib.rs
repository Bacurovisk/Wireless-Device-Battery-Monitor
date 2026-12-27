//! The official Components add-on: reads CPU, GPU, RAM, temperatures and the network's bytes every
//! two seconds, keeps five minutes of them, and draws its icons and hover cards. BatteryHub shows
//! the readings in the widget's own style.
#[path = "../../draw.rs"]
mod draw;
#[path = "../../shared.rs"]
mod shared;
#[path = "../../words.rs"]
mod words;
mod card;
mod cputemp;
mod disks;
mod helper;
mod icon;
mod lang;
mod net;
#[allow(dead_code)]
mod sdi;
mod sysread;
mod top;
use disks::Drive;
use draw::{Ask, Take};
use icon::Icon;
use shared::{Got, Host};
use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use sysread::{Reader, Sample, Wanted};
use top::What;
use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_YESNO, MESSAGEBOX_STYLE, MessageBoxW};
use words::{n_, tr};

const EVERY: Duration = Duration::from_millis(net::INTERVAL_MS);
const SPEED_TEST: &str = "https://speed.cloudflare.com/";
/// From this temperature (°C) on it is red, when nothing else is chosen.
const HOT: u32 = 80;

fn from_wide(s: &[u16]) -> String {
    let n = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    String::from_utf16_lossy(&s[..n])
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn known_folder(id: &windows::core::GUID) -> PathBuf {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    unsafe {
        let Ok(p) = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) else { return PathBuf::new() };
        let path = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        path.into()
    }
}

// ---- what is shown ------------------------------------------------------------------------------

/// The widgets, as BatteryHub calls them.
const CPU: &str = "cpu";
const MEM: &str = "mem";
const GPU: &str = "gpu";
const CPU_TEMP: &str = "cpu-temp";
const GPU_TEMP: &str = "gpu-temp";
const NET: &str = "net";
const DISK: &str = "disk";
const DISK_TEMP: &str = "disk-temp";
/// The setting with the disks that are shown.
const DISKS: &str = "Disks";

fn wanted() -> Wanted {
    let on = |key| shared::flag(key, false);
    Wanted { cpu: on("ShowCpu"), mem: on("ShowMem"), gpu: on("ShowGpu"), cpu_temp: on("ShowCpuTemp"), gpu_temp: on("ShowGpuTemp"), net: on("ShowNet"), disk: on("ShowDisk"), disk_temp: on("ShowDiskTemp") }
}

/// The last reading, and the five minutes before it.
#[derive(Default)]
struct Seen {
    now: Sample,
    cpu: VecDeque<i32>,
    mem: VecDeque<i32>,
    gpu: VecDeque<i32>,
    cpu_temp: VecDeque<i32>,
    gpu_temp: VecDeque<i32>,
    /// By the disk's id.
    disks: HashMap<String, VecDeque<i32>>,
    disk_temps: HashMap<String, VecDeque<i32>>,
    net: net::History,
    /// When a hover card was drawn last: while one is open, every reading is said.
    looked: Option<Instant>,
}

static SEEN: Mutex<Option<Seen>> = Mutex::new(None);
/// The programs using the most were counted again.
static MEASURED: AtomicBool = AtomicBool::new(false);

fn seen() -> MutexGuard<'static, Option<Seen>> {
    SEEN.lock().unwrap_or_else(|e| e.into_inner())
}

fn measured() {
    MEASURED.store(true, Ordering::Relaxed);
}

impl Seen {
    fn take(&mut self, now: Sample, want: Wanted) {
        let log = |log: &mut VecDeque<i32>, v: Option<i32>, on: bool| {
            if !on {
                log.clear();
            }
            log.extend(v);
            while log.len() > net::LOG_LEN {
                log.pop_front();
            }
        };
        log(&mut self.cpu, now.cpu, want.cpu);
        log(&mut self.mem, now.mem.map(|m| m.0), want.mem);
        log(&mut self.gpu, now.gpu.map(|g| g.0), want.gpu);
        log(&mut self.cpu_temp, now.cpu_temp, want.cpu_temp);
        log(&mut self.gpu_temp, now.gpu_temp, want.gpu_temp);
        for (logs, now) in [(&mut self.disks, &now.disks), (&mut self.disk_temps, &now.disk_temps)] {
            // One that was pulled out is forgotten with its log.
            logs.retain(|id, _| now.iter().any(|d| d.0.id == *id));
            for (disk, v) in now {
                log(logs.entry(disk.id.clone()).or_default(), Some(*v), true);
            }
        }
        let at = Instant::now();
        match now.net {
            Some((took, bytes)) => {
                if let Some(s) = at.checked_sub(took).and_then(|from| net::Sample::new(from, at, bytes)) {
                    self.net.record(s);
                }
            }
            None if !want.net => self.net.clear(),
            None => self.net.expire(at),
        }
        self.now = now;
    }
}

/// A temperature as the user reads it.
fn degrees(celsius: f64) -> String {
    if shared::number("TemperatureUnit", 0) == 1 { format!("{} °F", (celsius * 9.0 / 5.0 + 32.0).round() as i64) } else { format!("{} °C", celsius.round() as i64) }
}

/// What a reading with a temperature says of its unit.
fn unit() -> &'static str {
    if shared::flag("SmallUnit", false) { r#","small_unit":true"# } else { "" }
}

/// From how many °C on a temperature is red; none: never.
fn hot_from() -> Option<i32> {
    Some(shared::number("HotTemperature", HOT) as i32).filter(|&c| c > 0)
}

fn hot(celsius: i32) -> bool {
    hot_from().is_some_and(|from| celsius >= from)
}

/// The disk of the widget "disk#<its id>".
fn disk_of<'a>(widget: &str, disks: &'a [(Drive, i32)]) -> Option<&'a (Drive, i32)> {
    let id = widget.split_once('#')?.1;
    disks.iter().find(|d| d.0.id == id)
}

/// Those of `all` the user wants to see, in the order BatteryHub counts widgets with one icon: so
/// "DISK 2" is the disk whose load has the 2.
fn shown(all: &[(Drive, i32)], chosen: &str) -> Vec<(Drive, i32)> {
    let drives: Vec<Drive> = all.iter().map(|d| d.0.clone()).collect();
    let mut out: Vec<_> = all.iter().zip(disks::wanted(&drives, chosen)).filter(|d| d.1).map(|d| d.0.clone()).collect();
    out.sort_by(|a, b| a.0.id.cmp(&b.0.id));
    out
}

/// Which disk it is, when there are more: its load's number, or its place among the warm ones.
fn number(busy: &[(Drive, i32)], warm: &[(Drive, i32)], id: &str) -> Option<usize> {
    let ids: Vec<&str> = busy.iter().chain(warm.iter().filter(|w| !busy.iter().any(|b| b.0.id == w.0.id))).map(|d| d.0.id.as_str()).collect();
    ids.iter().position(|i| *i == id).filter(|_| ids.len() > 1).map(|i| i + 1)
}

/// The ring of a load with its temperature shows the temperature.
fn ring_warm() -> bool {
    shared::number("JoinedRing", 0) == 1
}

/// The readings as BatteryHub takes them (docs/ADDONS.md, "Readings"). `joined`: a load and its
/// temperature are one widget, the load's (#1367). `ring_warm`: its ring shows the temperature.
/// `chosen`: the disks to show.
fn readings(s: &Sample, joined: bool, ring_warm: bool, chosen: &str) -> String {
    let mut all = Vec::new();
    let heat = |widget: &str, label: &str, c: i32| {
        format!(r#"{{"widget":"{widget}","text":"{}","label":"{label}","fill":{},"hot":{}{}}}"#, degrees(c.into()), c.clamp(0, 100), hot(c), unit())
    };
    // A load and its temperature in one widget; the user chooses which of them the ring shows.
    let both = |p: i32, label: &str, c: i32| {
        let ring = if ring_warm { format!(r#","ring":{{"label":"{label}","fill":{},"hot":{}}}"#, c.clamp(0, 100), hot(c)) } else { String::new() };
        format!(r#""text":"{p}% {}","fill":{p},"hot":{}{}{ring}"#, degrees(c.into()), hot(c), unit())
    };
    let mut part = |load: &str, temp: &str, label: &str, percent: Option<i32>, celsius: Option<i32>| match (percent, celsius) {
        (Some(p), Some(c)) if joined => all.push(format!(r#"{{"widget":"{load}",{}}}"#, both(p, label, c))),
        _ => {
            all.extend(percent.map(|p| format!(r#"{{"widget":"{load}","percent":{p}}}"#)));
            all.extend(celsius.map(|c| heat(temp, label, c)));
        }
    };
    part(CPU, CPU_TEMP, "CPU", s.cpu, s.cpu_temp);
    part(GPU, GPU_TEMP, "GPU", s.gpu.map(|g| g.0), s.gpu_temp);
    all.extend(s.mem.map(|m| format!(r#"{{"widget":"{MEM}","percent":{}}}"#, m.0)));
    let (busy, warm) = (shown(&s.disks, chosen), shown(&s.disk_temps, chosen));
    let which = |id: &str| number(&busy, &warm, id).map(|n| format!(" {n}")).unwrap_or_default();
    for (d, p) in &busy {
        let of = format!(r#"{{"widget":"{DISK}","item":"{}","name":"{} ({})""#, d.id, tr("Disk"), d.name);
        all.push(match warm.iter().find(|w| joined && w.0.id == d.id) {
            Some(&(_, c)) => format!("{of},{}}}", both(*p, &format!("DISK{}", which(&d.id)), c)),
            None => format!(r#"{of},"percent":{p}}}"#),
        });
    }
    for (d, c) in warm.iter().filter(|w| !joined || !busy.iter().any(|b| b.0.id == w.0.id)) {
        all.push(format!(
            r#"{{"widget":"{DISK_TEMP}","item":"{}","name":"{} ({})","text":"{}","label":"DISK{}","fill":{},"hot":{}{}}}"#,
            d.id, tr("Disk temperature"), d.name, degrees((*c).into()), which(&d.id), c.clamp(&0, &100), hot(*c), unit()
        ));
    }
    if let Some((took, (down, up))) = s.net.filter(|n| !n.0.is_zero()) {
        let speed = |bytes: u64| net::speed_text((bytes as f64 / took.as_secs_f64()).round() as u64);
        // Room for the widest speed, so the widget never moves with it.
        all.push(format!(r#"{{"widget":"{NET}","text":"↑ {}\n↓ {}","room":["888 MB/s","88.8 MB/s","88,8 MB/s"]}}"#, speed(up), speed(down)));
    }
    format!(r#"{{"readings":[{}]}}"#, all.join(","))
}

/// The rows of its widgets' menu: what is there to do now.
fn menu(want: Wanted) -> String {
    let mut rows = Vec::new();
    let mut row = |command: &str, name: &str, glyph: &str| rows.push(format!(r#"{{"command":"{command}","name":"{name}","glyph":"{glyph}"}}"#));
    if want.net {
        row("speedtest", n_("Internet speed test (browser)..."), "E9D9");
    }
    if helper::installed() {
        row("cpu-remove", n_("Remove the CPU temperature driver..."), "E74D");
    } else if want.cpu_temp && helper::SUPPORTED && seen().as_ref().is_some_and(|s| s.now.cpu_temp.is_none()) {
        row("cpu-setup", n_("Set up the CPU temperature..."), "E950");
    }
    format!(r#"{{"menu":[{}]}}"#, rows.join(","))
}

// ---- the add-on's run ---------------------------------------------------------------------------

/// What BatteryHub kept of the components before they were an add-on's.
const OLD: [(&str, &str); 11] = [
    ("SystemStats", "ShowCpu"), ("SystemStats", "ShowMem"), ("SystemStats", "ShowGpu"), ("CpuTemperature", "ShowCpuTemp"), ("GpuTemperature", "ShowGpuTemp"),
    ("NetworkSpeed", "ShowNet"), ("TemperatureUnit", "TemperatureUnit"), ("HotTemperature", "HotTemperature"),
    ("CardTopApps", "CardTopApps"), ("LockSensors", "Lock"), ("SensorMonitor", "Monitor"),
];

fn take_over() {
    if shared::flag("Imported", false) {
        return;
    }
    shared::import(&OLD);
    match shared::setting("HotTemperature").as_str() {
        // -1 was "never", 0 "not chosen".
        "4294967295" => shared::set_number("HotTemperature", 0),
        "0" => shared::keep("HotTemperature", ""),
        _ => {}
    }
    shared::set_number("Imported", 1);
}

/// # Safety
/// Called by BatteryHub with a valid folder and callbacks (see shared.rs).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bh_addon_run(folder: *const u16, len: usize, ctx: *mut c_void, poll: shared::Poll, emit: shared::Emit) {
    shared::init(&unsafe { shared::folder(folder, len) }, &[]);
    take_over();
    let host = Host { ctx, poll, emit };
    shared::watch_panics("components");
    shared::log("components", "started");
    if helper::installed() {
        shared::keep("Admin", "1");
    } else if shared::flag("Admin", false) {
        // The driver went away without the add-on (BatteryHub was uninstalled, say) and the switch
        // stayed on: it is offered again. `Admin` goes with the answer.
        if wanted().cpu_temp && cputemp::read().is_none() {
            set_up();
        } else {
            shared::keep("Admin", "");
        }
    }
    *seen() = Some(Seen::default());
    let mut reader = Reader::default();
    let mut want = Wanted::default();
    let mut due = Instant::now();
    let (mut said, mut offered) = (String::new(), String::new());
    let (mut looked, mut listed) = (None, String::new());
    // How the readings are said, when they were said last, and whether the next one waits for nothing.
    let look = || (shared::flag("Joined", false), shared::number("UpdateEvery", 2), shared::number("TemperatureUnit", 0), shared::number("HotTemperature", HOT), shared::setting(DISKS), ring_warm(), shared::flag("SmallUnit", false), net::in_bits());
    let (mut looks, mut told, mut fresh) = (look(), Instant::now(), true);
    loop {
        let now = wanted();
        let changed = now != want;
        if changed {
            // Switched on by the user with nothing to read it from: the driver is offered.
            if now.cpu_temp && !want.cpu_temp && !said.is_empty() && !helper::ready() && cputemp::read().is_none() {
                set_up();
            }
            want = now;
            reader.choose(want);
            // The loads are counted between two reads: the first one comes early, the widgets wait for it.
            due = Instant::now() + Duration::from_millis(350);
            fresh = true;
        }
        let ms = if want.any() { due.saturating_duration_since(Instant::now()).as_millis() as u32 + 1 } else if changed { 0 } else { 60_000 };
        match host.wait(ms) {
            Got::End => break,
            Got::Command(c) => command(&c),
            Got::Nothing => {}
        }
        let mut read = false;
        if due <= Instant::now() || !want.any() {
            let sample = if want.any() { reader.read() } else { Sample::default() };
            helper::want(want.cpu_temp, sample.cpu_temp.is_some());
            due = Instant::now() + EVERY;
            read = true;
            if let Some(s) = seen().as_mut() {
                s.take(sample, want);
            }
        }
        // The settings list the disks also while none is shown.
        if !want.disk && !want.disk_temp && looked.is_none_or(|t: Instant| t.elapsed() > Duration::from_secs(30)) {
            reader.drives = disks::look();
            looked = Some(Instant::now());
        }
        if shared::setting(DISKS).is_empty()
            && let Some(d) = reader.drives.iter().find(|d| d.system)
        {
            shared::keep(DISKS, &d.id);
        }
        shared::offer(&shared::home(), &reader.drives.iter().map(|d| (d.id.clone(), d.name.clone(), String::new())).collect::<Vec<_>>(), &mut listed);
        if look() != looks {
            (looks, fresh) = (look(), true);
        }
        let (line, open) = seen().as_ref().map_or_else(Default::default, |s| (readings(&s.now, looks.0, looks.5, &looks.4), s.looked.is_some_and(|t| t.elapsed() < EVERY * 3)));
        // A card that is open shows more than the reading: it is drawn again with every one.
        // Said less often when the user wants it calmer (#1095); half a reading of slack.
        let calm = !fresh && !open && told.elapsed() + EVERY / 2 < Duration::from_secs(looks.1.into());
        if calm {
            continue;
        }
        fresh &= !read;
        told = Instant::now();
        if (line != said || (open && due > Instant::now() + EVERY / 2) || MEASURED.swap(false, Ordering::Relaxed)) && !host.say(&line) {
            break;
        }
        said = line;
        let rows = menu(want);
        if rows != offered && !host.say(&rows) {
            break;
        }
        offered = rows;
    }
    helper::want(false, false);
    *seen() = None;
}

fn command(c: &str) {
    match c {
        "speedtest" => open(SPEED_TEST),
        "cpu-setup" => set_up(),
        "cpu-remove" => elevated(|| match helper::run_elevated(helper::REMOVE_ARGS) {
            Some(0) => {
                shared::keep("Admin", "");
                message(&tr("The CPU temperature helper was removed. PawnIO stays if it was installed before BatteryHub."), MB_OK | MB_ICONINFORMATION);
            }
            // Declined at the administrator prompt: nothing to say.
            None => {}
            Some(code) => {
                shared::log("components", &format!("removing the CPU temperature helper ended with {code}"));
                message(&tr("Removing the CPU temperature driver did not finish. Try again."), MB_OK | MB_ICONWARNING);
            }
        }),
        _ => {}
    }
}

/// Opens a web page in the user's browser.
fn open(url: &str) {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    unsafe { ShellExecuteW(None, windows::core::w!("open"), &windows::core::HSTRING::from(url), None, None, SW_SHOWNORMAL) };
}

/// `f` on a thread of its own, one at a time: it waits for the administrator prompt.
fn elevated(f: impl FnOnce() + Send + 'static) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if !BUSY.swap(true, Ordering::Relaxed) {
        std::thread::spawn(move || {
            f();
            BUSY.store(false, Ordering::Relaxed);
        });
    }
}

/// Asks for administrator rights for the processor temperature (see helper.rs).
fn set_up() {
    if !helper::SUPPORTED {
        // Nothing to install: its switch is off again, and the user knows why.
        shared::set_number("ShowCpuTemp", 0);
        elevated(|| _ = message(&tr("Windows does not report the processor temperature on this PC."), MB_OK | MB_ICONINFORMATION));
        return;
    }
    elevated(|| {
        let ask = tr("Reading the processor temperature needs administrator rights. BatteryHub will install the PawnIO driver (pawnio.eu) with winget and a small helper that only reads the temperature. Uninstalling BatteryHub removes them. Continue?");
        let done = message(&ask, MB_YESNO | MB_ICONINFORMATION).then(|| helper::run_elevated(helper::SETUP_ARGS)).flatten();
        // Declined, or it did not work: there is nothing to show, so its switch is off again.
        if done != Some(0) {
            shared::set_number("ShowCpuTemp", 0);
            shared::keep("Admin", if helper::installed() { "1" } else { "" });
        }
        match done {
            Some(0) => shared::set_number("Admin", 1),
            None => {}
            Some(code) => {
                shared::log("components", &format!("setting up the CPU temperature ended with {code}"));
                // No driver: winget is missing or failed, so it is offered by hand.
                if code != 2 {
                    message(&tr("The processor temperature could not be set up. Check that winget works and try again."), MB_OK | MB_ICONWARNING);
                } else if message(&tr("BatteryHub could not install the PawnIO driver. Open pawnio.eu to download it yourself? After installing it, switch the CPU temperature on again."), MB_YESNO | MB_ICONWARNING) {
                    open("https://pawnio.eu");
                }
            }
        }
    });
}

/// True when the answer was yes.
fn message(text: &str, style: MESSAGEBOX_STYLE) -> bool {
    unsafe { MessageBoxW(None, &windows::core::HSTRING::from(text), windows::core::w!("BatteryHub"), style | MB_SETFOREGROUND) == IDYES }
}

/// Run by BatteryHub with administrator rights (or as SYSTEM, by the task), from `folder`, which
/// only administrators can change: `setup`, `remove` or `helper`.
///
/// # Safety
/// `folder` points at `len` UTF-16 units, `command` at `command_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bh_addon_admin(folder: *const u16, len: usize, command: *const u8, command_len: usize) -> i32 {
    let folder: &Path = &unsafe { shared::folder(folder, len) };
    match unsafe { std::slice::from_raw_parts(command, command_len) } {
        b"setup" => helper::setup(folder),
        b"remove" => helper::remove(folder),
        b"helper" => helper::serve(folder),
        _ => 1,
    }
}

// ---- drawing ------------------------------------------------------------------------------------

/// The icons and the hover cards (docs/ADDONS.md, "Drawing").
///
/// # Safety
/// `ask` is valid for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bh_addon_draw(ask: *const Ask, ctx: *mut c_void, take: Take) -> i32 {
    let a = unsafe { &*ask };
    match a.view {
        2 => {
            let Some(card) = card::Look::new(a.colors(), a.light != 0, a.scale).and_then(|look| hover(a.key(), a.name(), &look)) else { return 0 };
            draw::hand(ctx, take, &card.px, (card.w, card.h), 0, 0, &[], false)
        }
        3 | 4 if a.h > 0 && a.h <= 256 => {
            let icon = icon_in(a.key(), a.view == 4, a.h);
            let px: Vec<u32> = icon.iter().map(|&a| a as u32 * 0x0101_0101).collect();
            draw::hand(ctx, take, &px, (a.h, a.h), 0, 0, &[], false)
        }
        _ => 0,
    }
}

/// The icon of the widget. Asked for with a label it is a temperature's: the thermometer with its part in it, and the
/// number of its disk; so it is for a load whose ring shows its temperature.
fn icon_in(widget: &str, labelled: bool, h: i32) -> Vec<u8> {
    let part = icon_of(widget, false);
    if labelled { icon::warm(part, warm_number(widget), h) } else { icon::icon(part, h) }
}

/// Which of the shown disks the widget is of, when there are more (as in `readings`).
fn warm_number(widget: &str) -> Option<usize> {
    let id = widget.split_once('#')?.1;
    let (seen, chosen) = (seen(), shared::setting(DISKS));
    let now = &seen.as_ref()?.now;
    number(&shown(&now.disks, &chosen), &shown(&now.disk_temps, &chosen), id)
}

/// `labelled`: it says whose it is in another way, so a temperature is a thermometer.
fn icon_of(widget: &str, labelled: bool) -> Icon {
    match widget.split('#').next().unwrap_or(widget) {
        CPU_TEMP | GPU_TEMP | DISK_TEMP if labelled => Icon::Thermometer,
        CPU | CPU_TEMP => Icon::Cpu,
        GPU | GPU_TEMP => Icon::Gpu,
        MEM => Icon::Memory,
        DISK | DISK_TEMP => Icon::Disk,
        _ => Icon::Network,
    }
}

fn hover(widget: &str, name: &str, look: &card::Look) -> Option<card::Card> {
    let mut kept = seen();
    let s = kept.as_mut()?;
    s.looked = Some(Instant::now());
    if widget == NET {
        let rates: Vec<(u64, u64)> = s.net.rates().collect();
        return Some(card::network(name, &rates, s.net.total(), look));
    }
    let percent = |p: i32| format!("{p}%");
    let top = |what: What| {
        // Before the first count the rows are there already, so the card does not jump.
        let blank = || vec![top::Row { name: "\u{2026}".into(), amount: String::new(), icon: None }; 3];
        if shared::flag("CardTopApps", false) { top::rows(what).unwrap_or_else(blank) } else { Vec::new() }
    };
    let plain = card::Reading { name, icon: icon_of(widget, true), big: String::new(), hot: false, memory: None, vram: false, log: &[], heat: None, warm: None, top: Vec::new() };
    let joined = shared::flag("Joined", false);
    let warm = |c: Option<i32>, log| c.filter(|_| joined).map(|c| card::Warm { big: degrees(c.into()), hot: hot(c), log, heat: (degrees, hot_from()) });
    let card = |r: card::Reading| Some(card::sensor(&r, look));
    match widget {
        CPU => card(card::Reading { big: percent(s.now.cpu?), log: s.cpu.make_contiguous(), warm: warm(s.now.cpu_temp, s.cpu_temp.make_contiguous()), top: top(What::Cpu), ..plain }),
        MEM => {
            let (p, used, total) = s.now.mem?;
            card(card::Reading { big: percent(p), memory: Some((used, total)), log: s.mem.make_contiguous(), top: top(What::Ram), ..plain })
        }
        GPU => {
            let (p, used, total) = s.now.gpu?;
            // The usage, and the graphics memory as a bar, like the memory's card.
            let vram = (total > 0).then_some((used, total));
            card(card::Reading { big: percent(p), memory: vram, vram: vram.is_some(), log: s.gpu.make_contiguous(), warm: warm(s.now.gpu_temp, s.gpu_temp.make_contiguous()), top: top(What::Gpu), ..plain })
        }
        w if w.split('#').next() == Some(DISK) => {
            let (disk, busy) = disk_of(w, &s.now.disks)?;
            let heat = disk_of(w, &s.now.disk_temps).map(|d| d.1);
            let temps = s.disk_temps.get_mut(&disk.id).map_or(&[][..], |l| l.make_contiguous());
            card(card::Reading { big: percent(*busy), log: s.disks.get_mut(&disk.id)?.make_contiguous(), warm: warm(heat, temps), ..plain })
        }
        w if w.split('#').next() == Some(DISK_TEMP) => {
            let (disk, c) = disk_of(w, &s.now.disk_temps)?;
            let log = s.disk_temps.get_mut(&disk.id)?.make_contiguous();
            card(card::Reading { big: degrees((*c).into()), hot: hot(*c), heat: Some((degrees, hot_from())), log, ..plain })
        }
        _ => {
            let (c, log) = if widget == CPU_TEMP { (s.now.cpu_temp?, &mut s.cpu_temp) } else { (s.now.gpu_temp?, &mut s.gpu_temp) };
            card(card::Reading { big: degrees(c.into()), hot: hot(c), heat: Some((degrees, hot_from())), log: log.make_contiguous(), ..plain })
        }
    }
}

/// What BatteryHub lists of this add-on (see src/addons/widget.rs).
///
/// # Safety
/// `buf` has room for `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bh_addon_manifest(buf: *mut u8, cap: usize) -> usize {
    const TEXT: &str = r#"{
 "name":"Components","description":"CPU, GPU, RAM, temperatures and network speed on the taskbar","icon":"E950",
 "offers":{"settings":true,"shortcuts":false,"scroll":false,"show":true,"position":true,"lock":true,"hover":true,"click":false,"network":false},
 "settings":[
  {"kind":"toggle","key":"CardTopApps","glyph":"E9D5","name":"Hover card shows the programs using the most","default":0},
  {"kind":"cycle","key":"TemperatureUnit","glyph":"E9CA","name":"Temperature unit","values":[0,1],"names":["°C","°F"],"default":0},
  {"kind":"toggle","key":"SmallUnit","glyph":"E8D2","name":"Smaller, grey °C sign","default":0},
  {"kind":"cycle","key":"HotTemperature","glyph":"E7BA","name":"Turn red from","values":[0,60,65,70,75,80,85,90],"names":["Never"],"suffix":" °C","default":80},
  {"kind":"toggle","key":"Joined","glyph":"E71B","name":"Load and temperature in one widget","default":0},
  {"kind":"cycle","key":"JoinedRing","glyph":"EA3A","name":"In one widget, the ring shows","values":[0,1],"names":["Load","Temperature"],"default":0},
  {"kind":"cycle","key":"SpeedUnit","glyph":"E968","name":"Network speed in","values":[0,1],"names":["Bytes (MB/s)","Bits (Mb/s)"],"default":0},
  {"kind":"cycle","key":"UpdateEvery","glyph":"E916","name":"New values every","values":[2,5,10,30],"suffix":" s","default":2},
  {"kind":"several","key":"Disks","glyph":"EDA2","name":"Disks to show"}],
 "note":"These widgets read the sensors of this PC: processor, graphics card, memory and network. Switch each one on here or in My taskbar.",
 "widgets":[
 {"key":"cpu","name":"CPU","glyph":"E950","section":"Components","card":"sys:cpu","setting":"ShowCpu"},
 {"key":"cpu-temp","name":"CPU temperature","glyph":"E9CA","section":"Components","card":"sys:cpu-temp","setting":"ShowCpuTemp"},
 {"key":"mem","name":"RAM","glyph":"E964","section":"Components","card":"sys:ram","setting":"ShowMem"},
 {"key":"gpu","name":"GPU","glyph":"E7F4","section":"Components","card":"sys:gpu","setting":"ShowGpu"},
 {"key":"gpu-temp","name":"GPU temperature","glyph":"E9CA","section":"Components","card":"sys:gpu-temp","setting":"ShowGpuTemp"},
 {"key":"net","name":"Network","glyph":"E968","section":"Components","card":"sys:net","setting":"ShowNet"},
 {"key":"disk","name":"Disk","glyph":"EDA2","section":"Components","card":"sys:disk","setting":"ShowDisk"},
 {"key":"disk-temp","name":"Disk temperature","glyph":"E9CA","section":"Components","card":"sys:disk-temp","setting":"ShowDiskTemp"}]}"#;
    let n = TEXT.len().min(cap);
    unsafe { std::ptr::copy_nonoverlapping(TEXT.as_ptr(), buf, n) };
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drive(id: &str, system: bool) -> Drive {
        Drive { number: 0, id: id.into(), name: format!("Drive {id}"), system }
    }

    #[test]
    fn a_reading_is_said_in_batteryhubs_protocol() {
        let s = Sample { cpu: Some(12), cpu_temp: Some(85), net: Some((Duration::from_secs(2), (4096, 0))), ..Default::default() };
        assert_eq!(
            readings(&s, false, false, ""),
            concat!(
                r#"{"readings":[{"widget":"cpu","percent":12},{"widget":"cpu-temp","text":"85 °C","label":"CPU","fill":85,"hot":true},"#,
                r#"{"widget":"net","text":"↑ 0 B/s\n↓ 2.0 KB/s","room":["888 MB/s","88.8 MB/s","88,8 MB/s"]}]}"#
            )
        );
        assert_eq!(readings(&Sample::default(), true, false, ""), r#"{"readings":[]}"#);
        let s = Sample { gpu: Some((2, 1, 4)), gpu_temp: Some(42), cpu: Some(6), disks: vec![(drive("a", true), 37)], ..Default::default() };
        assert_eq!(
            readings(&s, true, false, ""),
            concat!(
                r#"{"readings":[{"widget":"cpu","percent":6},{"widget":"gpu","text":"2% 42 °C","fill":2,"hot":false},"#,
                r#"{"widget":"disk","item":"a","name":"Disk (Drive a)","percent":37}]}"#
            )
        );
        let s = Sample { disks: vec![(drive("a", true), 1), (drive("b", false), 2)], ..Default::default() };
        let (one, two) = (r#"{"widget":"disk","item":"a","name":"Disk (Drive a)","percent":1}"#, r#"{"widget":"disk","item":"b","name":"Disk (Drive b)","percent":2}"#);
        assert_eq!(readings(&s, false, false, ""), format!(r#"{{"readings":[{one}]}}"#));
        assert_eq!(readings(&s, false, false, "b"), format!(r#"{{"readings":[{two}]}}"#));
        assert_eq!(readings(&s, false, false, "b,a"), format!(r#"{{"readings":[{one},{two}]}}"#));
        assert_eq!(["disk#a", "disk#b", "disk#X"].map(|w| disk_of(w, &s.disks).map(|d| d.1)), [Some(1), Some(2), None]);
        // Two warm ones are told apart, one alone is just warm; joined they go with the loads.
        let s = Sample { disk_temps: vec![(drive("b", true), 39), (drive("a", false), 46)], ..s };
        let heat = |id: &str, which: &str, c: i32| format!(r#"{{"widget":"disk-temp","item":"{id}","name":"Disk temperature (Drive {id})","text":"{c} °C","label":"DISK{which}","fill":{c},"hot":false}}"#);
        assert_eq!(readings(&s, false, false, "b,a"), format!(r#"{{"readings":[{one},{two},{},{}]}}"#, heat("a", " 1", 46), heat("b", " 2", 39)));
        assert_eq!(readings(&s, false, false, "b"), format!(r#"{{"readings":[{two},{}]}}"#, heat("b", "", 39)));
        // Many disks, some without a sensor: the temperature has the number of its disk's load.
        let many: Vec<_> = (0..20).map(|n| (drive(&format!("{n:02}"), false), n)).collect();
        let warm: Vec<_> = many.iter().filter(|d| d.1 % 2 == 1).cloned().collect();
        assert_eq!(warm.iter().map(|d| number(&many, &warm, &d.0.id).unwrap()).collect::<Vec<_>>(), (1..=10).map(|n| n * 2).collect::<Vec<_>>());
        assert_eq!((number(&[], &warm, "19"), number(&[], &warm[..1], "01")), (Some(10), None));
        assert_eq!(readings(&s, true, false, "b"), r#"{"readings":[{"widget":"disk","item":"b","name":"Disk (Drive b)","text":"2% 39 °C","fill":2,"hot":false}]}"#);
        // The ring of such a one can show the temperature.
        assert_eq!(readings(&s, true, true, "b"), r#"{"readings":[{"widget":"disk","item":"b","name":"Disk (Drive b)","text":"2% 39 °C","fill":2,"hot":false,"ring":{"label":"DISK","fill":39,"hot":false}}]}"#);
    }

    #[test]
    fn what_is_switched_off_is_forgotten() {
        let mut s = Seen::default();
        let want = Wanted { cpu: true, gpu: true, ..Default::default() };
        for p in 0..200 {
            s.take(Sample { cpu: Some(p % 100), gpu: Some((5, 1, 4)), ..Default::default() }, want);
        }
        assert_eq!((s.cpu.len(), s.gpu.back()), (net::LOG_LEN, Some(&5)));
        s.take(Sample::default(), Wanted { gpu: true, ..Default::default() });
        assert!(s.cpu.is_empty() && !s.gpu.is_empty());
    }

    #[test]
    fn each_widget_has_an_icon_and_a_card() {
        assert_eq!(icon_of(CPU_TEMP, true), Icon::Thermometer);
        assert_eq!(icon_of(CPU_TEMP, false), Icon::Cpu);
        assert_eq!(icon_in(GPU, true, 16), icon_in(GPU_TEMP, true, 16));
        assert_ne!(icon_in(GPU, true, 16), icon_in(GPU, false, 16));
        let look = card::Look::new(&[0x202020, 0xffffff, 0x808080, 0x303030, 0x00ff00, 0xff0000, 0x0000ff, 0x404040], false, 1.0).unwrap();
        *seen() = Some(Seen { now: Sample { cpu: Some(4), mem: Some((5, 1 << 30, 8 << 30)), gpu: Some((6, 0, 0)), cpu_temp: Some(50), gpu_temp: Some(51), net: None, disks: vec![(drive("a", true), 7), (drive("D", false), 8)], disk_temps: vec![(drive("a", true), 40)] }, disks: ["a", "D"].map(|d| (d.to_owned(), VecDeque::from([7]))).into(), disk_temps: [("a".to_owned(), VecDeque::from([40]))].into(), ..Default::default() });
        for w in [CPU, MEM, GPU, CPU_TEMP, GPU_TEMP, NET, "disk#a", "disk#D", "disk-temp#a"] {
            assert!(hover(w, "name", &look).is_some_and(|c| c.w > 300 && c.h > 80), "{w}");
        }
        assert!(hover("other", "name", &look).is_some() && hover("disk#X", "name", &look).is_none());
        *seen() = None;
        assert!(hover(CPU, "name", &look).is_none());
    }
}
