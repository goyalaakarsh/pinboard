use crate::platform::{read_battery, BatterySnapshot};
use std::collections::VecDeque;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{Disks, Networks, System};

pub struct DiskSnapshot {
    pub mount: String,
    pub used_gb: f64,
    pub total_gb: f64,
}

pub struct Telemetry {
    sys: Option<System>,
    networks: Option<Networks>,
    disks: Option<Disks>,
    last_sample: Instant,
    last_disk_sample: Instant,
    last_battery_sample: Instant,
    pub cpu_pct: f32,
    pub mem_used_gb: f64,
    pub mem_total_gb: f64,
    pub rx_bps: f64,
    pub tx_bps: f64,
    pub total_rx_mb: f64,
    pub total_tx_mb: f64,
    pub uptime_secs: u64,
    pub host_name: String,
    #[allow(dead_code)]
    pub os_name: String,
    pub cpu_cores: usize,
    pub disks_list: Vec<DiskSnapshot>,
    pub cpu_history: VecDeque<f32>,
    pub ram_history: VecDeque<f32>,
    pub net_history: VecDeque<f32>,
    pub battery: BatterySnapshot,
}

impl Telemetry {
    /// Zero-cost init: allocates `sysinfo` handles lazily only when a system widget is enabled!
    pub fn new() -> Self {
        let host_name = System::host_name().unwrap_or_else(|_| "Windows PC".into());
        let os_name = System::long_os_version().unwrap_or_else(|_| "Windows".into());
        Self {
            sys: None,
            networks: None,
            disks: None,
            last_sample: Instant::now(),
            last_disk_sample: Instant::now(),
            last_battery_sample: Instant::now(),
            cpu_pct: 0.0,
            mem_used_gb: 0.0,
            mem_total_gb: 1.0,
            rx_bps: 0.0,
            tx_bps: 0.0,
            total_rx_mb: 0.0,
            total_tx_mb: 0.0,
            uptime_secs: System::uptime().unwrap_or(0),
            host_name,
            os_name,
            cpu_cores: 0,
            disks_list: Vec::new(),
            cpu_history: VecDeque::from(vec![0.0; 48]),
            ram_history: VecDeque::from(vec![0.0; 48]),
            net_history: VecDeque::from(vec![0.0; 48]),
            battery: read_battery(),
        }
    }

    pub fn sample_selective(&mut self, need_sys: bool, need_net: bool, need_disk: bool, need_battery: bool) {
        if need_battery && self.last_battery_sample.elapsed().as_secs() >= 5 {
            self.battery = read_battery();
            self.last_battery_sample = Instant::now();
        }
        if !need_sys && !need_net && !need_disk {
            return;
        }

        let mut initialized_now = false;
        if (need_sys || need_net) && self.sys.is_none() {
            if let Ok(mut sys) = System::new_all() {
                sys.refresh_cpu_usage();
                sys.refresh_memory();
                self.cpu_cores = sys.cpus().len();
                self.sys = Some(sys);
                initialized_now = true;
            }
        }
        if need_net && self.networks.is_none() {
            self.networks = Networks::new_with_refreshed_list().ok();
            initialized_now = true;
        }
        if need_disk && self.disks.is_none() {
            self.disks = Disks::new_with_refreshed_list().ok();
            self.refresh_disks();
        }

        let elapsed = self.last_sample.elapsed().as_secs_f64();
        if !initialized_now && elapsed < 1.0 {
            return;
        }
        let dt = elapsed.max(0.05);
        self.last_sample = Instant::now();

        if need_sys {
            if let Some(sys) = self.sys.as_mut() {
                sys.refresh_cpu_usage();
                sys.refresh_memory();
                self.cpu_pct = sys.global_cpu_usage().clamp(0.0, 100.0);
                self.mem_used_gb = sys.used_memory() as f64 / 1_073_741_824.0;
                self.mem_total_gb = (sys.total_memory() as f64 / 1_073_741_824.0).max(0.1);
                self.uptime_secs = System::uptime().unwrap_or(self.uptime_secs);
            }
            let ram_pct = ((self.mem_used_gb / self.mem_total_gb) * 100.0) as f32;
            push_ring(&mut self.cpu_history, self.cpu_pct, 48);
            push_ring(&mut self.ram_history, ram_pct.clamp(0.0, 100.0), 48);
        }

        if need_net {
            if let Some(networks) = self.networks.as_mut() {
                let _ = networks.refresh(false);
                let (mut rx_delta, mut tx_delta) = (0u64, 0u64);
                for (_, data) in networks.iter() {
                    rx_delta += data.received();
                    tx_delta += data.transmitted();
                }
                self.rx_bps = rx_delta as f64 / dt;
                self.tx_bps = tx_delta as f64 / dt;
                self.total_rx_mb += rx_delta as f64 / 1_048_576.0;
                self.total_tx_mb += tx_delta as f64 / 1_048_576.0;
                let net_kb = ((self.rx_bps + self.tx_bps) / 1024.0) as f32;
                push_ring(&mut self.net_history, net_kb, 48);
            }
        }

        if need_disk && self.last_disk_sample.elapsed().as_secs() >= 30 {
            self.refresh_disks();
        }
    }

    pub fn refresh_disks(&mut self) {
        let Some(disks) = self.disks.as_mut() else {
            return;
        };
        let _ = disks.refresh(false);
        self.disks_list = disks
            .iter()
            .map(|d| {
                let total = d.total_space() as f64 / 1_073_741_824.0;
                let avail = d.available_space() as f64 / 1_073_741_824.0;
                DiskSnapshot {
                    mount: d.mount_point().to_string_lossy().into_owned(),
                    used_gb: (total - avail).max(0.0),
                    total_gb: total.max(0.1),
                }
            })
            .filter(|d| d.total_gb > 1.0)
            .collect();
        self.disks_list.sort_by(|a, b| a.mount.cmp(&b.mount));
        self.last_disk_sample = Instant::now();
    }
}

fn push_ring(ring: &mut VecDeque<f32>, val: f32, cap: usize) {
    if ring.len() >= cap {
        ring.pop_front();
    }
    ring.push_back(val);
}

pub fn format_rate(bps: f64) -> String {
    if bps >= 1_048_576.0 {
        format!("{:.1} MB/s", bps / 1_048_576.0)
    } else if bps >= 1024.0 {
        format!("{:.0} KB/s", bps / 1024.0)
    } else {
        format!("{:.0} B/s", bps)
    }
}

pub fn format_uptime(secs: u64) -> String {
    let days = secs / 86_400;
    let hrs = (secs % 86_400) / 3600;
    let mins = (secs % 3600) / 60;
    if days > 0 {
        format!("{days}d {hrs}h {mins}m")
    } else if hrs > 0 {
        format!("{hrs}h {mins}m")
    } else {
        format!("{mins}m")
    }
}

pub fn format_duration_hm(secs: u32) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    if h > 0 {
        format!("{h}h {m}m")
    } else {
        format!("{m}m")
    }
}

pub fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Pure-Rust local wall-clock calculation with configurable UTC offset minutes.
pub fn current_local_parts(offset_minutes: i32) -> (u32, u32, u32, u32, u32, u32, &'static str, f32) {
    let secs = unix_now_secs() as i64 + (offset_minutes as i64) * 60;
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400) as u32;
    let hour = sod / 3600;
    let min = (sod % 3600) / 60;
    let sec = sod % 60;
    let day_progress = sod as f32 / 86_400.0;

    // Civil date from Unix days (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let year = (if m <= 2 { y + 1 } else { y }) as u32;

    let dow = (days + 4).rem_euclid(7) as usize;
    let weekday = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][dow];
    (year, m, d, hour, min, sec, weekday, day_progress)
}

pub fn format_relative_offset(city_offset_min: i32, local_offset_min: i32) -> String {
    let diff = city_offset_min - local_offset_min;
    if diff == 0 {
        return "Local".into();
    }
    let sign = if diff > 0 { "+" } else { "-" };
    let abs = diff.abs();
    let h = abs / 60;
    let m = abs % 60;
    if m == 0 {
        format!("{sign}{h}h")
    } else {
        format!("{sign}{h}h{m:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_rates_and_uptime() {
        assert_eq!(format_rate(512.0), "512 B/s");
        assert_eq!(format_rate(2048.0), "2 KB/s");
        assert_eq!(format_rate(2_097_152.0), "2.0 MB/s");
        assert_eq!(format_uptime(90_060), "1d 1h 1m");
        assert_eq!(format_duration_hm(3720), "1h 2m");
    }

    #[test]
    fn formats_relative_offsets_cleanly() {
        assert_eq!(format_relative_offset(330, 330), "Local");
        assert_eq!(format_relative_offset(0, 330), "-5h30");
        assert_eq!(format_relative_offset(540, 330), "+3h30");
        assert_eq!(format_relative_offset(60, 0), "+1h");
    }
}
