//! Non-contending Clipboard History store (Glaze v5.0).
//!
//! Fixes from v4.0:
//! - Uses `GetClipboardSequenceNumber()` so polling NEVER contends with Excel/RDP/password managers
//! - Exposes `delete_item()` & `clear_history()` synced cleanly with `PopoverKind::Clipboard`
//!   so deleted items NEVER resurrect on the next 2s tick
//! - Preserves exact code indentation/whitespace (only skips whitespace-only strings)
//! - Removes the dead legacy Win32 `LISTBOX` dialog that had a recursive `DestroyWindow` bug

use std::sync::{
    atomic::{AtomicU32, Ordering},
    Mutex,
};
use win10ui_platform::clipboard;

static HISTORY: Mutex<Vec<String>> = Mutex::new(Vec::new());
static LAST_SEQ: AtomicU32 = AtomicU32::new(0);
static SUPPRESSED_TOP: Mutex<Option<String>> = Mutex::new(None);

pub fn snapshot_history() -> Vec<String> {
    HISTORY.lock().map(|h| h.clone()).unwrap_or_default()
}

/// Removes an item from persistent in-memory history and suppresses immediate re-capture
/// if that exact string is still sitting on the OS clipboard.
pub fn delete_item(text: &str) {
    if let Ok(mut hist) = HISTORY.lock() {
        hist.retain(|s| s != text);
    }
    if let Ok(mut sup) = SUPPRESSED_TOP.lock() {
        *sup = Some(text.to_string());
    }
    // Advance sequence marker so current clipboard isn't immediately re-polled
    LAST_SEQ.store(clipboard::sequence_number(), Ordering::SeqCst);
}

#[allow(dead_code)]
pub fn clear_history() {
    if let Ok(mut hist) = HISTORY.lock() {
        hist.clear();
    }
    LAST_SEQ.store(clipboard::sequence_number(), Ordering::SeqCst);
}

/// Clears every clipboard entry EXCEPT items currently pinned (`kept`).
pub fn clear_unpinned(pinned: &[String]) {
    if let Ok(mut hist) = HISTORY.lock() {
        hist.retain(|s| pinned.iter().any(|p| p == s));
    }
    LAST_SEQ.store(clipboard::sequence_number(), Ordering::SeqCst);
}

/// Called periodically from the bar tick to capture new clipboard text ONLY when the
/// Windows clipboard sequence number actually changed.
pub fn poll_clipboard_history(max_items: usize) {
    let seq = clipboard::sequence_number();
    let prev = LAST_SEQ.load(Ordering::Relaxed);
    if seq != 0 && seq == prev {
        return;
    }
    LAST_SEQ.store(seq, Ordering::SeqCst);

    let Some(txt) = clipboard::get_clipboard_text() else {
        return;
    };
    if txt.trim().is_empty() {
        return;
    }
    if let Ok(mut sup) = SUPPRESSED_TOP.lock() {
        if sup.as_deref() == Some(txt.as_str()) {
            return;
        }
        *sup = None;
    }
    if let Ok(mut hist) = HISTORY.lock() {
        if hist.first().map(|s| s.as_str()) != Some(txt.as_str()) {
            hist.retain(|s| s != &txt);
            hist.insert(0, txt);
            hist.truncate(max_items.max(10));
        }
    }
}
