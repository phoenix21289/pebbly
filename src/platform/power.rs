//! The battery: its level and whether it charges (GetSystemPowerStatus).

use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Power {
    pub pct: u8,
    pub plugged: bool,
    pub charging: bool,
    pub remaining: Option<u32>,
}

/// The battery now; `None` on a machine without one (or when Windows doesn't know).
pub fn status() -> Option<Power> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    let mut p = from_status(s.ACLineStatus, s.BatteryFlag, s.BatteryLifePercent)?;
    if !p.plugged && (1..u32::MAX).contains(&s.BatteryLifeTime) {
        p.remaining = Some(s.BatteryLifeTime);
    }
    Some(p)
}

/// SYSTEM_POWER_STATUS's fields: AC line 1 = plugged in, battery flag 128 = no battery and
/// 255 = unknown, level 255 = unknown.
pub fn from_status(ac_line: u8, flag: u8, pct: u8) -> Option<Power> {
    if flag & 128 != 0 || pct > 100 || ac_line > 1 {
        return None;
    }
    Some(Power {
        pct,
        plugged: ac_line == 1,
        charging: ac_line == 1 && flag & 8 != 0,
        remaining: None,
    })
}

// Optional diagnostics. Read once away from the UI thread. Missing driver
// support, a denied handle, or ambiguous multi-pack data simply omits the rows.
static DETAILS: std::sync::OnceLock<(Option<u32>, Option<u32>)> = std::sync::OnceLock::new();

pub fn details() -> (Option<u32>, Option<u32>) {
    DETAILS.get().copied().unwrap_or_default()
}
pub fn query_details() {
    let _ = std::thread::Builder::new()
        .name("battery-info".into())
        .spawn(|| {
            let _ = DETAILS.set(read_details().unwrap_or_default());
        });
}
fn read_details() -> Option<(Option<u32>, Option<u32>)> {
    use std::mem::size_of_val;
    use windows::core::PCWSTR;
    use windows::Win32::{
        Devices::DeviceAndDriverInstallation::*,
        Foundation::{CloseHandle, GENERIC_READ},
        Storage::FileSystem::*,
        System::{Power::*, IO::DeviceIoControl},
    };
    let mut size = 0;
    let flags = CM_GET_DEVICE_INTERFACE_LIST_PRESENT;
    // Configuration Manager supplies a double-NUL terminated list of paths.
    let mut paths = unsafe {
        if CM_Get_Device_Interface_List_SizeW(
            &mut size,
            &GUID_DEVICE_BATTERY,
            PCWSTR::null(),
            flags,
        ) != CR_SUCCESS
            || size < 2
        {
            return None;
        }
        let mut buf = vec![0u16; size as usize];
        if CM_Get_Device_Interface_ListW(&GUID_DEVICE_BATTERY, PCWSTR::null(), &mut buf, flags)
            != CR_SUCCESS
        {
            return None;
        }
        buf
    };
    paths.push(0);
    let mut pack = None;
    for path in paths.split_inclusive(|c| *c == 0).filter(|s| s.len() > 1) {
        // Query only, with synchronously borrowed input and output buffers.
        unsafe {
            let Ok(handle) = CreateFileW(
                PCWSTR(path.as_ptr()),
                GENERIC_READ.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            ) else {
                continue;
            };
            let mut done = 0;
            let wait = 0u32;
            let mut tag = 0u32;
            let mut info = BATTERY_INFORMATION::default();
            let valid = DeviceIoControl(
                handle,
                IOCTL_BATTERY_QUERY_TAG,
                Some((&raw const wait).cast()),
                4,
                Some((&raw mut tag).cast()),
                4,
                Some(&mut done),
                None,
            )
            .is_ok()
                && done == 4
                && tag != 0;
            let q = BATTERY_QUERY_INFORMATION {
                BatteryTag: tag,
                InformationLevel: BatteryInformation,
                AtRate: 0,
            };
            let ok = valid
                && DeviceIoControl(
                    handle,
                    IOCTL_BATTERY_QUERY_INFORMATION,
                    Some((&raw const q).cast()),
                    size_of_val(&q) as u32,
                    Some((&raw mut info).cast()),
                    size_of_val(&info) as u32,
                    Some(&mut done),
                    None,
                )
                .is_ok()
                && done == size_of_val(&info) as u32;
            let _ = CloseHandle(handle);
            if ok && info.Capabilities & BATTERY_SYSTEM_BATTERY != 0 {
                if pack.is_some() {
                    return None;
                }
                pack = Some(info);
            }
        }
    }
    let info = pack?;
    let valid = |n: u32| n > 0 && n != u32::MAX;
    let health = (valid(info.DesignedCapacity) && valid(info.FullChargedCapacity)).then(|| {
        (100.0 * f64::from(info.FullChargedCapacity) / f64::from(info.DesignedCapacity)).round()
            as u32
    });
    Some((health, valid(info.CycleCount).then_some(info.CycleCount)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_battery_no_power_activity() {
        assert_eq!(from_status(1, 128, 255), None, "a desktop");
        assert_eq!(from_status(255, 255, 255), None, "unknown");
        assert_eq!(from_status(0, 1, 255), None, "level unknown");
        assert_eq!(
            from_status(1, 8, 64),
            Some(Power {
                pct: 64,
                plugged: true,
                charging: true,
                remaining: None
            })
        );
        assert_eq!(
            from_status(0, 2, 12),
            Some(Power {
                pct: 12,
                plugged: false,
                charging: false,
                remaining: None
            })
        );
        assert_eq!(
            from_status(1, 0, 100),
            Some(Power {
                pct: 100,
                plugged: true,
                charging: false,
                remaining: None
            }),
            "full, still plugged in"
        );
    }
}
