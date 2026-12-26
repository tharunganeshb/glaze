//! Disk free space (`GetDiskFreeSpaceExW`) + Top RAM / CPU processes for Memory & Processor popovers.

use std::collections::HashMap;
use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct DiskInfo {
    pub free_gb: f32,
    pub total_gb: f32,
    pub used_fraction: f32,
}

#[derive(Clone, Debug)]
pub struct ProcEntry {
    pub name: String,
    pub mem_mb: f32,
    pub cpu_pct: f32,
}

pub fn sample_system_disk() -> DiskInfo {
    let mut free_avail = 0u64;
    let mut total = 0u64;
    let mut total_free = 0u64;
    unsafe {
        if GetDiskFreeSpaceExW(
            w!("C:\\"),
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
            let used_fraction = ((total.saturating_sub(free_avail)) as f32 / total as f32).clamp(0.0, 1.0);
            return DiskInfo {
                free_gb,
                total_gb,
                used_fraction,
            };
        }
    }
    DiskInfo::default()
}

fn ft_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

#[derive(Default)]
pub struct ProcessSampler {
    prev_times: HashMap<u32, u64>,
    prev_instant: Option<std::time::Instant>,
}

impl ProcessSampler {
    /// Returns `(top_ram, top_cpu)` grouped by process name, sorted descending (up to 6 each).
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

        let mut next_times: HashMap<u32, u64> = HashMap::new();
        let mut by_name: HashMap<String, (f32, f32)> = HashMap::new();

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
                        let len = pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(pe.szExeFile.len());
                        let raw_name = String::from_utf16_lossy(&pe.szExeFile[..len]);
                        let clean = raw_name
                            .trim_end_matches(".exe")
                            .trim_end_matches(".EXE")
                            .to_string();

                        if let Ok(h) = OpenProcess(
                            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
                            false,
                            pid,
                        ) {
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

                            let (mut cr, mut ex, mut kt, mut ut) = (
                                FILETIME::default(),
                                FILETIME::default(),
                                FILETIME::default(),
                                FILETIME::default(),
                            );
                            let mut cpu_pct = 0.0f32;
                            if GetProcessTimes(h, &mut cr, &mut ex, &mut kt, &mut ut).is_ok() {
                                let total = ft_u64(kt).saturating_add(ft_u64(ut));
                                if let Some(&prev) = self.prev_times.get(&pid) {
                                    let delta = total.saturating_sub(prev) as f64;
                                    cpu_pct = ((delta / (dt_100ns * cores)) * 100.0).clamp(0.0, 100.0) as f32;
                                }
                                next_times.insert(pid, total);
                            }

                            let _ = CloseHandle(h);
                            let entry = by_name.entry(clean).or_insert((0.0, 0.0));
                            entry.0 += mem_mb;
                            entry.1 += cpu_pct;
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
            .map(|(name, (mem_mb, cpu_pct))| ProcEntry { name, mem_mb, cpu_pct })
            .collect();

        all.sort_by(|a, b| b.mem_mb.total_cmp(&a.mem_mb));
        let top_ram: Vec<ProcEntry> = all.iter().take(6).cloned().collect();

        all.sort_by(|a, b| b.cpu_pct.total_cmp(&a.cpu_pct));
        let top_cpu: Vec<ProcEntry> = all.into_iter().take(6).collect();

        (top_ram, top_cpu)
    }
}
