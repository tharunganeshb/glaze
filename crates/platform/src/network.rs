//! Live network download/upload throughput sampler (`GetIfTable2`).

use std::time::Instant;
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;

#[derive(Clone, Copy, Debug, Default)]
pub struct NetworkSpeed {
    pub down_kbps: f32,
    pub up_kbps: f32,
}

#[derive(Default)]
pub struct NetworkSampler {
    prev_in: u64,
    prev_out: u64,
    prev_at: Option<Instant>,
}

impl NetworkSampler {
    pub fn sample(&mut self) -> NetworkSpeed {
        let (mut total_in, mut total_out) = (0u64, 0u64);
        unsafe {
            let mut tbl: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
            if GetIfTable2(&mut tbl).is_ok() && !tbl.is_null() {
                let count = (*tbl).NumEntries as usize;
                let rows = std::slice::from_raw_parts((*tbl).Table.as_ptr(), count);
                for r in rows {
                    // Skip loopback (type 24) and down interfaces
                    if r.Type != 24 && r.OperStatus == IfOperStatusUp {
                        total_in = total_in.saturating_add(r.InOctets);
                        total_out = total_out.saturating_add(r.OutOctets);
                    }
                }
                FreeMibTable(tbl as *const _);
            }
        }

        let now = Instant::now();
        let speed = if let Some(prev) = self.prev_at {
            let dt = now.saturating_duration_since(prev).as_secs_f32().max(0.2);
            NetworkSpeed {
                down_kbps: (total_in.saturating_sub(self.prev_in) as f32 / 1024.0) / dt,
                up_kbps: (total_out.saturating_sub(self.prev_out) as f32 / 1024.0) / dt,
            }
        } else {
            NetworkSpeed::default()
        };

        self.prev_in = total_in;
        self.prev_out = total_out;
        self.prev_at = Some(now);
        speed
    }
}

pub fn format_speed(kbps: f32) -> String {
    if kbps >= 1024.0 {
        format!("{:.1} MB/s", kbps / 1024.0)
    } else if kbps >= 10.0 {
        format!("{:.0} KB/s", kbps)
    } else {
        format!("{:.1} KB/s", kbps)
    }
}
