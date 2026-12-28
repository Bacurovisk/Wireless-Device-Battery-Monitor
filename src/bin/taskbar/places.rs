//! Where the widgets are, in BatteryHub's own settings: a key each, with the add-on it is of. A place is
//! kept until that add-on is uninstalled or the device deleted. One that is only switched off or away
//! keeps it, and its width too (`AWAY`), so the widgets beside it can close up without losing theirs.
use batteryhub::install::{self, HKCU};
use batteryhub::util::{reg_get_dword, reg_get_string};

const SIDE: &str = "WidgetLeft";
const ADDON: &str = "Addon";
const AWAY: &str = "AwayWidgets";
/// The widget is away and the others were put where they stand now without it: its place takes no room.
const CLOSED: &str = "WidgetClosed";
/// How wide the widget was when its place was saved.
pub(super) const WIDTH: &str = "WidgetWidth";
const NUMBERS: [&str; 6] = [SIDE, "TaskbarOffset", "TaskbarOffsetY", "WidgetFreeX", "WidgetDock", WIDTH];

/// Keeps a place; `values` in the order of `NUMBERS`.
pub(super) fn save(key: &str, values: [u32; 6], addon: Option<&str>) {
    let Some(k) = install::create(HKCU, key) else { return };
    for (name, v) in NUMBERS.into_iter().zip(values) {
        k.set_dword(name, v);
    }
    if let Some(id) = addon {
        k.set_string(ADDON, id);
        super::addon_devices::remember_owner(id);
    }
}

/// Up to 3.1 an add-on kept its widgets' places in its own file: taken over once.
pub(super) fn take_over(key: &str, addon: &str, in_its_file: impl Fn(&str) -> Option<u32>) {
    if reg_get_string(key, ADDON).is_some() {
        return;
    }
    let value = |name: &str| in_its_file(name).or_else(|| reg_get_dword(key, name));
    if value(SIDE).is_some() {
        save(key, NUMBERS.map(|n| value(n).unwrap_or(0)), Some(addon));
    }
}

/// The keys of the widgets' places under `root`, with their add-ons.
pub(super) fn all(root: &str) -> Vec<(String, Option<String>)> {
    let on = install::subkeys(HKCU, &format!("{root}\\Widgets")).into_iter().map(|m| format!("{root}\\Widgets\\{m}\\Sensors"));
    std::iter::once(format!("{root}\\Sensors"))
        .chain(on)
        .flat_map(|s| install::subkeys(HKCU, &s).into_iter().map(move |n| format!("{s}\\{n}")))
        .map(|k| (reg_get_string(&k, ADDON), k))
        .map(|(addon, k)| (k, addon))
        .collect()
}

/// The widget with its place under `key` went from the taskbar, `width` wide (unscaled).
pub(super) fn went(root: &str, key: &str, width: i32) {
    if reg_get_dword(key, SIDE).is_some()
        && let (Some(name), Some(k)) = (key.strip_prefix(root), install::create(HKCU, &format!("{root}\\{AWAY}")))
    {
        k.set_dword(name, width.max(0) as u32);
    }
}

/// Those that went: (key, width).
pub(super) fn away(root: &str) -> Vec<(String, i32)> {
    let all = install::open(HKCU, &format!("{root}\\{AWAY}"), false).map(|k| k.values()).unwrap_or_default();
    all.into_iter().filter_map(|(n, _, v)| Some((format!("{root}{n}"), i32::from_str_radix(v.strip_prefix("0x")?, 16).ok()?))).collect()
}

pub(super) fn closed(key: &str) -> bool {
    reg_get_dword(key, CLOSED) == Some(1)
}

/// Its gap is closed for good, until it is there again.
pub(super) fn close(root: &str, key: &str) {
    back(root, key);
    if reg_get_dword(key, SIDE).is_some()
        && let Some(k) = install::open(HKCU, key, true)
    {
        k.set_dword(CLOSED, 1);
    }
}

/// It is there again.
pub(super) fn back(root: &str, key: &str) {
    if closed(key) {
        batteryhub::util::reg_delete_value(key, CLOSED);
    }
    if let (Some(name), Some(k)) = (key.strip_prefix(root), install::open(HKCU, &format!("{root}\\{AWAY}"), true)) {
        k.delete_value(name);
    }
}

pub(super) fn forget(root: &str, key: &str) {
    back(root, key);
    let _ = install::delete_tree_if_present(HKCU, key);
}

#[cfg(test)]
#[test]
fn a_place_is_kept_until_it_is_forgotten() {
    let root = format!("Software\\BatteryHub-test-places-{}", std::process::id());
    let (load, clock) = (format!("{root}\\Sensors\\load#D"), format!("{root}\\Widgets\\#mon\\Sensors\\clock"));
    // The add-on's own file counts, the first time only.
    take_over(&load, "t-places", |_| None);
    assert!(all(&root).is_empty());
    take_over(&load, "t-places", |n| Some(if n == "WidgetFreeX" { -47i32 as u32 } else { 4 }));
    take_over(&load, "t-places", |_| Some(9));
    assert_eq!((reg_get_dword(&load, "WidgetFreeX"), reg_get_dword(&load, SIDE)), (Some(-47i32 as u32), Some(4)));
    save(&clock, [4, 0, 0, 153, 0, 44], Some("u-places"));
    assert_eq!(all(&root), [(load.clone(), Some("t-places".into())), (clock.clone(), Some("u-places".into()))]);
    // Switched off: only its width is noted. One without a place has none.
    went(&root, &load, 44);
    went(&root, &format!("{root}\\Sensors\\none"), 44);
    assert_eq!(away(&root), [(load.clone(), 44)]);
    assert_eq!(all(&root).len(), 2);
    back(&root, &load);
    assert!(away(&root).is_empty());
    went(&root, &load, 44);
    forget(&root, &load);
    assert!(away(&root).is_empty() && all(&root).len() == 1);
    assert!(install::delete_tree(HKCU, &root));
}
