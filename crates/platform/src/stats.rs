//! Real-time CPU, RAM, and battery/power stats.

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemStats {
    pub cpu_percent: f32,
    pub ram_percent: u32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub battery_percent: Option<u8>,
    pub on_ac_power: bool,
}

#[derive(Default)]
pub struct StatsSampler {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    initialized: bool,
}

fn ft_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

impl StatsSampler {
    pub fn sample(&mut self) -> SystemStats {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        let mut cpu_percent = 0.0f32;

        unsafe {
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
                let i = ft_to_u64(idle);
                let k = ft_to_u64(kernel);
                let u = ft_to_u64(user);
                if self.initialized {
                    let di = i.saturating_sub(self.prev_idle);
                    let dk = k.saturating_sub(self.prev_kernel);
                    let du = u.saturating_sub(self.prev_user);
                    let total = dk.saturating_add(du);
                    if total > 0 {
                        cpu_percent =
                            ((total.saturating_sub(di)) as f64 / total as f64 * 100.0) as f32;
                    }
                }
                self.prev_idle = i;
                self.prev_kernel = k;
                self.prev_user = u;
                self.initialized = true;
            }
        }

        let mut mem = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        let (ram_percent, ram_used_gb, ram_total_gb) = unsafe {
            if GlobalMemoryStatusEx(&mut mem).is_ok() {
                let total = mem.ullTotalPhys as f32 / (1024.0 * 1024.0 * 1024.0);
                let used = (mem.ullTotalPhys.saturating_sub(mem.ullAvailPhys)) as f32
                    / (1024.0 * 1024.0 * 1024.0);
                (mem.dwMemoryLoad, used, total)
            } else {
                (0, 0.0, 0.0)
            }
        };

        let mut pwr = SYSTEM_POWER_STATUS::default();
        let (battery_percent, on_ac_power) = unsafe {
            if GetSystemPowerStatus(&mut pwr).is_ok() {
                let no_battery = (pwr.BatteryFlag & 128) != 0 || pwr.BatteryFlag == 255;
                let pct = if !no_battery && pwr.BatteryLifePercent <= 100 {
                    Some(pwr.BatteryLifePercent)
                } else {
                    None
                };
                // ACLineStatus: 0 = Offline/Battery, 1 = Online, 255 = Unknown (treat unknown as AC)
                (pct, pwr.ACLineStatus != 0)
            } else {
                (None, true)
            }
        };

        SystemStats {
            cpu_percent: cpu_percent.clamp(0.0, 100.0),
            ram_percent,
            ram_used_gb,
            ram_total_gb,
            battery_percent,
            on_ac_power,
        }
    }
}
