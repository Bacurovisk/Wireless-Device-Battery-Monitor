//! The battery devices an add-on reads (docs/ADDONS.md, "Support for a device"): it says their
//! levels, and they are devices like those BatteryHub reads itself, with a card, a history and
//! warnings. Nothing of any add-on is in here.
use super::*;
use batteryhub::device::MouseCaps;
use batteryhub::drivers::logitech_mouse::{MAX_STAGES, StageChange, Stages, plan_change};
use batteryhub::drivers::mouse::{ADDON_FAMILY, ADDON_PREFIX as PREFIX, BY_ADDON, ByAddon, CONTROL_APP, CONTROL_MOUSE};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Duration;
use windows::Data::Json::JsonObject;
use windows::core::HSTRING;

/// An add-on said other devices, or other levels.
pub(super) const WM_DEVICES: u32 = WM_APP + 42;
/// An add-on that had read devices is uninstalled.
pub(super) const WM_REMOVED: u32 = WM_APP + 44;

/// More than anyone has; what is over it is left out.
const MOST: u32 = 16;
/// How long an add-on may take to change something on a device.
const PATIENCE: Duration = Duration::from_secs(5);
/// The settings of a mouse beside its DPI, as an add-on names them.
const SETTINGS: [&str; 4] = ["polling", "lift_off", "sleep", "low_battery"];

#[derive(Clone, Default)]
struct Read {
    status: DeviceStatus,
    /// What the settings of the mouse are at now.
    at: Vec<(&'static str, u16)>,
}

static SAID: Mutex<Vec<(String, Vec<Read>)>> = Mutex::new(Vec::new());
static NEWS: Condvar = Condvar::new();
/// The add-ons that something is kept of here: their devices.
static OWNERS: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn said() -> MutexGuard<'static, Vec<(String, Vec<Read>)>> {
    SAID.lock().unwrap_or_else(|e| e.into_inner())
}

fn owners() -> MutexGuard<'static, Vec<String>> {
    OWNERS.lock().unwrap_or_else(|e| e.into_inner())
}

/// The add-on and its own key of the device `key`.
fn owner(key: &str) -> Option<(&str, &str)> {
    key.strip_prefix(PREFIX)?.split_once(':')
}

pub(super) fn start() {
    let _ = BY_ADDON.set(ByAddon { dpi: change_dpi, setting });
    for (key, _) in settings::known(SETTINGS_KEY) {
        remember_owner(owner(&key).map_or("", |o| o.0));
    }
    for (_, addon) in places::all(SETTINGS_KEY) {
        remember_owner(addon.as_deref().unwrap_or(""));
    }
}

/// An add-on that has a device or a widget's place: what is kept of it goes once it is uninstalled.
pub(super) fn remember_owner(id: &str) {
    let mut all = owners();
    if !id.is_empty() && !all.iter().any(|o| o == id) {
        all.push(id.to_owned());
    }
}

/// Whether the add-on is installed. (Its folder: it stays there while the add-on is added again.)
/// No folder of add-ons at all says nothing: a history is not deleted for that.
fn there(id: &str) -> bool {
    // The folder of one of BatteryHub's own stays with the copy that is loaded.
    if batteryhub::addons::OFFICIAL.iter().any(|o| o.id == id) {
        return batteryhub::addons::installed(id) || batteryhub::util::reg_get_dword(SETTINGS_KEY, &format!("Addon.{id}.removed")) != Some(1);
    }
    let all = batteryhub::addons::dir();
    all.join(id).is_dir() || !all.is_dir()
}

/// Looked at every second, for one or two add-ons at most: one that was uninstalled takes what is
/// kept of its devices with it.
pub(super) fn look_for_removed() {
    let mut all = owners();
    let before = all.len();
    all.retain(|id| there(id));
    if all.len() != before {
        drawn::post(WM_REMOVED);
    }
}

/// What a line of the add-on `id` says about devices; true when that is what it is about.
pub(super) fn take_in(id: &str, o: &JsonObject) -> bool {
    let Ok(list) = o.GetNamedArray(&HSTRING::from("devices")) else { return false };
    let mut now: Vec<Read> = Vec::new();
    for d in (0..list.Size().unwrap_or(0).min(MOST)).filter_map(|i| device(id, &list.GetObjectAt(i).ok()?)) {
        if !now.iter().any(|n| n.status.key == d.status.key) {
            now.push(d);
        }
    }
    keep(id, now);
    true
}

/// The add-on ended: nobody reads its devices.
pub(super) fn gone(id: &str) {
    keep(id, Vec::new());
}

fn keep(id: &str, now: Vec<Read>) {
    let mut all = said();
    let was = all.iter().position(|s| s.0 == id).map(|i| all.swap_remove(i).1).unwrap_or_default();
    let what = |l: &[Read]| {
        let of = |d: &DeviceStatus| (d.key.clone(), d.name.clone(), d.via.clone(), d.kind, d.percent, d.charging, d.full, d.asleep, d.connected, d.said_hw);
        l.iter().map(|r| (of(&r.status), r.status.dpi.clone(), r.status.mouse.clone())).collect::<Vec<_>>()
    };
    let other = what(&was) != what(&now);
    if !now.is_empty() {
        remember_owner(id);
        all.push((id.to_owned(), now));
    }
    drop(all);
    NEWS.notify_all();
    if other {
        drawn::post(WM_DEVICES);
    }
}

fn whole(o: &JsonObject, k: &str) -> Option<u16> {
    o.GetNamedNumber(&HSTRING::from(k)).ok().filter(|n| (0.0..=65535.0).contains(n)).map(|n| n.round() as u16)
}

/// The numbers of the list `k`, none of them 0; at most `most`.
fn numbers(o: &JsonObject, k: &str, most: u32) -> Vec<u16> {
    let Ok(list) = o.GetNamedArray(&HSTRING::from(k)) else { return Vec::new() };
    (0..list.Size().unwrap_or(0).min(most)).filter_map(|i| list.GetNumberAt(i).ok()).filter(|n| (1.0..=65535.0).contains(n)).map(|n| n.round() as u16).collect()
}

/// What `"mouse"` says can be set on the mouse, and what it is set to.
fn mouse(o: &JsonObject, name: &str, via: &str) -> (MouseCaps, Option<DpiState>, Vec<(&'static str, u16)>) {
    let part = |k: &str| o.GetNamedObject(&HSTRING::from(k)).ok();
    let control = o.GetNamedString(&HSTRING::from("control")).map(|c| c.to_string()).ok();
    let app = match control.as_deref() {
        Some("app") => Some(true),
        Some("mouse") => Some(false),
        _ => None,
    };
    let mut at: Vec<(&'static str, u16)> = app.map(|a| ("control", if a { CONTROL_APP } else { CONTROL_MOUSE })).into_iter().collect();
    // Shown, but not changed: the add-on says so, or the mouse's own profile is in charge.
    let open = |p: &JsonObject| app != Some(false) && !p.GetNamedBoolean(&HSTRING::from("fixed")).unwrap_or(false);
    let mut caps = MouseCaps { family: ADDON_FAMILY.into(), model: name.into(), connection: via.into(), host_control: app, ..Default::default() };
    let mut dpi = None;
    if let Some(p) = part("dpi") {
        let stages = numbers(&p, "levels", MAX_STAGES as u32);
        let active = whole(&p, "active").map_or(0, usize::from);
        if active < stages.len() {
            dpi = Some(DpiState { active, stages: (1u8..).zip(stages).collect() });
        }
        if let [min, max, step] = numbers(&p, "range", 3)[..]
            && min <= max
        {
            caps.dpi = Some((min, max, step));
            caps.dpi_writable = open(&p);
        }
        caps.dpi_stages_max = whole(&p, "most").filter(|&n| n > 1).map_or(0, |n| n.min(MAX_STAGES as u16) as u8);
    }
    for name in SETTINGS {
        let Some(p) = part(name) else { continue };
        let choices = numbers(&p, "choices", 32);
        if choices.is_empty() || !open(&p) {
            continue;
        }
        at.extend(whole(&p, "now").map(|n| (name, n)));
        match name {
            "polling" => (caps.polling_rates, caps.polling_writable) = (choices, true),
            "lift_off" => caps.lift_off_levels = choices.into_iter().filter(|c| *c <= 3).collect(),
            "sleep" => caps.auto_sleep_timeouts = choices,
            _ => caps.low_battery_thresholds = choices,
        }
    }
    (caps, dpi, at)
}

/// One of the `devices`; none without a key and a name.
fn device(id: &str, o: &JsonObject) -> Option<Read> {
    // Another program says these: no line breaks (the keys are kept in lists), and only so long.
    let text = |k: &str| o.GetNamedString(&HSTRING::from(k)).map(|v| v.to_string().chars().filter(|c| !c.is_control()).take(48).collect::<String>().trim().to_owned()).unwrap_or_default();
    let flag = |k: &str, unsaid: bool| o.GetNamedBoolean(&HSTRING::from(k)).unwrap_or(unsaid);
    let key: String = text("key").chars().filter(|c| c.is_ascii_alphanumeric() || "-_.:".contains(*c)).collect();
    let name = text("name");
    if key.is_empty() || name.is_empty() {
        return None;
    }
    let percent = o.GetNamedNumber(&HSTRING::from("percent")).ok().filter(|p| (0.0..=100.0).contains(p)).map_or(-1, |p| p.round() as i32);
    let power = flag("charging", false);
    // "046D:C543", as Windows writes them.
    let hex = |s: &str| (s.len() == 4).then(|| u16::from_str_radix(s, 16).ok()).flatten();
    let said_hw = text("vid_pid").split_once(':').and_then(|(vid, pid)| Some((hex(vid)?, hex(pid)?)));
    let kind = addon_host::kind_of(&text("kind")).unwrap_or_default();
    let via = text("via");
    let settings = o.GetNamedObject(&HSTRING::from("mouse")).ok().filter(|_| kind == DeviceKind::Mouse).map(|m| mouse(&m, &name, &via));
    let (caps, dpi, at) = settings.map_or((None, None, Vec::new()), |(caps, dpi, at)| (Some(caps), dpi, at));
    let status = DeviceStatus {
        key: format!("{PREFIX}{id}:{key}"),
        name,
        via,
        kind,
        percent,
        charging: power && percent < 100,
        full: power && percent == 100,
        asleep: flag("asleep", false),
        connected: flag("connected", true),
        said_hw,
        mouse: caps,
        dpi,
        ..Default::default()
    };
    Some(Read { status, at })
}

/// `name`, with a note that an add-on reads the device.
fn noted(name: &str) -> String {
    let note = format!("({})", batteryhub::i18n::tr("add-on"));
    if name.to_lowercase().ends_with("(add-on)") || name.ends_with(&note) { name.to_owned() } else { format!("{name} {note}") }
}

/// The devices the add-ons that run say there are.
pub(super) fn all() -> Vec<DeviceStatus> {
    said().iter().flat_map(|s| s.1.iter().map(|r| DeviceStatus { name: noted(&r.status.name), ..r.status.clone() })).collect()
}

fn find<'a>(all: &'a [(String, Vec<Read>)], key: &str) -> Option<&'a Read> {
    all.iter().flat_map(|s| &s.1).find(|r| r.status.key == key)
}

/// Asks the add-on of the device `key` for a change and waits until it says the device `has` it.
fn ask(key: &str, change: &str, has: impl Fn(&Read) -> bool) -> bool {
    let Some((id, own)) = owner(key) else { return false };
    if !addon_host::send_to(id, &format!("device {own} {change}")) {
        return false;
    }
    let (_all, waited) = NEWS.wait_timeout_while(said(), PATIENCE, |all| !find(all, key).is_some_and(&has)).unwrap_or_else(|e| e.into_inner());
    if waited.timed_out() {
        batteryhub::addons::journal::line(id, &format!("asked for \"device {own} {change}\", but the device was not said to have it within {} s", PATIENCE.as_secs()));
    }
    !waited.timed_out()
}

fn change_dpi(key: &str, change: StageChange) -> Option<DpiState> {
    let now = find(&said(), key)?.status.dpi.clone()?;
    let next = plan_change(&Stages { values: now.stages.iter().map(|s| s.1).collect(), default: now.active }, change)?;
    let wanted: Vec<(u8, u16)> = (1u8..).zip(next.values.iter().copied()).collect();
    let levels = next.values.iter().map(u16::to_string).collect::<Vec<_>>().join(",");
    ask(key, &format!("dpi {} {levels}", next.default), |r| {
        // A mouse that does not have a value exactly takes the nearest: then it says others than before.
        r.status.dpi.as_ref().is_some_and(|d| d.active == next.default && (d.stages == wanted || (*d != now && d.stages.len() == wanted.len())))
    })
    .then(|| find(&said(), key)?.status.dpi.clone())
    .flatten()
}

fn setting(key: &str, name: &str, wanted: Option<u16>) -> Option<u16> {
    let now = |r: &Read| r.at.iter().find(|a| a.0 == name).map(|a| a.1);
    let Some(wanted) = wanted else { return now(find(&said(), key)?) };
    let word = match (name, wanted) {
        ("control", CONTROL_APP) => "app".to_owned(),
        ("control", _) => "mouse".to_owned(),
        _ => wanted.to_string(),
    };
    ask(key, &format!("{name} {word}"), |r| now(r) == Some(wanted)).then_some(wanted)
}

impl App {
    /// The add-ons said something else: their devices are read anew, and one that is not said any
    /// more counts as switched off.
    pub(super) fn on_addon_devices(&mut self) {
        let mut fresh = all();
        let away: Vec<DeviceStatus> = self
            .devices
            .iter()
            .filter(|(k, _)| k.starts_with(PREFIX) && !fresh.iter().any(|d| d.key == **k))
            .map(|(_, t)| DeviceStatus { connected: false, ..t.status.clone() })
            .collect();
        fresh.extend(away);
        self.canonicalize(&mut fresh);
        self.keep_other_connections(&mut fresh);
        // Those of an add-on that is switched off or uninstalled leave no gap.
        if self.devices.keys().any(|k| owner(k).is_some_and(|o| !addon_host::enabled(o.0))) {
            self.keeping_rows(|a| a.merge(fresh));
        } else {
            self.merge(fresh);
        }
    }

    /// Forgets the devices of the add-ons that are uninstalled: their entries, names, settings and
    /// measurements.
    pub(super) fn on_addon_removed(&mut self) {
        said().retain(|s| there(&s.0));
        let mut keys: Vec<String> = settings::known(SETTINGS_KEY).into_iter().map(|k| k.0).collect();
        keys.extend(self.history.keys().chain(self.devices.keys()).cloned());
        keys.retain(|k| owner(k).is_some_and(|o| !there(o.0)));
        keys.sort();
        keys.dedup();
        for key in keys {
            // Joined with a device of the user's that no removed add-on reads: they share what was measured.
            if settings::connection_keys(&self.merged, &key).iter().all(|k| owner(k).is_some_and(|o| !there(o.0))) {
                self.forget_device(&key);
            }
        }
        self.forget_places(|_, addon| addon.is_some_and(|id| !there(id)));
    }
}

#[cfg(test)]
#[test]
fn an_add_on_says_the_devices_it_reads() {
    let say = |s: &str| take_in("t", &JsonObject::Parse(&HSTRING::from(s)).unwrap());
    let mine = || all().into_iter().filter(|d| d.key.starts_with("by-addon:t:")).collect::<Vec<_>>();
    assert!(!say(r#"{"text":"23 ms"}"#));
    assert!(say(r#"{"devices":[{"key":"m 1\n","name":"My\nMouse","kind":"mouse","percent":55.4,"charging":true,"via":"2.4 GHz","vid_pid":"046d:C543"},
        {"key":"m1","name":"Again"},{"key":"k","name":"Pad (add-on)","kind":"Controller","percent":101,"vid_pid":"46D:C543"},{"key":"","name":"None"},{"key":"x"}]}"#));
    let d = mine();
    assert_eq!(d.len(), 2);
    assert_eq!((d[0].key.as_str(), d[0].name.as_str(), d[0].kind, d[0].percent, d[0].charging, d[0].full, d[0].connected), ("by-addon:t:m1", "MyMouse (add-on)", DeviceKind::Mouse, 55, true, false, true));
    assert_eq!((d[1].kind, d[1].percent, d[1].name.as_str()), (DeviceKind::Gamepad, -1, "Pad (add-on)"));
    // Its numbers are shown, also in the dashboard, which is another program; BatteryHub's own reads do not use them.
    let there = batteryhub::dashboard::decode_status(&batteryhub::dashboard::encode_live_status(&d[0], "x")).unwrap().0;
    assert_eq!((d[0].hw, d[0].hw_text().as_deref(), there.hw, there.hw_text().as_deref()), (None, Some("046D:C543"), None, Some("046D:C543")));
    assert_eq!(d[1].hw_text(), None);
    // Not among what an add-on shows of itself: it has the settings of a device.
    assert!(!addon_host::is_device_key(&d[0].key) && !d[0].is_system() && d[0].mouse.is_none());
    say(r#"{"devices":[{"key":"m1","name":"M","percent":100,"charging":true}]}"#);
    assert!(mine()[0].full && !mine()[0].charging && mine()[0].kind == DeviceKind::Other);
    gone("t");
    assert!(mine().is_empty());
}

#[cfg(test)]
#[test]
fn an_add_on_says_what_can_be_set_on_its_mouse() {
    use batteryhub::drivers::mouse::{decode_caps, dpi_change_allowed, encode_caps, mouse_profile};
    use batteryhub::drivers::razer::DpiDashboardChange;
    let say = |mouse: &str| {
        let line = format!(r#"{{"devices":[{{"key":"m","name":"M","kind":"Mouse","percent":50,"mouse":{mouse}}}]}}"#);
        assert!(take_in("s", &JsonObject::Parse(&HSTRING::from(line)).unwrap()));
        all().into_iter().find(|d| d.key == "by-addon:s:m").unwrap()
    };
    let rest = r#""polling":{"choices":[500,1000],"now":1000},"lift_off":{"choices":[1,2,9],"now":2},"sleep":{"choices":[60]}"#;
    let d = say(&format!(r#"{{"dpi":{{"levels":[800,1600],"active":1,"range":[100,32000,50],"most":9}},{rest}}}"#));
    let dpi = d.live_mouse_dpi().unwrap().clone();
    assert_eq!((dpi.active, dpi.stages.as_slice(), d.settings_hw()), (1, &[(1, 800), (2, 1600)][..], Some((0, 0))));
    let caps = d.mouse.clone().unwrap();
    // The dashboard is another program: it gets all of it.
    assert_eq!(decode_caps(&encode_caps(&caps)), Some(caps));
    let p = mouse_profile(&d, false);
    assert_eq!((p.polling_rates, p.lift_off_levels, p.auto_sleep_timeouts), (&[500, 1000][..], &[1, 2][..], &[60][..]));
    let allowed = |d: &DeviceStatus, c| dpi_change_allowed(d, c, &dpi);
    assert!(allowed(&d, DpiDashboardChange::Add(400)) && allowed(&d, DpiDashboardChange::Remove(1)) && !allowed(&d, DpiDashboardChange::Add(125)));
    let at = |name| setting("by-addon:s:m", name, None);
    assert_eq!((at("polling"), at("lift_off"), at("sleep"), at("control")), (Some(1000), Some(2), None, None));
    // It does not run: nothing is changed, and nobody waits for it.
    assert_eq!((setting("by-addon:s:m", "polling", Some(500)), change_dpi("by-addon:s:m", StageChange::Select(0))), (None, None));

    // The mouse's own profile is in charge: the levels are shown, not changed.
    let d = say(&format!(r#"{{"control":"mouse","dpi":{{"levels":[800],"range":[100,32000,50]}},{rest}}}"#));
    assert!(d.live_mouse_dpi().is_some() && !allowed(&d, DpiDashboardChange::SetValue { token: 1, value: 400 }));
    assert_eq!((mouse_profile(&d, false).polling_rates.len(), setting(&d.key, "control", None)), (0, Some(CONTROL_MOUSE)));
    // Nonsense is left out, not believed.
    let d = say(r#"{"dpi":{"levels":[0,-5,99999],"active":3,"range":[500,100,50]},"polling":{"choices":"x"}}"#);
    assert!(d.dpi.is_none() && d.mouse.unwrap().dpi.is_none());
    gone("s");
}
