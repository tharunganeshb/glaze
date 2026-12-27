//! Background Processes & System Tray Manager (native Win32 process enumeration).
//!
//! Glaze v5.0 fixes:
//! - Preserves `exe_path` directly during the first enumeration pass (eliminating redundant re-query)
//! - Stores all grouped `pids: Vec<u32>` so multi-instance apps can be terminated cleanly
//! - Fixes `open_process_folder` for paths containing spaces or commas via `ShellExecuteW`

use crate::icons::extract_file_icon;
use smooth_compose::Bitmap;
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

#[derive(Clone)]
pub struct BackgroundApp {
    pub pid: u32,
    pub pids: Vec<u32>,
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
    // lower_exe -> (pids, display_name, exe_path, total_mem_mb)
    let mut by_name: HashMap<String, (Vec<u32>, String, String, f32)> = HashMap::new();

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
                let len = pe
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(pe.szExeFile.len());
                let raw_name = String::from_utf16_lossy(&pe.szExeFile[..len]);
                let lower = raw_name.to_ascii_lowercase();
                if !lower.is_empty() && !IGNORE_SYSTEM.contains(&lower.as_str()) {
                    let mut mem_mb = 0.0f32;
                    let mut exe_path = String::new();
                    if let Ok(h) =
                        OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pe.th32ProcessID)
                    {
                        let mut pmc = PROCESS_MEMORY_COUNTERS {
                            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                            ..Default::default()
                        };
                        if GetProcessMemoryInfo(
                            h,
                            &mut pmc,
                            std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                        )
                        .is_ok()
                        {
                            mem_mb = pmc.WorkingSetSize as f32 / (1024.0 * 1024.0);
                        }
                        let mut pbuf = [0u16; 1024];
                        let mut plen = pbuf.len() as u32;
                        if QueryFullProcessImageNameW(
                            h,
                            PROCESS_NAME_WIN32,
                            PWSTR(pbuf.as_mut_ptr()),
                            &mut plen,
                        )
                        .is_ok()
                            && plen > 0
                        {
                            exe_path = String::from_utf16_lossy(&pbuf[..plen as usize]);
                        }
                        let _ = CloseHandle(h);
                    }
                    if mem_mb >= 6.0 && !exe_path.is_empty() {
                        let pretty = raw_name
                            .strip_suffix(".exe")
                            .or_else(|| raw_name.strip_suffix(".EXE"))
                            .unwrap_or(&raw_name)
                            .to_string();
                        let entry = by_name
                            .entry(lower)
                            .or_insert_with(|| (Vec::new(), pretty, exe_path.clone(), 0.0));
                        entry.0.push(pe.th32ProcessID);
                        if entry.2.is_empty() {
                            entry.2 = exe_path;
                        }
                        entry.3 += mem_mb;
                    }
                }
                if Process32NextW(snap, &mut pe).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }

    let mut ranked: Vec<(Vec<u32>, String, String, f32)> = by_name.into_values().collect();
    ranked.sort_by(|a, b| b.3.total_cmp(&a.3));

    ranked
        .into_iter()
        .take(limit)
        .map(|(pids, name, exe_path, mem_mb)| {
            let pid = pids.first().copied().unwrap_or(0);
            let instance_count = pids.len();
            let icon = if !exe_path.is_empty() {
                extract_file_icon(&exe_path)
            } else {
                None
            };
            BackgroundApp {
                pid,
                pids,
                name,
                exe_path,
                mem_mb,
                instance_count,
                icon,
            }
        })
        .collect()
}

/// Terminates a background process safely by PID.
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

/// Terminates all PIDs belonging to a grouped background app. Returns count terminated.
pub fn end_process_group(pids: &[u32]) -> usize {
    let mut ended = 0usize;
    for &pid in pids {
        if end_process_pid(pid) {
            ended += 1;
        }
    }
    ended
}

/// Opens File Explorer with the process's executable selected (safe with spaces & commas!).
pub fn open_process_folder(exe_path: &str) {
    if exe_path.is_empty() {
        return;
    }
    let param = format!("/select,\"{exe_path}\"");
    let wparam: Vec<u16> = param.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = ShellExecuteW(
            None,
            w!("open"),
            w!("explorer.exe"),
            PCWSTR(wparam.as_ptr()),
            None,
            SW_SHOWNORMAL,
        );
    }
}
