//! Notification feed for Glaze's native Rust Action Center drawer.
//!
//! Zero background WPN polling (avoids the 24 MB/s WpnUserService disk-write bug found in
//! competing shells). Stores persistent Glaze + session events cleanly in memory and lets
//! users toggle Focus Assist / DND and clear notifications with one click.

use windows::Win32::System::SystemInformation::GetLocalTime;

#[derive(Clone, Debug)]
pub struct ShellNotification {
    pub id: u64,
    pub app: String,
    pub title: String,
    pub body: String,
    pub time_label: String,
}

#[derive(Default)]
pub struct NotificationStore {
    next_id: u64,
    pub items: Vec<ShellNotification>,
}

impl NotificationStore {
    pub fn push(&mut self, app: impl Into<String>, title: impl Into<String>, body: impl Into<String>) {
        self.next_id += 1;
        let lt = unsafe { GetLocalTime() };
        let time_label = format!("{:02}:{:02}", lt.wHour, lt.wMinute);
        self.items.insert(
            0,
            ShellNotification {
                id: self.next_id,
                app: app.into(),
                title: title.into(),
                body: body.into(),
                time_label,
            },
        );
        if self.items.len() > 24 {
            self.items.truncate(24);
        }
    }

    pub fn dismiss(&mut self, id: u64) {
        self.items.retain(|n| n.id != id);
    }

    pub fn clear_all(&mut self) {
        self.items.clear();
    }
}
