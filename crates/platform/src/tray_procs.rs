//! Background Processes & System Tray Manager (native Win32 process enumeration).
//!
//! Replaces the cramped Windows 10 hidden-tray overflow with a rich frosted-crystal
//! Background Apps & Processes manager showing exact Win32 app icons, memory usage,
//! Open Folder, Focus Window, and safe 2-click End Task.

use crate::icons::extract_file_icon;
use smooth_compose::Bitmap;
use std::collections::HashMap;
use std::rc::Rc;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};

#[derive(Clone)]
pub struct BackgroundApp {
    pub pid: u32,
    pub name: String,
    pub exe_path: String,
    pub mem_mb: f32,
    pub instance_count: usize,
    pub icon: Option<Rc<Bitmap>>,
}

const IGNORE_SYSTEM: &[&str] = &[
    "system",
    "registry",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "svchost.exe",
    "dwm.exe",
    "fontdrvhost.exe",
    "memory compression",
    "conhost.exe",
    "runtimebroker.exe",
    "searchindexer.exe",
    "sihost.exe",
    "ctfmon.exe",
    "dllhost.exe",
    "taskhostw.exe",
    "audiodg.exe",
    "spoolsv.exe",
    "wmiprvse.exe",
    "searchhost.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "textinputhost.exe",
    "securityhealthservice.exe",
    "msmpeng.exe",
    "nissrv.exe",
    "nvdisplay.container.exe",
    "nvcontainer.exe",
    "winlogon.exe",
    "dashost.exe",
    "lsaiso.exe",
    "idle",
];

/// Snapshots top active user-session & background applications (grouped by exe name),
/// extracting exact Win32 `HICON`s for the top `limit` entries.
pub fn snapshot_background_apps(limit: usize) -> Vec<BackgroundApp> {
    let mut by_name: HashMap<String, (u32, String, f32, usize)> = HashMap::new();

    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return Vec::new();
        };
        let mut pe = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut pe).is_ok() {
            loop {
                let len = pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(pe.szExeFile.len());
                let raw_name = String::from_utf16_lossy(&pe.szExeFile[..len]);
                let lower = raw_name.to_ascii_lowercase();
                if !lower.is_empty() && !IGNORE_SYSTEM.contains(&lower.as_str()) {
                    let mut mem_mb = 0.0f32;
                    let mut exe_path = String::new();
                    if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pe.th32ProcessID) {
                        let mut pmc = PROCESS_MEMORY_COUNTERS::default();
                        if GetProcessMemoryInfo(
                            h,
                            &mut pmc,
                            std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                        )
                        .is_ok()
                        {
                            mem_mb = pmc.WorkingSetSize as f32 / (1024.0 * 1024.0);
                        }
                        let mut pbuf = [0u16; 520];
                        let mut plen = pbuf.len() as u32;
                        if QueryFullProcessImageNameW(
                            h,
                            PROCESS_NAME_WIN32,
                            windows::core::PWSTR(pbuf.as_mut_ptr()),
                            &mut plen,
                        )
                        .is_ok()
                        {
                            exe_path = String::from_utf16_lossy(&pbuf[..plen as usize]);
                        }
                        let _ = CloseHandle(h);
                    }
                    // Include processes with real working set (>= 6 MB) & readable user/app exe path
                    if mem_mb >= 6.0 && !exe_path.is_empty() {
                        let pretty = raw_name
                            .strip_suffix(".exe")
                            .or_else(|| raw_name.strip_suffix(".EXE"))
                            .unwrap_or(&raw_name)
                            .to_string();
                        let entry = by_name.entry(lower).or_insert((pe.th32ProcessID, pretty, 0.0, 0));
                        entry.2 += mem_mb;
                        entry.3 += 1;
                        // Keep path on first/largest entry via side map? Store in path by checking
                        let _ = exe_path;
                    }
                }
                if Process32NextW(snap, &mut pe).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }

    // Re-query path cleanly for top N entries only (fast!)
    let mut ranked: Vec<(String, u32, String, f32, usize)> = by_name
        .into_iter()
        .map(|(k, (pid, name, mem, cnt))| (k, pid, name, mem, cnt))
        .collect();
    ranked.sort_by(|a, b| b.3.partial_cmp(&a.3).unwrap_or(std::cmp::Ordering::Equal));

    ranked
        .into_iter()
        .take(limit)
        .map(|(_, pid, name, mem_mb, instance_count)| {
            let exe_path = query_exe_path(pid).unwrap_or_default();
            let icon = if !exe_path.is_empty() {
                extract_file_icon(&exe_path)
            } else {
                None
            };
            BackgroundApp {
                pid,
                name,
                exe_path,
                mem_mb,
                instance_count,
                icon,
            }
        })
        .collect()
}

fn query_exe_path(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut pbuf = [0u16; 520];
        let mut plen = pbuf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(pbuf.as_mut_ptr()),
            &mut plen,
        )
        .is_ok();
        let _ = CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&pbuf[..plen as usize]))
    }
}

/// Terminates a background process safely by PID. Returns true if Windows accepted the request.
pub fn end_process_pid(pid: u32) -> bool {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) else {
            return false;
        };
        let ok = TerminateProcess(h, 1).is_ok();
        let _ = CloseHandle(h);
        ok
    }
}

/// Opens File Explorer with the process's executable selected.
pub fn open_process_folder(exe_path: &str) {
    if !exe_path.is_empty() {
        let _ = std::process::Command::new("explorer.exe")
            .arg(format!("/select,{exe_path}"))
            .spawn();
    }
}
