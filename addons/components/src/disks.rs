//! The physical disks of this PC: what each is called, what tells it from the others, and which one
//! Windows is on. Only asked for, never opened for reading: that needs no administrator rights.
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::{
    IOCTL_STORAGE_CHECK_VERIFY2, IOCTL_STORAGE_GET_DEVICE_NUMBER, IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, STORAGE_DEVICE_DESCRIPTOR, STORAGE_DEVICE_NUMBER, STORAGE_PROPERTY_QUERY, STORAGE_TEMPERATURE_DATA_DESCRIPTOR,
    StorageDeviceProperty, StorageDeviceTemperatureProperty,
};
use windows::Win32::System::Power::GetDevicePowerState;

/// Windows numbers them from 0; nobody has more.
const MOST: u32 = 32;
/// So long a name still fits the hover card.
const LONGEST: usize = 30;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Drive {
    /// Windows' number of it: another one after a start, perhaps.
    pub number: u32,
    /// From its model and serial number: the same on every start.
    pub id: String,
    /// "Lexar SSD NM620 1TB".
    pub name: String,
    /// Windows is on it.
    pub system: bool,
}

struct Open(HANDLE);

impl Open {
    fn new(path: &str) -> Option<Open> {
        unsafe { CreateFileW(&windows::core::HSTRING::from(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) }.ok().map(Open)
    }

    fn ask<I>(&self, code: u32, with: Option<&I>, out: &mut [u64]) -> bool {
        let (input, size) = with.map_or((None, 0), |i| (Some((i as *const I).cast()), size_of::<I>() as u32));
        let room = size_of_val(out) as u32;
        let mut got = 0;
        unsafe { DeviceIoControl(self.0, code, input, size, (room > 0).then_some(out.as_mut_ptr().cast()), room, Some(&mut got), None) }.is_ok()
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// The disks that are there now, Windows' own first.
pub fn look() -> Vec<Drive> {
    let letter = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let mut at = [0u64; 2];
    let system = Open::new(&format!(r"\\.\{letter}")).filter(|v| v.ask::<()>(IOCTL_STORAGE_GET_DEVICE_NUMBER, None, &mut at)).map(|_| unsafe { (*at.as_ptr().cast::<STORAGE_DEVICE_NUMBER>()).DeviceNumber });
    named((0..MOST).filter_map(|n| read(n).map(|(name, serial)| (n, name, serial))).collect(), system)
}

/// The model and the serial number of the disk `number`; none when there is none, or a card reader
/// with nothing in it.
fn read(number: u32) -> Option<(String, String)> {
    let disk = Open::new(&format!(r"\\.\PhysicalDrive{number}"))?;
    let ask = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceProperty, QueryType: PropertyStandardQuery, ..Default::default() };
    let mut buf = [0u64; 128];
    if !disk.ask(IOCTL_STORAGE_QUERY_PROPERTY, Some(&ask), &mut buf) {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), size_of_val(&buf)) };
    let d = unsafe { &*buf.as_ptr().cast::<STORAGE_DEVICE_DESCRIPTOR>() };
    if d.RemovableMedia && !disk.ask::<()>(IOCTL_STORAGE_CHECK_VERIFY2, None, &mut []) {
        return None;
    }
    let text = |offset: u32| {
        let from = bytes.get(offset as usize..).filter(|_| offset > 0).unwrap_or_default();
        String::from_utf8_lossy(&from[..from.iter().position(|&b| b == 0).unwrap_or(0)]).trim().to_owned()
    };
    Some((format!("{} {}", text(d.VendorIdOffset), text(d.ProductIdOffset)), text(d.SerialNumberOffset)))
}

/// The disk is spun down or in a low power state.
pub fn asleep(number: u32) -> bool {
    let mut on = windows::core::BOOL(1);
    Open::new(&format!(r"\\.\PhysicalDrive{number}")).is_some_and(|d| unsafe { GetDevicePowerState(d.0, &mut on) }.as_bool() && !on.as_bool())
}

/// How warm the disk says it is, in °C, as Windows' Task Manager asks it; none when it does not say.
pub fn temperature(number: u32) -> Option<i32> {
    let disk = Open::new(&format!(r"\\.\PhysicalDrive{number}"))?;
    let ask = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceTemperatureProperty, QueryType: PropertyStandardQuery, ..Default::default() };
    let mut buf = [0u64; 64];
    if !disk.ask(IOCTL_STORAGE_QUERY_PROPERTY, Some(&ask), &mut buf) {
        return None;
    }
    celsius(unsafe { &*buf.as_ptr().cast::<STORAGE_TEMPERATURE_DATA_DESCRIPTOR>() })
}

/// The first sensor is the disk as a whole, the others are parts of it. One that is not read says
/// -32768, some say 0.
fn celsius(d: &STORAGE_TEMPERATURE_DATA_DESCRIPTOR) -> Option<i32> {
    (d.InfoCount > 0).then_some(i32::from(d.TemperatureInfo[0].Temperature)).filter(|c| (1..=150).contains(c))
}

fn named(found: Vec<(u32, String, String)>, system: Option<u32>) -> Vec<Drive> {
    let mut all: Vec<Drive> = Vec::new();
    for (number, model, serial) in found {
        let hash = format!("{model}/{serial}").bytes().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
        // What a drive says of itself goes into a JSON line.
        let plain: String = model.chars().filter(|c| !c.is_control() && !"\"\\".contains(*c)).collect();
        let short: String = plain.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LONGEST).collect();
        let mut drive = Drive { number, id: format!("{hash:08x}"), name: short.trim().to_owned(), system: system == Some(number) };
        if drive.name.is_empty() {
            drive.name = number.to_string();
        }
        // Two of one model, or two that say no serial number.
        let (alike, same) = (all.iter().filter(|d| d.name.starts_with(&drive.name)).count(), all.iter().filter(|d| d.id.starts_with(&drive.id)).count());
        if alike > 0 {
            drive.name += &format!(" #{}", alike + 1);
        }
        if same > 0 {
            drive.id += &format!("x{same}");
        }
        all.push(drive);
    }
    if !all.iter().any(|d| d.system)
        && let Some(first) = all.first_mut()
    {
        first.system = true;
    }
    all.sort_by_key(|d| !d.system);
    all
}

/// Whether the user wants the disk shown: `chosen` holds the ids. Windows' own one while nothing is
/// chosen, or nothing of it is there.
pub fn wanted(all: &[Drive], chosen: &str) -> Vec<bool> {
    let on: Vec<bool> = all.iter().map(|d| chosen.split(',').any(|c| c == d.id)).collect();
    if on.contains(&true) { on } else { all.iter().map(|d| d.system).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disk_goes_by_its_model_and_windows_own_is_first() {
        let of = |n, m: &str, s: &str| (n, m.to_owned(), s.to_owned());
        let all = named(vec![of(0, " Micron  2300 \"NVMe\" 1024GB", "A"), of(1, " Lexar SSD NM620 1TB", "B"), of(2, " Lexar SSD NM620 1TB", "C"), of(3, " ", ""), of(4, " ", "")], Some(1));
        assert_eq!(all.iter().map(|d| (d.number, d.name.as_str(), d.system)).collect::<Vec<_>>(), [(1, "Lexar SSD NM620 1TB", true), (0, "Micron 2300 NVMe 1024GB", false), (2, "Lexar SSD NM620 1TB #2", false), (3, "3", false), (4, "4", false)]);
        assert!(all.iter().enumerate().all(|(i, d)| all[..i].iter().all(|o| o.id != d.id)));
        assert_eq!(wanted(&all, ""), [true, false, false, false, false]);
        assert_eq!(wanted(&all, &format!("gone,{}", all[1].id)), [false, true, false, false, false]);
        assert_eq!(wanted(&all, "gone"), [true, false, false, false, false]);
        assert!(named(Vec::new(), None).is_empty());
        assert!(named(vec![of(5, "a", "b")], None)[0].system);
    }

    #[test]
    fn a_disk_that_does_not_say_how_warm_it_is_has_no_temperature() {
        let of = |count, c| {
            let mut d = STORAGE_TEMPERATURE_DATA_DESCRIPTOR { InfoCount: count, ..Default::default() };
            d.TemperatureInfo[0].Temperature = c;
            celsius(&d)
        };
        assert_eq!([of(3, 39), of(1, i16::MIN), of(1, 0), of(0, 39)], [Some(39), None, None, None]);
    }

    #[test]
    #[ignore = "reads this PC"]
    fn live() {
        for d in look() {
            println!("{d:?} asleep {} {:?} °C", asleep(d.number), temperature(d.number));
        }
    }
}
