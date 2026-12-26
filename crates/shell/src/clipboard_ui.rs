//! Clipboard History + Smart-Paste Manager (Win+Alt+V).
//!
//! Stores recent copied text in memory, lets you click to copy back, or apply
//! Smart-Paste transforms (Strip URL Trackers, Pretty JSON, Single-Line).

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use win10ui_core::transform::{smart_paste, SmartPasteMode};
use win10ui_platform::clipboard;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetDlgItem, RegisterClassW, SendMessageW,
    SetWindowTextW, ShowWindow, CS_HREDRAW, CS_VREDRAW, HMENU, SW_SHOW, WM_COMMAND, WM_DESTROY,
    WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_OVERLAPPED, WS_SYSMENU, WS_VISIBLE, WS_VSCROLL,
};

static CLIP_OPEN: AtomicBool = AtomicBool::new(false);
static HISTORY: Mutex<Vec<String>> = Mutex::new(Vec::new());

const LB_ADDSTRING: u32 = 0x0180;
const LB_GETCURSEL: u32 = 0x0188;
const ID_LIST: usize = 501;
const ID_COPY: usize = 502;
const ID_CLEAN_URL: usize = 503;
const ID_PRETTY_JSON: usize = 504;
const ID_STATUS: usize = 599;

pub fn snapshot_history() -> Vec<String> {
    HISTORY.lock().map(|h| h.clone()).unwrap_or_default()
}

/// Called periodically from the bar tick to capture new clipboard text.
pub fn poll_clipboard_history(max_items: usize) {
    let Some(txt) = clipboard::get_clipboard_text() else {
        return;
    };
    let trimmed = txt.trim();
    if trimmed.is_empty() {
        return;
    }
    if let Ok(mut hist) = HISTORY.lock() {
        if hist.first().map(|s| s.as_str()) != Some(trimmed) {
            hist.retain(|s| s != trimmed);
            hist.insert(0, trimmed.to_string());
            hist.truncate(max_items);
        }
    }
}

#[allow(dead_code)]
pub fn open_clipboard_window() {
    if CLIP_OPEN.swap(true, Ordering::SeqCst) {
        return;
    }
    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else {
            CLIP_OPEN.store(false, Ordering::SeqCst);
            return;
        };
        let cls = w!("Win10BetterUIClipboardClass");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(clip_proc),
            hInstance: hinst.into(),
            lpszClassName: cls,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let Ok(hwnd) = CreateWindowExW(
            Default::default(),
            cls,
            w!("Clipboard & Smart Paste — Win10 Better UI"),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            340,
            180,
            500,
            360,
            None,
            None,
            Some(hinst.into()),
            None,
        ) else {
            CLIP_OPEN.store(false, Ordering::SeqCst);
            return;
        };

        let lb = CreateWindowExW(
            Default::default(),
            w!("LISTBOX"),
            w!(""),
            WS_CHILD | WS_VISIBLE | WS_BORDER | WS_VSCROLL,
            14,
            14,
            456,
            220,
            Some(hwnd),
            Some(HMENU(ID_LIST as *mut _)),
            None,
            None,
        );

        if let Ok(lb_hwnd) = lb {
            if let Ok(hist) = HISTORY.lock() {
                for item in hist.iter() {
                    let preview: String = item.replace('\n', " ").chars().take(90).collect();
                    let wtxt: Vec<u16> = preview.encode_utf16().chain(std::iter::once(0)).collect();
                    let _ = SendMessageW(
                        lb_hwnd,
                        LB_ADDSTRING,
                        Some(WPARAM(0)),
                        Some(LPARAM(wtxt.as_ptr() as isize)),
                    );
                }
            }
        }

        btn(hwnd, ID_COPY, "Copy Selected", 14, 246, 144, 30);
        btn(hwnd, ID_CLEAN_URL, "Clean URL Trackers", 166, 246, 150, 30);
        btn(hwnd, ID_PRETTY_JSON, "Pretty JSON", 324, 246, 146, 30);

        let _ = CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("Select an entry above to copy or smart-transform."),
            WS_CHILD | WS_VISIBLE,
            14,
            286,
            456,
            28,
            Some(hwnd),
            Some(HMENU(ID_STATUS as *mut _)),
            None,
            None,
        );

        let _ = ShowWindow(hwnd, SW_SHOW);
    }
}

unsafe fn btn(parent: HWND, id: usize, label: &str, x: i32, y: i32, w: i32, h: i32) {
    let wtxt: Vec<u16> = label.encode_utf16().chain(std::iter::once(0)).collect();
    let _ = CreateWindowExW(
        Default::default(),
        w!("BUTTON"),
        PCWSTR(wtxt.as_ptr()),
        WS_CHILD | WS_VISIBLE,
        x,
        y,
        w,
        h,
        Some(parent),
        Some(HMENU(id as *mut _)),
        None,
        None,
    );
}

unsafe extern "system" fn clip_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            if matches!(id, ID_COPY | ID_CLEAN_URL | ID_PRETTY_JSON) {
                if let Ok(lb) = GetDlgItem(Some(hwnd), ID_LIST as i32) {
                    let sel = SendMessageW(lb, LB_GETCURSEL, Some(WPARAM(0)), Some(LPARAM(0))).0;
                    if sel >= 0 {
                        let chosen = HISTORY
                            .lock()
                            .ok()
                            .and_then(|h| h.get(sel as usize).cloned());
                        if let Some(raw) = chosen {
                            let final_txt = match id {
                                ID_CLEAN_URL => smart_paste(&raw, SmartPasteMode::StripUrlTrackers),
                                ID_PRETTY_JSON => smart_paste(&raw, SmartPasteMode::PrettyJson),
                                _ => raw,
                            };
                            let _ = clipboard::set_clipboard_text(&final_txt);
                            if let Ok(lbl) = GetDlgItem(Some(hwnd), ID_STATUS as i32) {
                                let _ = SetWindowTextW(lbl, w!("Copied to clipboard!"));
                            }
                        }
                    }
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            CLIP_OPEN.store(false, Ordering::SeqCst);
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
