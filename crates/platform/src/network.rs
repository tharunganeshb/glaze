//! Accurate live network download/upload throughput sampler (`GetIfTable2`).
//!
//! Glaze v5.0 fixes:
//! - Filters out NDIS LightWeight Filters (`FilterInterface` bit) and virtual tunnels (`131`)
//!   + requires hardware connector presence, eliminating the 3×–6× speed double-counting on Win10
//! - Tracks octets per `InterfaceLuid` in a `HashMap`, eliminating multi-GB/s spikes when an
//!   adapter connects or wakes up

use std::collections::HashMap;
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
    prev_by_luid: HashMap<u64, (u64, u64)>,
    prev_at: Option<Instant>,
}

impl NetworkSampler {
    pub fn sample(&mut self) -> NetworkSpeed {
        let mut current: HashMap<u64, (u64, u64)> = HashMap::new();
        unsafe {
            let mut tbl: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
            if GetIfTable2(&mut tbl).is_ok() && !tbl.is_null() {
                let count = (*tbl).NumEntries as usize;
                let rows = std::slice::from_raw_parts((*tbl).Table.as_ptr(), count);
                for r in rows {
                    // Skip loopback (24), tunnel (131), and non-Up interfaces
                    if r.Type == 24 || r.Type == 131 || r.OperStatus != IfOperStatusUp {
                        continue;
                    }
                    // InterfaceAndOperStatusFlags bitfield:
                    // bit 0 (0x01) = HardwareInterface
                    // bit 1 (0x02) = FilterInterface (NDIS LWF — causes 3x-6x double-counting!)
                    // bit 2 (0x04) = ConnectorPresent
                    let flags = r.InterfaceAndOperStatusFlags._bitfield;
                    let is_filter = (flags & 0x02) != 0;
                    let is_hw_or_conn = (flags & 0x05) != 0;
                    if is_filter || !is_hw_or_conn {
                        continue;
                    }
                    current.insert(r.InterfaceLuid.Value, (r.InOctets, r.OutOctets));
                }
                FreeMibTable(tbl as *const _);
            }
        }

        let now = Instant::now();
        let speed = if let Some(prev) = self.prev_at {
            let dt = now.saturating_duration_since(prev).as_secs_f32().max(0.2);
            let mut delta_in = 0u64;
            let mut delta_out = 0u64;
            for (&luid, &(cur_in, cur_out)) in &current {
                if let Some(&(old_in, old_out)) = self.prev_by_luid.get(&luid) {
                    if cur_in >= old_in {
                        delta_in = delta_in.saturating_add(cur_in - old_in);
                    }
                    if cur_out >= old_out {
                        delta_out = delta_out.saturating_add(cur_out - old_out);
                    }
                }
            }
            NetworkSpeed {
                down_kbps: (delta_in as f32 / 1024.0) / dt,
                up_kbps: (delta_out as f32 / 1024.0) / dt,
            }
        } else {
            NetworkSpeed::default()
        };

        self.prev_by_luid = current;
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
