//! Current brightness from Windows' power manager. The initial notification
//! supplies a baseline. Later changes work without a polling thread or hotkeys.
use std::ffi::c_void;

// GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS (winnt.h), in Windows GUID byte order.
#[repr(C, align(4))]
#[derive(Clone, Copy, PartialEq, Eq)]
struct Guid(u32, u16, u16, [u8; 8]);
const CURRENT: Guid = Guid(0x8ffee2c6, 0x2d01, 0x46be, [0xad, 0xb9, 0x39, 0x8a, 0xdd, 0xc5, 0xb4, 0xff]);

#[link(name = "user32")]
extern "system" {
    fn RegisterPowerSettingNotification(hwnd: *mut c_void, setting: *const Guid, flags: u32) -> *mut c_void;
    fn UnregisterPowerSettingNotification(handle: *mut c_void) -> i32;
}

pub(super) struct Watch(*mut c_void);

impl Watch {
    // DEVICE_NOTIFY_WINDOW_HANDLE is zero. Missing support must not prevent startup.
    pub(super) fn start(hwnd: *mut c_void) -> Option<Self> {
        let handle = unsafe { RegisterPowerSettingNotification(hwnd, &CURRENT, 0) };
        (!handle.is_null()).then(|| Self(handle))
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        unsafe { UnregisterPowerSettingNotification(self.0) };
    }
}

// POWERBROADCAST_SETTING ends with a variable-length byte array.
#[repr(C)]
#[derive(Clone, Copy)]
struct Header {
    setting: Guid,
    len: u32,
}

/// # Safety
/// A non-null pointer must be the live PBT_POWERSETTINGCHANGE payload.
/// Copy out the level before returning from the window procedure.
pub(super) unsafe fn level(data: *const u8) -> Option<u8> {
    if data.is_null() {
        return None;
    }
    let header = unsafe { data.cast::<Header>().read_unaligned() };
    if header.setting != CURRENT {
        return None;
    }
    let value = unsafe { data.add(std::mem::size_of::<Header>()) };
    let pct = match header.len {
        1 => unsafe { value.read() as u32 },
        4 => unsafe { value.cast::<u32>().read_unaligned() },
        _ => return None,
    };
    (pct <= 100).then_some(pct as u8)
}

#[derive(Default)]
pub(crate) struct Monitor(Option<u8>);

impl Monitor {
    pub(crate) fn changed(&mut self, pct: u8) -> bool {
        self.0.replace(pct).is_some_and(|last| last != pct)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignore_initial_and_repeated_levels() {
        let mut monitor = Monitor::default();
        assert!(!monitor.changed(60));
        assert!(!monitor.changed(60));
        assert!(monitor.changed(0));
        assert!(monitor.changed(100));
        assert!(!monitor.changed(100));
    }

    #[test]
    fn only_accept_current_brightness_percentages() {
        let mut data = [
            0xc6, 0xe2, 0xfe, 0x8f, 0x01, 0x2d, 0xbe, 0x46, 0xad, 0xb9, 0x39, 0x8a, 0xdd, 0xc5, 0xb4, 0xff, 4, 0, 0, 0, 65,
            0, 0, 0,
        ];
        let read = |bytes: &[u8; 24]| unsafe { level(bytes.as_ptr()) };
        assert_eq!(read(&data), Some(65));
        data[20] = 101;
        assert_eq!(read(&data), None);
        data[20] = 100;
        data[16] = 1;
        assert_eq!(read(&data), Some(100));
        data[16] = 2;
        assert_eq!(read(&data), None);
        data[16] = 4;
        data[0] = 0;
        assert_eq!(read(&data), None);
        assert_eq!(unsafe { level(std::ptr::null()) }, None);
    }
}
