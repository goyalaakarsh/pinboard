use std::collections::VecDeque;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{Disks, Networks, System};

pub struct DiskSnapshot {
    pub mount: String,
    pub used_gb: f64,
    pub total_gb: f64,
}

pub struct Telemetry {
    sys: System,
    networks: Networks,
    disks: Disks,
    last_sample: Instant,
    last_disk_sample: Instant,
    pub cpu_pct: f32,
    pub mem_used_gb: f64,
    pub mem_total_gb: f64,
    pub rx_bps: f64,
    pub tx_bps: f64,
    pub total_rx_mb: f64,
    pub total_tx_mb: f64,
    pub uptime_secs: u64,
    pub host_name: String,
    pub os_name: String,
    pub cpu_cores: usize,
    pub disks_list: Vec<DiskSnapshot>,
    pub cpu_history: VecDeque<f32>,
    pub net_history: VecDeque<f32>,
}

impl Telemetry {
    pub fn new() -> Self {
        let mut sys = System::new_all().expect("failed to initialize sysinfo");
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        let networks = Networks::new_with_refreshed_list().expect("failed to init networks");
        let disks = Disks::new_with_refreshed_list().expect("failed to init disks");

        let host_name = System::host_name().unwrap_or_else(|_| "Windows PC".into());
        let os_name = System::long_os_version().unwrap_or_else(|_| "Windows".into());
        let cpu_cores = sys.cpus().len();

        let mut t = Self {
            sys,
            networks,
            disks,
            last_sample: Instant::now(),
            last_disk_sample: Instant::now(),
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
            cpu_cores,
            disks_list: Vec::new(),
            cpu_history: VecDeque::from(vec![0.0; 48]),
            net_history: VecDeque::from(vec![0.0; 48]),
        };
        t.refresh_disks();
        t.sample(true);
        t
    }

    pub fn refresh_disks(&mut self) {
        let _ = self.disks.refresh(false);
        self.disks_list = self
            .disks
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

    /// Lightweight 1-second tick (zero subprocesses, <0.2ms!)
    pub fn sample(&mut self, force: bool) -> bool {
        let elapsed = self.last_sample.elapsed().as_secs_f64();
        if !force && elapsed < 1.0 {
            return false;
        }
        let dt = elapsed.max(0.05);
        self.last_sample = Instant::now();

        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.cpu_pct = self.sys.global_cpu_usage().clamp(0.0, 100.0);
        self.mem_used_gb = self.sys.used_memory() as f64 / 1_073_741_824.0;
        self.mem_total_gb = (self.sys.total_memory() as f64 / 1_073_741_824.0).max(0.1);
        self.uptime_secs = System::uptime().unwrap_or(self.uptime_secs);

        let _ = self.networks.refresh(false);
        let (mut rx_delta, mut tx_delta) = (0u64, 0u64);
        for (_, data) in &self.networks {
            rx_delta += data.received();
            tx_delta += data.transmitted();
        }
        self.rx_bps = rx_delta as f64 / dt;
        self.tx_bps = tx_delta as f64 / dt;
        self.total_rx_mb += rx_delta as f64 / 1_048_576.0;
        self.total_tx_mb += tx_delta as f64 / 1_048_576.0;

        if self.cpu_history.len() >= 48 {
            self.cpu_history.pop_front();
        }
        self.cpu_history.push_back(self.cpu_pct);

        let net_kb = ((self.rx_bps + self.tx_bps) / 1024.0) as f32;
        if self.net_history.len() >= 48 {
            self.net_history.pop_front();
        }
        self.net_history.push_back(net_kb);

        // Refresh disks every 30s only
        if self.last_disk_sample.elapsed().as_secs() >= 30 {
            self.refresh_disks();
        }
        true
    }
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

/// Pure-Rust local wall-clock calculation with configurable UTC offset minutes.
pub fn current_local_parts(offset_minutes: i32) -> (u32, u32, u32, u32, u32, u32, &'static str, f32) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + (offset_minutes as i64) * 60;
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
