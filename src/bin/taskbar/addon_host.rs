//! Runs the add-ons that are switched on and takes in what they print (docs/ADDONS.md).
use super::*;
use batteryhub::addons::{self, Addon, journal::Fault};
use std::io::{BufRead, Read as _, Write as _};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use windows::Data::Json::JsonObject;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::*;
use windows::core::HSTRING;

pub(super) const KEY: &str = "addons";
/// An add-on that says `"device": true` is one of the devices on the widget, under this key.
const DEVICE_PREFIX: &str = "addon:";

pub(super) fn is_device_key(key: &str) -> bool {
    key.starts_with(DEVICE_PREFIX)
}

/// What the add-on behind a device key says now.
pub(super) fn device_said(key: &str) -> Option<Said> {
    let id = key.strip_prefix(DEVICE_PREFIX)?;
    texts().into_iter().find(|t| t.id == id && t.device)
}

/// How long a widget takes no other click: a burst of them would run into its animation and its add-on.
const CLICK_REST: Duration = Duration::from_millis(300);

/// The widget `key` (on whichever taskbar or window) was clicked just now: this click does not count.
pub(super) fn too_soon(key: &str) -> bool {
    static LAST: Mutex<Option<(String, Instant)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_ref().is_some_and(|l| l.0 == key && l.1.elapsed() < CLICK_REST) {
        return true;
    }
    *last = Some((key.to_owned(), Instant::now()));
    false
}

#[test]
fn a_burst_of_clicks_on_a_widget_counts_once() {
    assert!(!too_soon("a") && too_soon("a") && too_soon("a"));
    // Another widget is not held up, and the first one listens again after its rest.
    assert!(!too_soon("b"));
    std::thread::sleep(CLICK_REST);
    assert!(!too_soon("b"));
}

fn dispatch_click(command: &str, offered: bool, too_soon: impl FnOnce() -> bool, send: impl FnOnce(&str)) -> bool {
    if command.is_empty() || !offered { return false; }
    if !too_soon() { send(command); }
    true
}

#[test]
fn reading_click_requires_an_offered_nonempty_command() {
    let mut sent = Vec::new();
    assert!(dispatch_click("open", true, || false, |s| sent.push(s.to_string())));
    assert!(!dispatch_click("open", false, || false, |s| sent.push(s.to_string())));
    assert!(!dispatch_click("", true, || false, |s| sent.push(s.to_string())));
    assert!(dispatch_click("open", true, || true, |s| sent.push(s.to_string())));
    assert_eq!(sent, ["open"]);
}

/// A click on the device: the add-on gets the command it named. True when it named one.
pub(super) fn device_click(key: &str) -> bool {
    let command = device_said(key).map(|t| (t.id, t.click)).or_else(|| {
        Some((drawn::owner_of_reading(key)?.to_owned(), drawn::reading(key)?.click))
    });
    let Some((id, command)) = command else { return false };
    dispatch_click(&command, addons::widget::manifest(&id).is_some_and(|m| m.offers("click")),
        || too_soon(key), |line| { send_to(&id, line); })
}

/// The add-on whose widget the mouse rests on and that has a wheel in its manifest ("" none).
#[derive(Clone)]
struct WheelConfig { id: String, key: i32, command: String, click: Option<String> }
static WHEEL_CONFIG: Mutex<Option<WheelConfig>> = Mutex::new(None);
static WHEEL_ACTIONS: Mutex<VecDeque<(String, String)>> = Mutex::new(VecDeque::new());
pub(super) const WM_WHEEL_ACTION: u32 = WM_APP + 62;
static WHEEL_ON: AtomicBool = AtomicBool::new(false);
static WHEEL_TAKEN: AtomicBool = AtomicBool::new(false);
static WHEEL_GENERATION: AtomicUsize = AtomicUsize::new(0);
static WHEEL_MAIN: AtomicIsize = AtomicIsize::new(0);
pub(super) const WM_WHEEL_CLEAR: u32 = WM_APP + 61;
#[derive(Clone, Copy)]
struct WheelRegion { window: isize, bounds: RECT }
static WHEEL_REGION: Mutex<Option<WheelRegion>> = Mutex::new(None);

/// Track leave even when the caller will return early without showing a card.
pub(super) fn track_wheel_leave(window: HWND) {
    let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: wheel_leave_flags(), hwndTrack: window, dwHoverTime: 0 };
    let _ = unsafe { TrackMouseEvent(&mut tme) };
}
fn wheel_leave_flags() -> windows::Win32::UI::Input::KeyboardAndMouse::TRACKMOUSEEVENT_FLAGS { TME_LEAVE }

fn in_wheel_region(same_window: bool, point: POINT, bounds: RECT) -> bool {
    same_window && point.x >= bounds.left && point.x < bounds.right && point.y >= bounds.top && point.y < bounds.bottom
}

fn post_wheel_clear() {
    let main = HWND(WHEEL_MAIN.load(Ordering::Relaxed) as *mut _);
    if !main.0.is_null() {
        let _ = unsafe { PostMessageW(Some(main), WM_WHEEL_CLEAR, WPARAM(WHEEL_GENERATION.load(Ordering::Relaxed)), LPARAM(0)) };
    }
}

fn post_wheel_action(id: String, line: String) -> bool {
    let main = HWND(WHEEL_MAIN.load(Ordering::Relaxed) as *mut _);
    if main.0.is_null() { return false; }
    let mut pending = WHEEL_ACTIONS.lock().unwrap_or_else(|e| e.into_inner());
    pending.push_back((id, line));
    if unsafe { PostMessageW(Some(main), WM_WHEEL_ACTION, WPARAM(0), LPARAM(0)) }.is_err() {
        pending.pop_back();
        return false;
    }
    true
}

pub(super) fn run_wheel_action() {
    let next = WHEEL_ACTIONS.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
    if let Some((id, line)) = next { let _ = send_to(&id, &line); }
}

fn wheel_cleanup_due(posted: usize, current: usize, active: bool, pressed: bool) -> bool {
    posted == current && !active && !pressed
}

pub(super) fn clear_stale_wheel(generation: usize) {
    if wheel_cleanup_due(generation, WHEEL_GENERATION.load(Ordering::Relaxed), WHEEL_ON.load(Ordering::Relaxed), WHEEL_TAKEN.load(Ordering::Relaxed)) {
        wheel_target(String::new());
    }
}

#[test]
fn wheel_is_limited_to_its_window_and_widget_part() {
    let r = RECT { left: 10, top: 20, right: 40, bottom: 60 };
    assert!(in_wheel_region(true, POINT { x: 11, y: 21 }, r));
    assert!(!in_wheel_region(true, POINT { x: 40, y: 21 }, r));
    assert!(!in_wheel_region(false, POINT { x: 11, y: 21 }, r));
    assert!(!in_wheel_region(true, POINT { x: 11, y: 60 }, r));
    assert_eq!(wheel_leave_flags(), TME_LEAVE);
    // A missed leave posts cleanup; a newer hover or a captured button-up must survive it.
    assert!(wheel_cleanup_due(3, 3, false, false));
    assert!(!wheel_cleanup_due(3, 4, false, false));
    assert!(!wheel_cleanup_due(3, 3, true, false));
    assert!(!wheel_cleanup_due(3, 3, false, true));
}

/// The mouse rests on the device `key` (an add-on's), or on the widget of the add-on `owner`, or
/// on neither.
pub(super) fn wheel_for(key: Option<&str>, owner: Option<&str>, window: HWND, bounds: RECT, main: HWND) {
    track_wheel_leave(window);
    let id = owner.map(str::to_owned).or_else(|| key.and_then(device_said).map(|t| t.id));
    WHEEL_MAIN.store(main.0 as isize, Ordering::Relaxed);
    *WHEEL_REGION.lock().unwrap_or_else(|e| e.into_inner()) = Some(WheelRegion { window: window.0 as isize, bounds });
    wheel_target(id.unwrap_or_default());
}

thread_local! {
    static WHEEL_HOOK: std::cell::Cell<Option<windows::Win32::UI::WindowsAndMessaging::HHOOK>> = const { std::cell::Cell::new(None) };
}

/// A turn of the wheel over an add-on's device, with the key the user chose for it. True when it
/// was one. Windows hands a wheel turn to the window in focus, and a widget on the taskbar never
/// is: the turn is caught by a hook that only exists while the mouse rests on one.
pub(super) fn device_wheel(key: &str, up: bool) -> bool {
    match device_said(key) {
        Some(t) => wheel(&t.id, up),
        None => false,
    }
}

/// What the add-on's manifest says the wheel does, when the user's key is held.
fn wheel(id: &str, up: bool) -> bool {
    let Some(w) = held_wheel(id) else { return false };
    send_to(id, &format!("{} {}", w.command, if up { 4 } else { -4 }));
    true
}

/// The add-on's wheel, while the key the user chose for it is held.
fn held_wheel(id: &str) -> Option<addons::widget::Wheel> {
    let w = addons::widget::manifest(id)?.wheel?;
    let key = addons::scroll_key(addons::scroll_choice(id, &w.key, w.default))?;
    (unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(key) } < 0).then_some(w)
}

unsafe extern "system" fn wheel_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{CallNextHookEx, MSLLHOOKSTRUCT, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEWHEEL};
    if code >= 0 && wp.0 as u32 == WM_MBUTTONUP && WHEEL_TAKEN.swap(false, Ordering::Relaxed) {
        if !WHEEL_ON.load(Ordering::Relaxed) { post_wheel_clear(); }
        return LRESULT(1);
    }
    if code >= 0 && matches!(wp.0 as u32, WM_MBUTTONDOWN | WM_MOUSEWHEEL) && WHEEL_ON.load(Ordering::Relaxed) {
        let region = *WHEEL_REGION.lock().unwrap_or_else(|e| e.into_inner());
        let point = unsafe { (*(lp.0 as *const MSLLHOOKSTRUCT)).pt };
        let over = region.is_some_and(|region| {
            let window = HWND(region.window as *mut _);
            let same = unsafe { WindowFromPoint(point) == window };
            let mut client = point;
            same && unsafe { ScreenToClient(window, &mut client).as_bool() } && in_wheel_region(true, client, region.bounds)
        });
        if !over {
            WHEEL_ON.store(false, Ordering::Relaxed);
            post_wheel_clear();
            return unsafe { CallNextHookEx(None, code, wp, lp) };
        }
    }
    if code >= 0 && matches!(wp.0 as u32, WM_MBUTTONDOWN | WM_MOUSEWHEEL) && WHEEL_ON.load(Ordering::Relaxed) {
        let config = WHEEL_CONFIG.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(config) = config.filter(|c| unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(c.key) } < 0) {
            let is_press = wp.0 as u32 == WM_MBUTTONDOWN;
            let line = if is_press { config.click } else {
                let delta = (unsafe { (*(lp.0 as *const MSLLHOOKSTRUCT)).mouseData } >> 16) as u16 as i16;
                Some(format!("{} {}", config.command, if delta > 0 { 4 } else { -4 }))
            };
            if line.is_some_and(|line| post_wheel_action(config.id, line)) {
                if is_press { WHEEL_TAKEN.store(true, Ordering::Relaxed); }
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

/// The mouse rests on the widget of the add-on `id` ("" on none): the hook is there only for an
/// add-on with a wheel, and only when the user left a key for it.
pub(super) fn wheel_target(id: String) {
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE_LL};
    WHEEL_GENERATION.fetch_add(1, Ordering::Relaxed);
    let config = (!id.is_empty()).then(|| addons::widget::manifest(&id)?.wheel).flatten().and_then(|w| {
        let key = addons::scroll_key(addons::scroll_choice(&id, &w.key, w.default))?;
        let click = (!w.click.is_empty() && addons::option(&id, &w.click_key, false)).then_some(w.click);
        Some(WheelConfig { id, key, command: w.command, click })
    });
    let wanted = config.is_some();
    *WHEEL_CONFIG.lock().unwrap_or_else(|e| e.into_inner()) = config;
    WHEEL_ON.store(wanted, Ordering::Relaxed);
    WHEEL_HOOK.with(|h| match (wanted, h.get()) {
        (true, None) => {
            if let Ok(hook) = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(wheel_proc), windows::Win32::System::LibraryLoader::GetModuleHandleW(None).ok().map(Into::into), 0) } {
                h.set(Some(hook));
            }
        }
        (false, Some(hook)) if !WHEEL_TAKEN.load(Ordering::Relaxed) => {
            let _ = unsafe { UnhookWindowsHookEx(hook) };
            h.set(None);
        }
        _ => {}
    });
}

/// Translated where the add-on has it.
pub(super) fn said_text(text: &str) -> String {
    text.split(" \u{b7} ").map(tr).collect::<Vec<_>>().join(" \u{b7} ")
}

/// Those that run in processes of their own have to be told the language.
pub(super) fn tell_language() {
    let code = batteryhub::i18n::current();
    // The official ones inside BatteryHub took it when they were asked for their texts.
    for id in addons::ids().iter().filter(|id| addons::isolated(id) || !addons::OFFICIAL.iter().any(|o| o.id == **id)) {
        send_to(id, &format!("lang {code}"));
    }
    // "(add-on)" behind the names of the devices they read.
    drawn::post(addon_devices::WM_DEVICES);
}

/// Whether the add-on is installed and switched on.
pub(super) fn enabled(id: &str) -> bool {
    addons::ids().iter().any(|i| i == id) && addons::is_on(id)
}

/// The kind of device an add-on says it is, by its English name.
pub(super) fn kind_of(name: &str) -> Option<DeviceKind> {
    use DeviceKind::*;
    [Mouse, Headset, Keyboard, Gamepad, Phone, Microphone, Earbuds, Speaker].into_iter().find(|k| k.label_en().eq_ignore_ascii_case(name))
}

fn device_status(t: &Said) -> DeviceStatus {
    DeviceStatus {
        key: format!("{DEVICE_PREFIX}{}", t.id),
        name: format!("{} \u{b7} {}", said_text(&t.name), tr("add-on")),
        kind: kind_of(&t.kind).unwrap_or(DeviceKind::Speaker),
        connected: true,
        percent: -1,
        level_text: said_text(&t.hover),
        ..Default::default()
    }
}

/// The add-ons' devices among the devices (the default) ...
pub(super) fn devices_with_devices() -> Vec<DeviceStatus> {
    texts().iter().filter(|t| t.device && !on_their_own(&t.id)).map(device_status).collect()
}

/// ... or as widgets of their own.
pub(super) fn devices_on_their_own() -> Vec<DeviceStatus> {
    texts().iter().filter(|t| t.device && on_their_own(&t.id)).map(device_status).collect()
}

/// The add-ons whose devices are widgets of their own (their `attach` setting is off).
static ALONE: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn on_their_own(id: &str) -> bool {
    ALONE.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|a| a == id)
}

/// Looks at every add-on's `attach` setting; true when one changed.
fn look_at_attach() -> bool {
    let alone: Vec<String> = addons::ids().into_iter().filter(|id| addons::widget::manifest(id).and_then(|m| m.attach).is_some_and(|(k, d)| !addons::option(id, &k, d))).collect();
    std::mem::replace(&mut *ALONE.lock().unwrap_or_else(|e| e.into_inner()), alone.clone()) != alone
}

/// What a text add-on says now.
#[derive(Clone, Default, PartialEq)]
pub(super) struct Said {
    pub id: String,
    pub label: String,
    pub text: String,
    /// A character of Segoe Fluent Icons and its colour (none: the text's).
    pub icon: Option<(char, Option<u32>)>,
    /// The add-on is one of the devices (a widget of its own, with a hover card).
    pub device: bool,
    pub name: String,
    pub kind: String,
    /// What the hover card says.
    pub hover: String,
    /// The command a click sends, and the command a turn of the wheel sends ("volume 4").
    pub click: String,
    pub wheel: String,
    /// Another icon and the red colour while `alt` (muted, off).
    pub alt_icon: Option<char>,
    pub alt: bool,
    /// 0 to 100: the ring around the icon, and the percentage beside it.
    pub fill: Option<i32>,
}

static TEXTS: Mutex<Vec<Said>> = Mutex::new(Vec::new());
/// Where a running add-on takes its commands.
enum Input {
    Pipe(ChildStdin),
    Thread(Sender<String>),
}

/// The running add-ons' inputs.
static INPUTS: Mutex<Vec<(String, Input)>> = Mutex::new(Vec::new());

fn inputs() -> std::sync::MutexGuard<'static, Vec<(String, Input)>> {
    INPUTS.lock().unwrap_or_else(|e| e.into_inner())
}

enum Running {
    Process { child: Child, job: isize, isolated: bool, stamp: u64 },
    Thread { stop: Arc<AtomicBool>, stamp: u64, thread: std::thread::JoinHandle<()> },
}

impl Running {
    /// None while it runs; else how it ended.
    fn ended(&mut self) -> Option<String> {
        match self {
            Running::Process { child, .. } => match child.try_wait() {
                Ok(None) => None,
                Ok(Some(s)) => Some(s.code().map_or_else(|| "no exit code".to_owned(), |c| format!("exit code {c} (0x{:08X})", c as u32))),
                Err(e) => Some(e.to_string()),
            },
            Running::Thread { thread, .. } => thread.is_finished().then(|| "its code returned".to_owned()),
        }
    }

    fn stamp(&self) -> u64 {
        match self {
            Running::Process { stamp, .. } | Running::Thread { stamp, .. } => *stamp,
        }
    }

    fn isolated(&self) -> bool {
        matches!(self, Running::Process { isolated: true, .. })
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        match self {
            Running::Process { child, job, .. } => {
                // The job takes what the add-on started with it.
                unsafe {
                    let job = HANDLE(*job as *mut _);
                    let _ = TerminateJobObject(job, 0);
                    let _ = CloseHandle(job);
                }
                let _ = child.kill();
                let _ = child.wait();
            }
            Running::Thread { stop, .. } => stop.store(true, Ordering::Relaxed),
        }
    }
}

/// A line for the add-on's own log, of what it printed: at most 120 a minute from one add-on.
fn journal(id: &str, msg: &str) {
    static COUNT: Mutex<Vec<(String, Instant, u32)>> = Mutex::new(Vec::new());
    let mut all = COUNT.lock().unwrap_or_else(|e| e.into_inner());
    let at = all.iter().position(|c| c.0 == id).unwrap_or_else(|| {
        all.push((id.to_owned(), Instant::now(), 0));
        all.len() - 1
    });
    if all[at].1.elapsed().as_secs() >= 60 {
        (all[at].1, all[at].2) = (Instant::now(), 0);
    }
    all[at].2 += 1;
    match all[at].2 {
        0..=120 => addons::journal::line(id, &msg.chars().take(1000).collect::<String>()),
        121 => addons::journal::line(id, "more than 120 lines in a minute: the rest of this minute is left out"),
        _ => {}
    }
}

/// One line of what the add-on `id` says.
fn take_in(id: &str, line: &str) {
    let Ok(o) = JsonObject::Parse(&HSTRING::from(line.trim_start_matches('\u{feff}').trim())) else {
        if !line.trim().is_empty() {
            journal(id, &format!("not a JSON line, left out: {}", line.trim()));
        }
        return;
    };
    let text = |k: &str| o.GetNamedString(&HSTRING::from(k)).map(|v| v.to_string()).unwrap_or_default();
    if addon_devices::take_in(id, &o) || drawn::take_in(id, &o) {
        return;
    }
    // {"log":"..."}: a line for BatteryHub's log (at most 30 a minute from one add-on).
    let note = text("log");
    if !note.is_empty() {
        journal(id, &note);
        static COUNT: Mutex<Vec<(String, Instant, u32)>> = Mutex::new(Vec::new());
        let mut all = COUNT.lock().unwrap_or_else(|e| e.into_inner());
        let at = match all.iter().position(|c| c.0 == id) {
            Some(i) => i,
            None => {
                all.push((id.to_owned(), Instant::now(), 0));
                all.len() - 1
            }
        };
        if all[at].1.elapsed().as_secs() >= 60 {
            all[at].1 = Instant::now();
            all[at].2 = 0;
        }
        if all[at].2 < 30 {
            all[at].2 += 1;
            batteryhub::applog::info("add-on", &format!("{id}: {}", note.chars().take(300).collect::<String>()));
        }
        return;
    }
    let short = |k: &str| text(k).chars().take(24).collect::<String>();
    let hex = |k: &str| u32::from_str_radix(&text(k), 16).ok();
    let icon = hex("icon").and_then(char::from_u32).map(|c| (c, hex("color")));
    let flag = |k: &str| o.GetNamedBoolean(&HSTRING::from(k)).unwrap_or(false);
    said(Said {
        id: id.to_owned(),
        label: short("label"),
        text: short("text"),
        icon,
        device: flag("device"),
        name: short("name"),
        kind: short("kind"),
        hover: text("hover").chars().take(60).collect(),
        click: short("click"),
        wheel: short("wheel"),
        alt_icon: hex("alt_icon").and_then(char::from_u32),
        alt: flag("alt"),
        fill: o.GetNamedNumber(&HSTRING::from("fill")).ok().map(|v| v.round().clamp(0.0, 100.0) as i32),
    });
}

fn register(id: &str, input: Input) {
    let mut all = inputs();
    all.retain(|i| i.0 != id);
    all.push((id.to_owned(), input));
}

fn spawn(a: &Addon) -> Result<Running, Fault> {
    let failed = |e: std::io::Error| Fault::new("A201", e.to_string());
    let official = addons::OFFICIAL.iter().any(|o| o.id == a.id);
    let isolated = official && addons::isolated(&a.id);
    if official && !isolated {
        let (to, commands) = channel();
        register(&a.id, Input::Thread(to));
        let stop = Arc::new(AtomicBool::new(false));
        let (id, stopped) = (a.id.clone(), stop.clone());
        let thread = std::thread::Builder::new().name(format!("addon-{id}")).spawn(move || {
            official::run(&id, commands, |line| {
                if stopped.load(Ordering::Relaxed) {
                    return false;
                }
                take_in(&id, line);
                true
            });
        }).map_err(failed)?;
        return Ok(Running::Thread { stop, stamp: addons::stamp(&a.id), thread });
    }
    let folder = addons::dir().join(&a.id);
    // Before it starts: a file that changes from now on is another one.
    let stamp = addons::stamp(&a.id);
    let mut cmd = if official {
        let mut cmd = Command::new(std::env::current_exe().map_err(failed)?);
        cmd.args(["--addon", &a.id]);
        cmd
    } else {
        // Its own file, or an interpreter running its own file: never another program with
        // arguments of its own (a manifest that says "powershell -enc ..." is not run).
        let own = folder.join(&a.run[0]);
        let plain = |n: &str| !n.is_empty() && !n.contains(['\\', '/', ':']) && !n.starts_with('.');
        let program: std::path::PathBuf = if plain(&a.run[0]) && own.is_file() {
            own
        } else if ["python", "python3", "pythonw", "py", "node"].contains(&a.run[0].to_lowercase().trim_end_matches(".exe")) && a.run.get(1).is_some_and(|f| plain(f) && folder.join(f).is_file()) {
            a.run[0].clone().into()
        } else {
            return Err(Fault::new("A203", a.run.join(" ")));
        };
        let mut cmd = Command::new(program);
        cmd.args(&a.run[1..]).current_dir(&folder);
        cmd
    };
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(0x0800_0000);
    let mut child = cmd.spawn().map_err(failed)?;
    // Closed with this process: the add-on ends when BatteryHub does, however that happens.
    let job = unsafe {
        let job = CreateJobObjectW(None, None).unwrap_or_default();
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let _ = SetInformationJobObject(job, JobObjectExtendedLimitInformation, &info as *const _ as *const _, size_of_val(&info) as u32);
        let _ = AssignProcessToJobObject(job, HANDLE(child.as_raw_handle()));
        job.0 as isize
    };
    if let Some(stdin) = child.stdin.take() {
        register(&a.id, Input::Pipe(stdin));
    }
    // What it complains about (a script's error with the line it is on) goes to its log.
    if let Some(err) = child.stderr.take() {
        let id = a.id.clone();
        std::thread::spawn(move || {
            let mut err = std::io::BufReader::new(err);
            let mut line = Vec::new();
            while (&mut err).take(8192).read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
                journal(&id, &format!("stderr: {}", String::from_utf8_lossy(&line).trim_end()));
                line.clear();
            }
        });
    }
    if let Some(out) = child.stdout.take() {
        let id = a.id.clone();
        std::thread::spawn(move || {
            let mut out = std::io::BufReader::new(out);
            let mut line = Vec::new();
            loop {
                line.clear();
                match (&mut out).take(65_536).read_until(b'\n', &mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => take_in(&id, &String::from_utf8_lossy(&line)),
                }
            }
        });
    }
    Ok(Running::Process { child, job, isolated, stamp })
}

/// A `WM_VALUE` is on its way: more values until it is read need no other.
pub(super) static VALUE_ASKED: AtomicBool = AtomicBool::new(false);

/// Only what the device shows is another (its level, its words, muted): not what it is.
fn only_its_value(was: &Said, now: &Said) -> bool {
    now.device && *now == Said { hover: now.hover.clone(), fill: now.fill, alt: now.alt, ..was.clone() } && was.fill.is_some() == now.fill.is_some()
}

#[test]
fn a_volume_moves_nothing_on_the_taskbar() {
    let was = Said { id: "m".into(), device: true, fill: Some(40), hover: "40".into(), ..Default::default() };
    assert!(only_its_value(&was, &Said { fill: Some(44), hover: "44".into(), alt: true, ..was.clone() }));
    // Another name, or no level any more: it is laid out again.
    assert!(!only_its_value(&was, &Said { name: "Other".into(), ..was.clone() }));
    assert!(!only_its_value(&was, &Said { fill: None, ..was.clone() }));
}

#[test]
fn an_icon_takes_no_room_for_the_other_one() {
    let mic = |id: &str, alt_icon| Said { id: id.into(), device: true, icon: Some(('\u{E720}', None)), alt_icon, ..Default::default() };
    TEXTS.lock().unwrap().extend([mic("mic-test", Some('\u{F781}')), mic("plain-test", None)]);
    let mut app = App::default();
    let mut width = |id: &str| {
        let d = DeviceStatus { key: format!("{DEVICE_PREFIX}{id}"), connected: true, percent: -1, ..Default::default() };
        let item = Item { key: d.key.clone(), dev: Some(d), vis: Some(0), f: 1.0, p: 1.0 };
        app.pieces(&[item], 1.0, false)[0].m.w
    };
    assert_eq!(width("mic-test"), width("plain-test"));
}

fn said(now: Said) {
    let mut value = false;
    let changed = {
        let mut all = TEXTS.lock().unwrap_or_else(|e| e.into_inner());
        let at = all.iter().position(|t| t.id == now.id);
        let empty = now.text.is_empty() && now.icon.is_none();
        match at {
            Some(i) if empty => {
                all.remove(i);
                true
            }
            Some(i) if all[i] != now => {
                value = only_its_value(&all[i], &now);
                all[i] = now;
                true
            }
            None if !empty => {
                all.push(now);
                all.sort_by(|a, b| a.id.cmp(&b.id));
                true
            }
            _ => false,
        }
    };
    if value {
        // Turned quickly it says many: the whole taskbar was laid out again for each of them.
        if !VALUE_ASKED.swap(true, Ordering::Relaxed) {
            drawn::post(drawn::WM_VALUE);
        }
    } else if changed {
        drawn::changed();
    }
}

fn write(to: &mut Input, line: &str) {
    match to {
        Input::Pipe(to) => drop(writeln!(to, "{line}").and_then(|_| to.flush())),
        Input::Thread(to) => drop(to.send(line.to_owned())),
    }
}

/// The add-on runs now: it can be told to keep something.
pub(super) fn runs(id: &str) -> bool {
    inputs().iter().any(|i| i.0 == id)
}

/// True when the add-on runs and was handed the line.
pub(super) fn send_to(id: &str, line: &str) -> bool {
    match inputs().iter_mut().find(|i| i.0 == id) {
        Some(to) => {
            write(&mut to.1, line);
            true
        }
        None => false,
    }
}

/// An add-on started: it knows where its widgets are, so their places are looked up again.
pub(super) static LAYOUTS: AtomicBool = AtomicBool::new(false);

/// The official add-ons as the host runs them.
fn official_addons() -> impl Iterator<Item = Addon> {
    addons::OFFICIAL.iter().filter(|o| addons::installed(o.id)).map(|o| Addon { id: o.id.into(), name: String::new(), description: String::new(), draws: false, run: Vec::new() })
}

/// The add-ons' keyboard shortcuts, on a thread of their own: Windows sends a hotkey to the thread
/// that registered it.
fn shortcuts() {
    use windows::Win32::UI::Input::KeyboardAndMouse::{HOT_KEY_MODIFIERS, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey};
    std::thread::spawn(|| {
        let mut held: Vec<u32> = Vec::new();
        // None: not looked yet, and the settings can still hold what an earlier run said.
        let mut told: Vec<Option<bool>> = Vec::new();
        let mut looked: Option<Instant> = None;
        loop {
            if looked.is_none_or(|t| t.elapsed().as_millis() >= 700) {
                looked = Some(Instant::now());
                let paused = addons::capturing();
                let actions = addons::actions();
                held.resize(actions.len(), 0);
                told.resize(actions.len(), None);
                for (i, held) in held.iter_mut().enumerate() {
                    let running = inputs().iter().any(|x| x.0 == actions[i].addon);
                    let want = if paused || !running { 0 } else { addons::shortcut(i) };
                    if want != *held {
                        unsafe {
                            if *held != 0 {
                                let _ = UnregisterHotKey(None, i as i32 + 1);
                            }
                            // Taken by another program: tried again at the next look.
                            *held = if want != 0 && RegisterHotKey(None, i as i32 + 1, HOT_KEY_MODIFIERS(want >> 16) | MOD_NOREPEAT, want & 0xFFFF).is_ok() { want } else { 0 };
                            // The settings say so when another program has the keys.
                            let taken = want != 0 && *held == 0;
                            if told[i] != Some(taken) {
                                told[i] = Some(taken);
                                addons::set_shortcut_taken(i, taken);
                            }
                        }
                    }
                }
            }
            let mut msg = MSG::default();
            while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
                if msg.message == WM_HOTKEY
                    && let Some(a) = addons::actions().get(msg.wParam.0.wrapping_sub(1))
                {
                    send_to(&a.addon, &a.command);
                }
            }
            // Asleep until a shortcut is pressed or it is time to look at the settings again.
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::MsgWaitForMultipleObjects(None, false, 700, windows::Win32::UI::WindowsAndMessaging::QS_ALLINPUT);
            }
        }
    });
}

/// What the add-ons without a place of their own say: they share one widget, without those the
/// user does not want on it.
pub(super) fn other_texts() -> Vec<Said> {
    let mut all = texts();
    all.retain(|t| !t.device && !addons::hidden(&t.id));
    all
}

pub(super) fn texts() -> Vec<Said> {
    TEXTS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The text add-ons' entry among the sensors' ones, while one of them says something.
pub(super) fn reading() -> Option<DeviceStatus> {
    (!other_texts().is_empty()).then(|| DeviceStatus { key: KEY.into(), name: tr("Add-ons"), kind: DeviceKind::Speaker, connected: true, percent: -1, ..Default::default() })
}

/// Whether the files of an add-on that is not BatteryHub's are those the user accepted. Not: it
/// is switched off and the user is told once (a file changed behind their back).
fn untouched(id: &str) -> bool {
    if addons::unofficial::trusted(id) {
        return true;
    }
    static TOLD: Mutex<Vec<String>> = Mutex::new(Vec::new());
    if addons::is_on(id) {
        batteryhub::applog::warn("add-ons", &format!("{id}: its files are not those the user accepted; switched off"));
        addons::set_on(id, false);
        addons::journal::set_fault(id, Some(&Fault::new("A202", "")));
        let mut told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
        if !told.iter().any(|t| t == id) {
            told.push(id.to_owned());
            let text = format!("{}\n\n{id}", batteryhub::i18n::tr("The files of this add-on are not those you accepted (changed since, or never accepted). It was switched off. Switch it on again in the Add-ons page only if you trust it."));
            std::thread::spawn(move || {
                let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
                let title: Vec<u16> = "BatteryHub".encode_utf16().chain([0]).collect();
                unsafe {
                    windows::Win32::UI::WindowsAndMessaging::MessageBoxW(None, windows::core::PCWSTR(wide.as_ptr()), windows::core::PCWSTR(title.as_ptr()), windows::Win32::UI::WindowsAndMessaging::MB_ICONWARNING | windows::Win32::UI::WindowsAndMessaging::MB_SYSTEMMODAL);
                }
            });
        }
    }
    false
}

/// The thread that keeps the running programs in step with the switches.
pub(super) fn start() {
    addon_devices::start();
    look_at_attach();
    shortcuts();
    {
        let list: Vec<String> = addons::OFFICIAL.iter().map(|o| format!("{} {}", o.id, if !addons::installed(o.id) { "not installed" } else if addons::is_on(o.id) { "on" } else { "off" })).collect();
        let others: Vec<String> = addons::list().iter().map(|a| format!("{} {}{}", a.id, if addons::is_on(&a.id) { "on" } else { "off" }, if addons::unofficial::trusted(&a.id) { "" } else { ", not accepted" })).collect();
        batteryhub::applog::info("add-ons", &format!("official: {}; others: {}", list.join(", "), if others.is_empty() { "none".into() } else { others.join(", ") }));
    }
    std::thread::spawn(addons::update_all);
    // A newer version of an add-on from GitHub is never installed by itself: the user is warned
    // (once per version) and decides.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(6));
        for (_, name, link) in addons::unofficial::changed_upstream() {
            let text = format!("{name}\n{link}\n\n{}", batteryhub::i18n::tr("The files of this add-on on GitHub are different from the ones installed. Nothing was changed. A new version runs new code on your PC with your rights: read it before you install it again."));
            let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
            let title: Vec<u16> = "BatteryHub".encode_utf16().chain([0]).collect();
            unsafe {
                windows::Win32::UI::WindowsAndMessaging::MessageBoxW(None, windows::core::PCWSTR(wide.as_ptr()), windows::core::PCWSTR(title.as_ptr()), windows::Win32::UI::WindowsAndMessaging::MB_ICONWARNING);
            }
        }
    });
    std::thread::spawn(|| {
        let mut running: HashMap<String, Running> = HashMap::new();
        let mut ended: HashMap<String, Instant> = HashMap::new();
        let mut since: HashMap<String, Instant> = HashMap::new();
        // After the devices' widget, not with it: the start took twice as much at once.
        std::thread::sleep(Duration::from_millis(700));
        batteryhub::i18n::WITH_ADDONS.store(true, Ordering::Relaxed);
        // Those that are switched off have names in the menus too.
        batteryhub::i18n::set_language(&batteryhub::i18n::current());
        loop {
            let want: Vec<Addon> = official_addons().chain(addons::list().into_iter().filter(|a| untouched(&a.id))).filter(|a| addons::is_on(&a.id)).collect();
            running.retain(|id, r| {
                let official = addons::OFFICIAL.iter().any(|o| o.id == id);
                // Isolation switched: stopped here, started again the other way.
                let wanted = want.iter().any(|a| &a.id == id) && addons::stamp(id) == r.stamp() && (!official || addons::isolated(id) == r.isolated());
                let end = r.ended();
                let alive = end.is_none();
                if let Some(how) = end.filter(|_| wanted) {
                    let ran = since.get(id).map_or(0, |t| t.elapsed().as_secs());
                    batteryhub::applog::warn("add-ons", &format!("{id} ended by itself after {ran} s ({how}); it is started again in a few seconds"));
                    addons::journal::line(id, &format!("ended by itself after {ran} s: {how}; started again in 5 s"));
                    // A file that would not load has said so already.
                    if addons::journal::fault(id).is_none_or(|f| f.code != "A201") {
                        addons::journal::set_fault(id, Some(&Fault::new("A301", how)));
                    }
                    ended.insert(id.clone(), Instant::now());
                } else if !wanted {
                    addons::journal::line(id, "stopped by BatteryHub (switched off, uninstalled, or a new file)");
                }
                if !wanted || !alive {
                    said(Said { id: id.clone(), ..Default::default() });
                    drawn::gone(id);
                    addon_devices::gone(id);
                    inputs().retain(|i| &i.0 != id);
                }
                wanted && alive
            });
            addon_devices::look_for_removed();
            // Half a minute without trouble: what was wrong is over.
            for id in running.keys().filter(|id| since.get(*id).is_some_and(|t| (30..35).contains(&t.elapsed().as_secs()))) {
                addons::journal::set_fault(id, None);
            }
            let starts: Vec<&Addon> = want.iter().filter(|a| !running.contains_key(&a.id) && ended.get(&a.id).is_none_or(|t| t.elapsed().as_secs() >= 5)).collect();
            // Another program (the dashboard) may have put the file there a moment ago. The widgets are
            // known before the add-on runs: what it says of one that is not known is dropped.
            starts.iter().for_each(|a| addons::look_again(&a.id));
            let on = addons::ids().into_iter().filter(|id| addons::is_on(id)).collect();
            if look_at_attach() | drawn::known(drawn::of_manifests(on)) | drawn::look_at_switches() {
                drawn::changed();
            }
            for (i, a) in starts.into_iter().enumerate() {
                // One after another: all at once they took a tenth of a processor for a moment.
                if i > 0 {
                    drawn::frames(Instant::now() + Duration::from_millis(400), paused_for_game());
                }
                // Nothing is started with a manifest that leaves something open.
                match addons::widget::check(&a.id).and_then(|_| spawn(a)) {
                    Ok(r) => {
                        batteryhub::applog::info("add-ons", &format!("{} started", a.id));
                        let how = match &r {
                            Running::Thread { .. } => "inside BatteryHub".to_owned(),
                            Running::Process { child, isolated, .. } => format!("as a program, pid {}{}", child.id(), if *isolated { ", isolated" } else { "" }),
                        };
                        addons::journal::line(&a.id, &format!("started {how}, BatteryHub {}", batteryhub::install::version_label()));
                        since.insert(a.id.clone(), Instant::now());
                        running.insert(a.id.clone(), r);
                        LAYOUTS.store(true, Ordering::Relaxed);
                        // Its texts come with it; in a process of its own it is told the language.
                        batteryhub::i18n::set_language(&batteryhub::i18n::current());
                        send_to(&a.id, &format!("lang {}", batteryhub::i18n::current()));
                        if a.draws {
                            drawn::say_values(&a.id);
                        }
                        drawn::changed();
                    }
                    Err(f) => {
                        addons::journal::set_fault(&a.id, Some(&f));
                        ended.insert(a.id.clone(), Instant::now());
                    }
                }
            }
            // Until the next look the widgets on the taskbars get their frames.
            drawn::frames(Instant::now() + Duration::from_secs(1), paused_for_game());
        }
    });
}
