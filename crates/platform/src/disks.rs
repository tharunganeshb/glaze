//! Multi-drive Storage enumeration (`GetLogicalDrives` + `GetVolumeInformationW` +
//! `GetDiskFreeSpaceExW`) + Top RAM / CPU processes with real executable paths.
//!
//! Glaze v5.0 fixes:
//! - Uses `SetThreadErrorMode(SEM_FAILCRITICALERRORS | SEM_NOOPENFILEERRORBOX)` so empty card readers
//!   never pop Windows "Insert a disk" modal dialogs
//! - Uses `PROCESS_QUERY_LIMITED_INFORMATION` only + `QueryFullProcessImageNameW` (includes elevated
//!   apps in Top RAM & Top CPU!)
//! - Keys process CPU times by `(pid, creation_time)` to prevent PID-reuse spikes, groups
//!   case-insensitively, clamps summed CPU% to `100%`, and reads `%SystemDrive%` cleanly

use std::collections::HashMap;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
};
use windows::Win32::System::Diagnostics::Debug::{
    SetThreadErrorMode, SEM_FAILCRITICALERRORS, SEM_NOOPENFILEERRORBOX, THREAD_ERROR_MODE,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct DiskInfo {
    pub free_gb: f32,
    pub total_gb: f32,
    pub used_fraction: f32,
}

#[derive(Clone, Debug)]
pub struct DriveEntry {
    pub letter: String,
    pub root: String,
    pub label: String,
    pub drive_type: String,
    pub free_gb: f32,
    pub used_gb: f32,
    pub total_gb: f32,
    pub used_fraction: f32,
}

#[derive(Clone, Debug)]
pub struct ProcEntry {
    pub pid: u32,
    pub name: String,
    pub exe_path: String,
    pub mem_mb: f32,
    pub cpu_pct: f32,
}

pub fn sample_system_disk() -> DiskInfo {
    let sys_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    let root = format!("{}\\", sys_drive.trim_end_matches('\\'));
    let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
    let mut free_avail = 0u64;
    let mut total = 0u64;
    let mut total_free = 0u64;
    unsafe {
        if GetDiskFreeSpaceExW(
            PCWSTR(wide.as_ptr()),
            Some(&mut free_avail),
            Some(&mut total),
            Some(&mut total_free),
        )
        .is_ok()
            && total > 0
        {
            let gb = 1024.0 * 1024.0 * 1024.0;
            let free_gb = free_avail as f32 / gb;
            let total_gb = total as f32 / gb;
            let used_fraction =
                ((total.saturating_sub(free_avail)) as f32 / total as f32).clamp(0.0, 1.0);
            return DiskInfo {
                free_gb,
                total_gb,
                used_fraction,
            };
        }
    }
    DiskInfo::default()
}

/// Enumerates mounted local/removable/RAM drives cleanly without popping media dialogs
/// or blocking on disconnected SMB shares.
pub fn sample_all_drives() -> Vec<DriveEntry> {
    let mut prev_mode = THREAD_ERROR_MODE(0);
    unsafe {
        let _ = SetThreadErrorMode(
            SEM_FAILCRITICALERRORS | SEM_NOOPENFILEERRORBOX,
            Some(&mut prev_mode),
        );
    }

    let mask = unsafe { GetLogicalDrives() };
    let mut drives = Vec::new();
    let gb = 1024.0 * 1024.0 * 1024.0;

    for bit in 0..26u32 {
        if (mask & (1u32 << bit)) == 0 {
            continue;
        }
        let letter_ch = (b'A' + bit as u8) as char;
        let root = format!("{letter_ch}:\\");
        let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
        let dtype = unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) };
        // 2=Removable, 3=Fixed, 6=RAMDisk (skip CD-ROM=5 & slow/disconnected Network=4 on poll)
        let type_name = match dtype {
            2 => "Removable",
            3 => "Local Disk",
            6 => "RAM Disk",
            _ => continue,
        };

        let mut free_avail = 0u64;
        let mut total = 0u64;
        let mut total_free = 0u64;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                PCWSTR(wide.as_ptr()),
                Some(&mut free_avail),
                Some(&mut total),
                Some(&mut total_free),
            )
            .is_ok()
        };
        if !ok || total == 0 {
            continue;
        }

        let mut vol_buf = [0u16; 128];
        let mut label = String::new();
        unsafe {
            if GetVolumeInformationW(
                PCWSTR(wide.as_ptr()),
                Some(&mut vol_buf),
                None,
                None,
                None,
                None,
            )
            .is_ok()
            {
                let len = vol_buf.iter().position(|&c| c == 0).unwrap_or(vol_buf.len());
                label = String::from_utf16_lossy(&vol_buf[..len]).trim().to_string();
            }
        }
        if label.is_empty() {
            label = if letter_ch == 'C' {
                "Windows".to_string()
            } else {
                type_name.to_string()
            };
        }

        let free_gb = free_avail as f32 / gb;
        let total_gb = total as f32 / gb;
        let used_gb = (total_gb - free_gb).max(0.0);
        let used_fraction =
            ((total.saturating_sub(free_avail)) as f32 / total as f32).clamp(0.0, 1.0);

        drives.push(DriveEntry {
            letter: format!("{letter_ch}:"),
            root,
            label,
            drive_type: type_name.to_string(),
            free_gb,
            used_gb,
            total_gb,
            used_fraction,
        });
    }

    unsafe {
        let _ = SetThreadErrorMode(prev_mode, None);
    }
    drives
}

fn ft_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

#[derive(Default)]
pub struct ProcessSampler {
    prev_times: HashMap<(u32, u64), u64>,
    prev_instant: Option<std::time::Instant>,
}

impl ProcessSampler {
    /// Returns `(top_ram, top_cpu)` grouped case-insensitively by process name, sorted descending (up to 8 each).
    pub fn sample_top(&mut self) -> (Vec<ProcEntry>, Vec<ProcEntry>) {
        let now = std::time::Instant::now();
        let dt_100ns = self
            .prev_instant
            .map(|t| (now.saturating_duration_since(t).as_secs_f64() * 10_000_000.0).max(1.0))
            .unwrap_or(10_000_000.0);
        let cores = std::thread::available_parallelism()
            .map(|n| n.get() as f64)
            .unwrap_or(8.0);
        self.prev_instant = Some(now);

        let mut next_times: HashMap<(u32, u64), u64> = HashMap::new();
        // lower_name -> (display_name, best_pid, exe_path, total_mem_mb, total_cpu_pct)
        let mut by_name: HashMap<String, (String, u32, String, f32, f32)> = HashMap::new();

        unsafe {
            let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return (Vec::new(), Vec::new());
            };
            let mut pe = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            if Process32FirstW(snap, &mut pe).is_ok() {
                loop {
                    let pid = pe.th32ProcessID;
                    if pid > 4 {
                        let len = pe
                            .szExeFile
                            .iter()
                            .position(|&c| c == 0)
                            .unwrap_or(pe.szExeFile.len());
                        let raw_name = String::from_utf16_lossy(&pe.szExeFile[..len]);
                        let clean = raw_name
                            .strip_suffix(".exe")
                            .or_else(|| raw_name.strip_suffix(".EXE"))
                            .unwrap_or(&raw_name)
                            .to_string();
                        let key = clean.to_ascii_lowercase();

                        // PROCESS_QUERY_LIMITED_INFORMATION works on elevated/protected processes too!
                        if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                            let mut pmc = PROCESS_MEMORY_COUNTERS {
                                cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                                ..Default::default()
                            };
                            let mem_mb = if GetProcessMemoryInfo(
                                h,
                                &mut pmc,
                                std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                            )
                            .is_ok()
                            {
                                pmc.WorkingSetSize as f32 / (1024.0 * 1024.0)
                            } else {
                                0.0
                            };

                            let mut path_buf = [0u16; 1024];
                            let mut plen = path_buf.len() as u32;
                            let exe_path = if QueryFullProcessImageNameW(
                                h,
                                PROCESS_NAME_WIN32,
                                PWSTR(path_buf.as_mut_ptr()),
                                &mut plen,
                            )
                            .is_ok()
                                && plen > 0
                            {
                                String::from_utf16_lossy(&path_buf[..plen as usize])
                            } else {
                                String::new()
                            };

                            let (mut cr, mut ex, mut kt, mut ut) = (
                                FILETIME::default(),
                                FILETIME::default(),
                                FILETIME::default(),
                                FILETIME::default(),
                            );
                            let mut cpu_pct = 0.0f32;
                            if GetProcessTimes(h, &mut cr, &mut ex, &mut kt, &mut ut).is_ok() {
                                let pkey = (pid, ft_u64(cr));
                                let total = ft_u64(kt).saturating_add(ft_u64(ut));
                                if let Some(&prev) = self.prev_times.get(&pkey) {
                                    let delta = total.saturating_sub(prev) as f64;
                                    cpu_pct = ((delta / (dt_100ns * cores)) * 100.0)
                                        .clamp(0.0, 100.0) as f32;
                                }
                                next_times.insert(pkey, total);
                            }

                            let _ = CloseHandle(h);
                            let entry =
                                by_name
                                    .entry(key)
                                    .or_insert((clean, pid, String::new(), 0.0, 0.0));
                            if entry.2.is_empty() && !exe_path.is_empty() {
                                entry.2 = exe_path;
                                entry.1 = pid;
                            }
                            entry.3 += mem_mb;
                            entry.4 = (entry.4 + cpu_pct).clamp(0.0, 100.0);
                        }
                    }
                    if Process32NextW(snap, &mut pe).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }

        self.prev_times = next_times;

        let mut all: Vec<ProcEntry> = by_name
            .into_iter()
            .map(|(_, (name, pid, exe_path, mem_mb, cpu_pct))| ProcEntry {
                pid,
                name,
                exe_path,
                mem_mb,
                cpu_pct,
            })
            .collect();

        all.sort_by(|a, b| b.mem_mb.total_cmp(&a.mem_mb));
        let top_ram: Vec<ProcEntry> = all.iter().take(8).cloned().collect();

        all.sort_by(|a, b| b.cpu_pct.total_cmp(&a.cpu_pct));
        let top_cpu: Vec<ProcEntry> = all.into_iter().take(8).collect();

        (top_ram, top_cpu)
    }
}
