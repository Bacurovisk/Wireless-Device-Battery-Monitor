//! Misiom Aries Pro: vendor battery query through the XMOS audio-control interface.
//!
//! Both receiver variants use the same stable device key. The vendor's Windows
//! battery API supports only the 2.4 GHz receiver, not USB cable or Bluetooth modes.

use crate::device::PollContext;
use windows::{
    Win32::{
        Devices::DeviceAndDriverInstallation::{
            DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, HDEVINFO, SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiDestroyDeviceInfoList,
            SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
        },
        Foundation::{CloseHandle, ERROR_IO_PENDING, HANDLE, WAIT_OBJECT_0},
        Storage::FileSystem::{CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING},
        System::IO::{CancelIoEx, DeviceIoControl, GetOverlappedResult, OVERLAPPED},
        System::Threading::{CreateEventW, WaitForSingleObject},
    },
    core::{GUID, PCWSTR},
};

const AUDIO_GUID: GUID = GUID::from_u128(0x6994ad04_93ef_11d0_a3cc_00a0c9223196); // KSCATEGORY_AUDIO
const IOCTL_XMOS_VENDOR: u32 = 0x2214D3;
const REPORT_LEN: usize = 128;
const IO_TIMEOUT_MS: u32 = 1000;
const CR_SUCCESS: u32 = 0;
const CR_BUFFER_SMALL: u32 = 0x1A;

// Do not probe the cable's usbaudio/HID interfaces: they expose no xmosctl endpoint.
const MODELS: &[(u16, u16)] = &[(0x39A5, 0x3D21), (0x39A5, 0x3D23)];

pub fn poll(ctx: &mut PollContext) {
    if !MODELS.iter().any(|(vid, pid)| connected(ctx, *vid, *pid)) {
        return;
    }

    let interfaces = std::cell::OnceCell::new();
    for (vid, pid) in MODELS {
        if !connected(ctx, *vid, *pid) {
            continue;
        }
        let paths = interfaces.get_or_init(audio_interfaces);
        let Some(path) = pick_xmos(paths, *vid, *pid) else { continue };
        if let Some(percent) = read_vendor(path) {
            ctx.add(
                crate::device::DeviceStatus {
                    key: "misiom:ariespro".into(),
                    name: "Misiom Aries Pro".into(),
                    kind: crate::device::DeviceKind::Headset,
                    via: "2.4 GHz dongle".into(),
                    percent,
                    hw: Some((*vid, *pid)),
                    grace_sec: 1800,
                    ..Default::default()
                },
                *vid,
                *pid,
            );
            break;
        }
    }
}

fn connected(ctx: &PollContext, vid: u16, pid: u16) -> bool {
    ctx.colls.iter().any(|c| c.vid == vid && c.pid == pid)
}

fn battery_request() -> [u8; REPORT_LEN] {
    let mut request = [0u8; REPORT_LEN];
    request[0] = 0x17;
    request[4] = 0x43;
    request[8] = 0x17;
    request[12] = 0x87;
    request[24] = 0x01;
    request
}

fn parse_vendor(reply: &[u8]) -> Option<i32> {
    match reply {
        [0x87, percent, ..] if *percent <= 100 => Some(i32::from(*percent)),
        _ => None,
    }
}

fn hex_id(component: &str, prefix: &str) -> Option<u16> {
    u16::from_str_radix(component.strip_prefix(prefix)?, 16).ok()
}

fn is_xmos_path(path: &str, vid: u16, pid: u16) -> bool {
    let lower = path.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix(r"\\?\usb#") else { return false };
    let mut parts = rest.split('#');
    let (Some(device), Some(_instance), Some(leaf), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    if leaf != r"{6994ad04-93ef-11d0-a3cc-00a0c9223196}\xmosctl" {
        return false;
    }
    let Some((ids, interface)) = device.split_once("&mi_") else { return false };
    if interface != "01" {
        return false;
    }
    let mut ids = ids.split('&');
    matches!((ids.next(), ids.next(), ids.next()), (Some(v), Some(p), None) if hex_id(v, "vid_") == Some(vid) && hex_id(p, "pid_") == Some(pid))
}

fn pick_xmos(paths: &[String], vid: u16, pid: u16) -> Option<&str> {
    paths.iter().find(|path| is_xmos_path(path, vid, pid)).map(String::as_str)
}

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn read_vendor(path: &str) -> Option<i32> {
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let handle = unsafe {
        CreateFileW(PCWSTR(wide.as_ptr()), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None)
            .ok()
            .filter(|handle| !handle.is_invalid())
            .map(OwnedHandle)?
    };
    let event = unsafe { CreateEventW(None, true, false, PCWSTR::null()).ok().map(OwnedHandle)? };
    let mut request = battery_request();
    let mut reply = [0u8; REPORT_LEN];
    let mut overlapped = OVERLAPPED::default();
    overlapped.hEvent = event.0;
    let mut done = 0u32;

    let pending = unsafe {
        match DeviceIoControl(
            handle.0,
            IOCTL_XMOS_VENDOR,
            Some(request.as_mut_ptr().cast()),
            request.len() as u32,
            Some(reply.as_mut_ptr().cast()),
            reply.len() as u32,
            None,
            Some(&mut overlapped),
        ) {
            Ok(()) => false,
            Err(error) if error.code() == ERROR_IO_PENDING.to_hresult() => true,
            Err(_) => return None,
        }
    };

    unsafe {
        if pending {
            if WaitForSingleObject(event.0, IO_TIMEOUT_MS) != WAIT_OBJECT_0 {
                // Cancellation does not complete the operation by itself. Waiting for
                // completion keeps the stack buffers alive until the driver is done.
                let _ = CancelIoEx(handle.0, Some(&overlapped));
            }
            GetOverlappedResult(handle.0, &mut overlapped, &mut done, true).ok()?;
        } else {
            GetOverlappedResult(handle.0, &mut overlapped, &mut done, false).ok()?;
        }
    }
    parse_completed(&reply, done)
}

fn parse_completed(reply: &[u8], done: u32) -> Option<i32> {
    // This XMOS driver can report success with a zero byte count even though it
    // filled the fixed-size output buffer. Validate the buffer instead of treating
    // that quirk as an empty reply; a genuinely empty buffer still fails parsing.
    let len = if done == 0 { reply.len() } else { done as usize };
    parse_vendor(reply.get(..len)?)
}

fn audio_interfaces() -> Vec<String> {
    unsafe {
        let Ok(info) = SetupDiGetClassDevsW(Some(&AUDIO_GUID), PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE) else {
            return Vec::new();
        };
        let paths = cm_interface_list().into_iter().filter(|path| interface_is_present(info, path)).collect();
        let _ = SetupDiDestroyDeviceInfoList(info);
        paths
    }
}

fn cm_interface_list() -> Vec<String> {
    let mut needed = 0u32;
    let mut buffer = Vec::new();
    // The device set can change between the size query and the list query.
    for _ in 0..3 {
        let status = unsafe { CM_Get_Device_Interface_List_SizeW(&mut needed, &AUDIO_GUID, PCWSTR::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) };
        if status != CR_SUCCESS || needed == 0 {
            return Vec::new();
        }
        buffer.resize(needed as usize, 0u16);
        match unsafe { CM_Get_Device_Interface_ListW(&AUDIO_GUID, PCWSTR::null(), buffer.as_mut_ptr(), needed, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) } {
            CR_SUCCESS => {
                return String::from_utf16_lossy(&buffer).split('\0').filter(|path| !path.is_empty()).map(str::to_owned).collect();
            }
            CR_BUFFER_SMALL => continue,
            _ => return Vec::new(),
        }
    }
    Vec::new()
}

fn interface_is_present(info: HDEVINFO, path: &str) -> bool {
    unsafe {
        let mut data = SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
        let mut index = 0;
        while SetupDiEnumDeviceInterfaces(info, None, &AUDIO_GUID, index, &mut data).is_ok() {
            index += 1;
            let mut needed = 0u32;
            let _ = SetupDiGetDeviceInterfaceDetailW(info, &data, None, 0, Some(&mut needed), None);
            if needed == 0 {
                continue;
            }
            let mut buffer = vec![0u32; (needed as usize).div_ceil(4)];
            let detail = buffer.as_mut_ptr().cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(info, &data, Some(detail), needed, None, None).is_err() {
                continue;
            }
            let len = (0..needed as usize).take_while(|offset| *(*detail).DevicePath.as_ptr().add(*offset) != 0).last().map_or(0, |last| last + 1);
            let candidate = String::from_utf16_lossy(std::slice::from_raw_parts((*detail).DevicePath.as_ptr(), len));
            if candidate.eq_ignore_ascii_case(path) {
                return true;
            }
        }
        false
    }
}

const CM_GET_DEVICE_INTERFACE_LIST_PRESENT: u32 = 0;

#[link(name = "cfgmgr32")]
unsafe extern "system" {
    fn CM_Get_Device_Interface_List_SizeW(len: *mut u32, class: *const GUID, device: PCWSTR, flags: u32) -> u32;
    fn CM_Get_Device_Interface_ListW(class: *const GUID, device: PCWSTR, buffer: *mut u16, len: u32, flags: u32) -> u32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendor_replies() {
        let mut reply = [0u8; REPORT_LEN];
        reply[0] = 0x87;
        // Live 2.4 GHz sample: 87 1E decoded to the user-visible 30%.
        reply[1] = 30;
        assert_eq!(parse_vendor(&reply), Some(30));
        assert_eq!(parse_completed(&reply, 0), Some(30));
        assert_eq!(parse_completed(&reply, 1), None);
        assert_eq!(parse_completed(&reply, 2), Some(30));
        assert_eq!(parse_completed(&reply, 129), None);
        reply[1] = 100;
        assert_eq!(parse_vendor(&reply), Some(100));
        reply[1] = 101;
        assert_eq!(parse_vendor(&reply), None);
        reply[0] = 0;
        assert_eq!(parse_vendor(&reply), None);
        assert_eq!(parse_vendor(&[0x87]), None);
        assert_eq!(parse_vendor(&[]), None);
    }

    #[test]
    fn request_layout() {
        let request = battery_request();
        assert_eq!(request.len(), REPORT_LEN);
        assert_eq!((request[0], request[4], request[8], request[12], request[24]), (0x17, 0x43, 0x17, 0x87, 1));
        assert_eq!(request.iter().filter(|byte| **byte != 0).count(), 5);
    }

    #[test]
    fn xmos_path_selection() {
        let receiver = r"\\?\USB#VID_39A5&PID_3D21&MI_01#6&1056b123&0&0001#{6994ad04-93ef-11d0-a3cc-00a0c9223196}\xmosctl";
        let variant = receiver.replace("PID_3D21", "PID_3D23");
        assert!(is_xmos_path(receiver, 0x39A5, 0x3D21));
        assert!(is_xmos_path(&variant, 0x39A5, 0x3D23));
        assert!(!is_xmos_path(receiver, 0x39A5, 0x3D23));
        assert!(!is_xmos_path(&receiver.replace(r"\xmosctl", r"\GLOBAL"), 0x39A5, 0x3D21));
        assert!(!is_xmos_path(&receiver.replace("MI_01", "MI_00"), 0x39A5, 0x3D21));
        assert!(!is_xmos_path(&receiver.replace("VID_39A5", "VID_39A5X"), 0x39A5, 0x3D21));
        assert!(!is_xmos_path(&receiver.replace(r"\xmosctl", r"\other"), 0x39A5, 0x3D21));
        assert!(!is_xmos_path(&format!("{receiver}#extra"), 0x39A5, 0x3D21));
        assert_eq!(pick_xmos(&[receiver.replace("MI_01", "MI_00"), receiver.into()], 0x39A5, 0x3D21), Some(receiver));
    }
}
