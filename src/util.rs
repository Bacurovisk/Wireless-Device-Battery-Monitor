//! Small helpers shared by drivers and the UI (port of the helpers at the end of hid.cpp).
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME, REG_NOTIFY_THREAD_AGNOSTIC, REG_SZ, RRF_RT_REG_SZ, RegCloseKey, RegDeleteKeyValueW, RegGetValueW,
    RegNotifyChangeKeyValue, RegOpenKeyExW, RegSetKeyValueW,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::core::{HSTRING, PCWSTR};

use crate::device::DeviceKind;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn hex4(v: u16) -> String {
    format!("{v:04X}")
}

pub fn clamp100(v: i32) -> i32 {
    v.clamp(0, 100)
}

/// Linear map lo..hi -> 0..100, clamped.
pub fn map_to_100(v: i32, lo: i32, hi: i32) -> i32 {
    if hi <= lo {
        return clamp100(v);
    }
    clamp100((v - lo) * 100 / (hi - lo))
}

/// Piecewise-linear interpolation through (mv[i], pct[i]); tables sorted by descending voltage.
pub fn interpolate(mv: i32, mv_table: &[i32], pct_table: &[i32]) -> i32 {
    if mv >= mv_table[0] {
        return pct_table[0];
    }
    for i in 1..mv_table.len() {
        if mv >= mv_table[i] {
            let span = (mv_table[i - 1] - mv_table[i]).max(1);
            return pct_table[i] + (pct_table[i - 1] - pct_table[i]) * (mv - mv_table[i]) / span;
        }
    }
    *pct_table.last().unwrap()
}

pub fn guess_kind(name: &str) -> DeviceKind {
    let n = name.to_lowercase();
    let has = |s: &str| n.contains(s);
    if has("mouse") || has("mice") || has("trackball") {
        return DeviceKind::Mouse;
    }
    if has("keyboard") || has("keys") {
        return DeviceKind::Keyboard;
    }
    if has("controller") || has("gamepad") || has("xbox") || has("dualsense") || has("dualshock") || has("joy-con") {
        return DeviceKind::Gamepad;
    }
    // In-ear: two buds (AirPods Max and other over-ear "pods" are headsets).
    if !has("max") && ["buds", "pods", "wf-", "earphone", "in-ear"].iter().any(|s| has(s)) {
        return DeviceKind::Earbuds;
    }
    if has("speaker") || has("głośnik") {
        return DeviceKind::Speaker;
    }
    if ["head", "buds", "pods", "ear", "wh-", "wf-", "audio", "arctis", "cloud", "void", "virtuoso"].iter().any(|s| has(s)) {
        return DeviceKind::Headset;
    }
    DeviceKind::Other
}

/// Simple deadline helper replacing the GetTickCount64 loops of the original.
pub struct Deadline(Instant);

impl Deadline {
    pub fn in_ms(ms: u64) -> Self {
        Self(Instant::now() + Duration::from_millis(ms))
    }
    pub fn left_ms(&self) -> u32 {
        self.0.saturating_duration_since(Instant::now()).as_millis() as u32
    }
    pub fn passed(&self) -> bool {
        Instant::now() >= self.0
    }
}

pub fn sleep_ms(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

/// Diagnostic line in `%TEMP%\bh2.log`, only when BatteryHub runs with the BH_DEBUG environment
/// variable set (the same file the taskbar program logs to).
/// BH_DEBUG is set (debug_log writes).
pub fn debug_on() -> bool {
    std::env::var_os("BH_DEBUG").is_some()
}

pub fn debug_log(msg: impl FnOnce() -> String) {
    if std::env::var_os("BH_DEBUG").is_some() {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(std::env::temp_dir().join("bh2.log")) {
            let _ = writeln!(f, "{}", msg());
        }
    }
}

/// FNV-1a over a string (used for keys that must stay stable but short).
pub fn fnv1a(s: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for ch in s.encode_utf16() {
        h ^= ch as u32;
        h = h.wrapping_mul(16777619);
    }
    h
}

// ---- registry (HKCU) ---------------------------------------------------------------------------

/// The settings are read once and then answered from memory: Windows says when anything under
/// `KEPT_ROOT` changes, whoever changed it, and only then are they read again.
const KEPT_ROOT: &str = r"Software\BatteryHub";

#[derive(Default)]
struct Kept {
    /// The key that is watched, and the event its next change sets.
    watch: Option<(HKEY, HANDLE)>,
    numbers: HashMap<(String, String), Option<u32>>,
    texts: HashMap<(String, String), Option<String>>,
    any: HashMap<(String, String), Option<String>>,
}
// The two handles are used under the lock only.
unsafe impl Send for Kept {}
static KEPT: LazyLock<Mutex<Kept>> = LazyLock::new(Default::default);

impl Kept {
    /// Whether what is in memory still holds; forgets it otherwise. False: nothing can be kept.
    fn holds(&mut self) -> bool {
        unsafe {
            if let Some((_, changed)) = self.watch
                && WaitForSingleObject(changed, 0) != WAIT_OBJECT_0
            {
                return true;
            }
            (self.numbers, self.texts, self.any) = Default::default();
            let (key, changed) = match self.watch.take() {
                Some(w) => w,
                None => {
                    let mut key = HKEY::default();
                    if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(KEPT_ROOT), None, KEY_NOTIFY, &mut key).is_err() {
                        return false; // not there yet
                    }
                    let Ok(changed) = CreateEventW(None, false, false, None) else {
                        let _ = RegCloseKey(key);
                        return false;
                    };
                    (key, changed)
                }
            };
            // Asked for before the values are read, so no change falls in between.
            let what = REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_THREAD_AGNOSTIC;
            if RegNotifyChangeKeyValue(key, true, what, Some(changed), true).is_err() {
                // The key was deleted.
                let _ = (RegCloseKey(key), CloseHandle(changed));
                return false;
            }
            self.watch = Some((key, changed));
            true
        }
    }
}

type KeptOf<T> = fn(&mut Kept) -> &mut HashMap<(String, String), Option<T>>;

fn kept<T: Clone>(subkey: &str, value: &str, of: KeptOf<T>, read: fn(&str, &str) -> Option<T>) -> Option<T> {
    if !subkey.strip_prefix(KEPT_ROOT).is_some_and(|rest| rest.starts_with('\\')) {
        return read(subkey, value);
    }
    let mut k = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if !k.holds() {
        return read(subkey, value);
    }
    of(&mut k).entry((subkey.to_owned(), value.to_owned())).or_insert_with(|| read(subkey, value)).clone()
}

/// A change that is known of already: written by this program, or told by the other one. What Windows
/// says of it can come a moment later.
pub fn forget_kept() {
    let mut k = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    (k.numbers, k.texts, k.any) = Default::default();
}

pub fn reg_get_string(subkey: &str, value: &str) -> Option<String> {
    kept(subkey, value, |k| &mut k.texts, read_string)
}

/// A value of any type, as text (`install::Key::get`).
pub fn reg_get_any(subkey: &str, value: &str) -> Option<String> {
    kept(subkey, value, |k| &mut k.any, |subkey, value| crate::install::open(HKEY_CURRENT_USER, subkey, false)?.get(value))
}

pub fn reg_get_dword(subkey: &str, value: &str) -> Option<u32> {
    kept(subkey, value, |k| &mut k.numbers, read_dword)
}

fn read_string(subkey: &str, value: &str) -> Option<String> {
    let mut buf = vec![0u16; 1024];
    loop {
        let mut size = (buf.len() * 2) as u32;
        let r = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(subkey), &HSTRING::from(value), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut size))
        };
        // A long list (the order of many devices) must not read as empty.
        if r == windows::Win32::Foundation::ERROR_MORE_DATA && buf.len() < 1 << 20 {
            buf.resize(buf.len() * 2, 0);
            continue;
        }
        return r.is_ok().then(|| from_wide(&buf));
    }
}

fn read_dword(subkey: &str, value: &str) -> Option<u32> {
    let mut v: u32 = 0;
    let mut size = 4u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(subkey),
            &HSTRING::from(value),
            windows::Win32::System::Registry::RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut u32 as *mut core::ffi::c_void),
            Some(&mut size),
        )
    };
    r.is_ok().then_some(v)
}

pub fn reg_get_binary(subkey: &str, value: &str) -> Option<Vec<u8>> {
    let (k, v) = (HSTRING::from(subkey), HSTRING::from(value));
    let mut size = 0u32;
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, &k, &v, windows::Win32::System::Registry::RRF_RT_REG_BINARY, None, None, Some(&mut size)).ok().ok()?;
        let mut buf = vec![0u8; size as usize];
        RegGetValueW(HKEY_CURRENT_USER, &k, &v, windows::Win32::System::Registry::RRF_RT_REG_BINARY, None, Some(buf.as_mut_ptr().cast()), Some(&mut size))
            .ok()
            .ok()?;
        buf.truncate(size as usize);
        Some(buf)
    }
}

pub fn reg_set_binary(subkey: &str, value: &str, data: &[u8]) -> bool {
    let done = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(subkey),
            &HSTRING::from(value),
            windows::Win32::System::Registry::REG_BINARY.0,
            Some(data.as_ptr().cast()),
            data.len() as u32,
        )
        .is_ok()
    };
    forget_kept();
    done
}

pub fn reg_set_string(subkey: &str, value: &str, data: &str) -> bool {
    let w = wide(data);
    let done = unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(subkey), &HSTRING::from(value), REG_SZ.0, Some(w.as_ptr().cast()), (w.len() * 2) as u32).is_ok()
    };
    forget_kept();
    done
}

pub fn reg_delete_value(subkey: &str, value: &str) -> bool {
    let done = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(subkey), &HSTRING::from(value)).is_ok() };
    forget_kept();
    done
}

pub fn pcwstr(w: &[u16]) -> PCWSTR {
    PCWSTR(w.as_ptr())
}

/// `%LOCALAPPDATA%\BatteryHub\<edition>`: data the program keeps (battery history). Separate from
/// the program folder, so it survives an update and the uninstaller asks before removing it.
pub fn data_dir(edition: &str) -> std::path::PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("BatteryHub").join(edition)
}

/// Moves `from` over `to` in one step (MoveFileEx, REPLACE_EXISTING | WRITE_THROUGH): `to` is
/// either the old or the new file, never a mix. Both must be on the same volume.
pub fn replace_file(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    use windows::Win32::Storage::FileSystem::{MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW};
    unsafe {
        MoveFileExW(
            &windows::core::HSTRING::from(from.as_os_str()),
            &windows::core::HSTRING::from(to.as_os_str()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    }
    .map_err(|e| std::io::Error::from_raw_os_error(e.code().0 & 0xFFFF))
}

/// A monitor's lasting identity: its device interface name (survives reboots, Explorer restarts and
/// Windows renumbering the displays), else "\\.\DISPLAYn".
pub fn monitor_id(device: &str) -> String {
    use windows::Win32::Graphics::Gdi::{DISPLAY_DEVICEW, EnumDisplayDevicesW};
    unsafe {
        // An output can list monitors that are no longer attached (a closed laptop panel) before the
        // active one: take the first that is attached, else the first (#1168).
        let name = HSTRING::from(device);
        let mut first = String::new();
        for index in 0..8 {
            let mut dd = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
            if !EnumDisplayDevicesW(&name, index, &mut dd, 1 /* EDD_GET_DEVICE_INTERFACE_NAME */).as_bool() {
                break;
            }
            let id = from_wide(&dd.DeviceID);
            if id.is_empty() {
                continue;
            }
            if dd.StateFlags.0 & 1 /* DISPLAY_DEVICE_ACTIVE */ != 0 {
                return id;
            }
            if first.is_empty() {
                first = id;
            }
        }
        if !first.is_empty() {
            return first;
        }
    }
    device.to_owned()
}

/// A test copy of the program (`BH_TEST_SETTINGS`: a key under HKEY_CURRENT_USER) sees that key in
/// place of the user's registry, so it leaves the user's settings alone. Not in what is released.
#[cfg(debug_assertions)]
pub fn settings_of_a_test() {
    use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, RegCreateKeyW, RegOverridePredefKey};
    let Ok(name) = std::env::var("BH_TEST_SETTINGS") else { return };
    let mut key = HKEY::default();
    unsafe {
        assert!(RegCreateKeyW(HKEY_CURRENT_USER, &windows::core::HSTRING::from(name), &mut key).is_ok());
        assert!(RegOverridePredefKey(HKEY_CURRENT_USER, Some(key)).is_ok());
    }
}

#[cfg(test)]
mod kept_tests {
    use super::*;
    use windows::Win32::System::Registry::REG_DWORD;

    /// The first writes go past this program's own functions, as those of another process do.
    #[test]
    fn a_change_is_seen() {
        const KEY: &str = r"Software\BatteryHub\TestKept";
        let write = |v: u32| unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(KEY), &HSTRING::from("N"), REG_DWORD.0, Some((&v as *const u32).cast()), 4) };
        for v in 0..200 {
            assert!(write(v).is_ok());
            // Said a moment later when the PC is busy.
            let until = Instant::now() + Duration::from_secs(2);
            while reg_get_dword(KEY, "N") != Some(v) && Instant::now() < until {
                std::thread::yield_now();
            }
            assert_eq!([reg_get_dword(KEY, "N"), reg_get_dword(KEY, "N")], [Some(v); 2]);
            assert_eq!(reg_get_any(KEY, "N"), Some(format!("0x{v:08X}")));
        }
        let key = crate::install::create(HKEY_CURRENT_USER, KEY).unwrap();
        for v in 0..200 {
            assert!(key.set_dword("N", v));
            assert_eq!(reg_get_dword(KEY, "N"), Some(v));
        }
        assert!(reg_set_string(KEY, "S", "one"));
        assert_eq!(reg_get_string(KEY, "S").as_deref(), Some("one"));
        assert!(reg_delete_value(KEY, "S"));
        assert_eq!(reg_get_string(KEY, "S"), None);
        assert!(crate::install::delete_tree(HKEY_CURRENT_USER, KEY));
        assert_eq!(reg_get_dword(KEY, "N"), None);
    }

    #[test]
    #[ignore = "timing, by hand"]
    fn how_long_a_setting_takes() {
        let key = crate::install::TASKBAR.settings_key;
        for (name, f) in [("registry", read_dword as fn(&str, &str) -> Option<u32>), ("memory", reg_get_dword)] {
            let at = Instant::now();
            for _ in 0..10_000 {
                std::hint::black_box(f(key, "WidgetStyle"));
            }
            println!("{name}: {:?} each", at.elapsed() / 10_000);
        }
    }
}
