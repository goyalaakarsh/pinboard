use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct DailyForecast {
    pub date: String,
    pub temp_max_c: f32,
    pub temp_min_c: f32,
    pub code: i32,
}

#[derive(Debug, Clone)]
pub struct WeatherSnapshot {
    pub city_display: String,
    pub temp_c: f32,
    pub feels_like_c: f32,
    pub humidity: i32,
    pub wind_kmh: f32,
    pub code: i32,
    pub is_day: bool,
    pub daily: Vec<DailyForecast>,
    pub fetched_at: Instant,
}

#[derive(Debug, Clone)]
pub enum WeatherEntry {
    Loading,
    Ready(WeatherSnapshot),
    Error { msg: String, failed_at: Instant, attempts: u32 },
}

pub struct WeatherService {
    cache: Arc<Mutex<HashMap<String, WeatherEntry>>>,
    inflight: Arc<Mutex<std::collections::HashSet<String>>>,
}

impl WeatherService {
    pub fn new() -> Self {
        Self {
            cache: Arc::new(Mutex::new(HashMap::new())),
            inflight: Arc::new(Mutex::new(std::collections::HashSet::new())),
        }
    }

    fn retry_backoff(attempts: u32) -> Duration {
        match attempts {
            0 | 1 => Duration::from_secs(30),
            2 => Duration::from_secs(120),
            _ => Duration::from_secs(600),
        }
    }

    /// Returns cached entry (if any) and triggers a non-blocking background fetch
    /// when missing, stale (>15m), forced, or past exponential offline retry backoff.
    pub fn get_or_fetch(&self, city: &str, force: bool) -> WeatherEntry {
        let key = city.trim().to_lowercase();
        if key.is_empty() {
            return WeatherEntry::Error {
                msg: "Set a city name".into(),
                failed_at: Instant::now(),
                attempts: 1,
            };
        }

        let (needs_fetch, prev_attempts) = {
            let guard = self.cache.lock().unwrap();
            match guard.get(&key) {
                Some(WeatherEntry::Ready(snap)) => {
                    (force || snap.fetched_at.elapsed() >= Duration::from_secs(900), 0)
                }
                Some(WeatherEntry::Loading) => (false, 0),
                Some(WeatherEntry::Error { failed_at, attempts, .. }) => {
                    (force || failed_at.elapsed() >= Self::retry_backoff(*attempts), *attempts)
                }
                None => (true, 0),
            }
        };

        if needs_fetch {
            let mut inf = self.inflight.lock().unwrap();
            if inf.insert(key.clone()) {
                drop(inf);
                {
                    let mut guard = self.cache.lock().unwrap();
                    guard.insert(key.clone(), WeatherEntry::Loading);
                }
                let cache = Arc::clone(&self.cache);
                let inflight = Arc::clone(&self.inflight);
                let city_owned = city.trim().to_string();
                let key_owned = key.clone();
                std::thread::spawn(move || {
                    let result = fetch_open_meteo(&city_owned);
                    let entry = match result {
                        Ok(snap) => WeatherEntry::Ready(snap),
                        Err(msg) => WeatherEntry::Error {
                            msg,
                            failed_at: Instant::now(),
                            attempts: prev_attempts.saturating_add(1),
                        },
                    };
                    if let Ok(mut g) = cache.lock() {
                        g.insert(key_owned.clone(), entry);
                    }
                    if let Ok(mut inf) = inflight.lock() {
                        inf.remove(&key_owned);
                    }
                });
            }
        }

        self.cache
            .lock()
            .unwrap()
            .get(&key)
            .cloned()
            .unwrap_or(WeatherEntry::Loading)
    }
}

fn silent_curl(url: &str) -> Result<String, String> {
    let mut cmd = std::process::Command::new("curl.exe");
    cmd.args(["-sS", "--fail", "--max-time", "8", url]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = cmd.output().map_err(|e| format!("curl unavailable: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).to_lowercase();
        if stderr.contains("could not resolve") {
            return Err("Offline — retrying automatically".into());
        } else if stderr.contains("timed out") {
            return Err("Weather timeout — retrying".into());
        } else {
            return Err("Network error fetching weather".into());
        }
    }
    String::from_utf8(out.stdout).map_err(|e| format!("Invalid UTF-8: {e}"))
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn fetch_open_meteo(city: &str) -> Result<WeatherSnapshot, String> {
    let geo_url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&language=en&format=json",
        url_encode(city)
    );
    let geo_raw = silent_curl(&geo_url)?;
    let geo_json: serde_json::Value =
        serde_json::from_str(&geo_raw).map_err(|e| format!("Bad geocode JSON: {e}"))?;
    let first = geo_json
        .get("results")
        .and_then(|r| r.as_array())
        .and_then(|a| a.first())
        .ok_or_else(|| format!("City not found: {city}"))?;

    let lat = first.get("latitude").and_then(|v| v.as_f64()).ok_or("Missing latitude")?;
    let lon = first.get("longitude").and_then(|v| v.as_f64()).ok_or("Missing longitude")?;
    let name = first.get("name").and_then(|v| v.as_str()).unwrap_or(city);
    let cc = first.get("country_code").and_then(|v| v.as_str()).unwrap_or("");
    let city_display = if cc.is_empty() {
        name.to_string()
    } else {
        format!("{name}, {cc}")
    };

    let wx_url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&current=temperature_2m,relative_humidity_2m,apparent_temperature,weather_code,wind_speed_10m,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=4"
    );
    let wx_raw = silent_curl(&wx_url)?;
    let wx_json: serde_json::Value =
        serde_json::from_str(&wx_raw).map_err(|e| format!("Bad forecast JSON: {e}"))?;

    let cur = wx_json.get("current").ok_or("Missing current weather")?;
    let temp_c = cur.get("temperature_2m").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let feels_like_c = cur.get("apparent_temperature").and_then(|v| v.as_f64()).unwrap_or(temp_c as f64) as f32;
    let humidity = cur.get("relative_humidity_2m").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
    let wind_kmh = cur.get("wind_speed_10m").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let code = cur.get("weather_code").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
    let is_day = cur.get("is_day").and_then(|v| v.as_i64()).unwrap_or(1) == 1;

    let mut daily = Vec::new();
    if let Some(d) = wx_json.get("daily") {
        let times = d.get("time").and_then(|v| v.as_array());
        let maxs = d.get("temperature_2m_max").and_then(|v| v.as_array());
        let mins = d.get("temperature_2m_min").and_then(|v| v.as_array());
        let codes = d.get("weather_code").and_then(|v| v.as_array());
        if let (Some(t), Some(hi), Some(lo), Some(cd)) = (times, maxs, mins, codes) {
            for i in 0..t.len().min(4) {
                let date = t[i].as_str().unwrap_or("").to_string();
                let short_date = if date.len() >= 10 { date[5..10].to_string() } else { date };
                daily.push(DailyForecast {
                    date: short_date,
                    temp_max_c: hi.get(i).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                    temp_min_c: lo.get(i).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                    code: cd.get(i).and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                });
            }
        }
    }

    Ok(WeatherSnapshot {
        city_display,
        temp_c,
        feels_like_c,
        humidity,
        wind_kmh,
        code,
        is_day,
        daily,
        fetched_at: Instant::now(),
    })
}

pub fn format_temp(temp_c: f32, use_fahrenheit: bool) -> String {
    if use_fahrenheit {
        format!("{:.0}°F", temp_c * 9.0 / 5.0 + 32.0)
    } else {
        format!("{:.0}°C", temp_c)
    }
}

pub fn wmo_label(code: i32) -> &'static str {
    match code {
        0 => "Clear",
        1 => "Mostly Clear",
        2 => "Partly Cloudy",
        3 => "Overcast",
        45 | 48 => "Foggy",
        51 | 53 | 55 | 56 | 57 => "Drizzle",
        61 | 63 | 65 | 66 | 67 => "Rain",
        71 | 73 | 75 | 77 => "Snow",
        80..=82 => "Showers",
        85 | 86 => "Snow Showers",
        95 | 96 | 99 => "Thunderstorm",
        _ => "Cloudy",
    }
}

pub fn wmo_icon(code: i32, is_day: bool) -> &'static str {
    match code {
        0 | 1 => if is_day { "☀" } else { "☾" },
        2 => "⛅",
        3 => "☁",
        45 | 48 => "≈",
        51..=67 | 80..=82 => "☔",
        71..=77 | 85 | 86 => "❄",
        95..=99 => "⚡",
        _ => "☁",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_encodes_spaces_and_punctuation() {
        assert_eq!(url_encode("New York"), "New%20York");
        assert_eq!(url_encode("Bengaluru"), "Bengaluru");
    }

    #[test]
    fn formats_temp_c_and_f() {
        assert_eq!(format_temp(0.0, false), "0°C");
        assert_eq!(format_temp(0.0, true), "32°F");
        assert_eq!(format_temp(25.0, true), "77°F");
    }

    #[test]
    fn wmo_codes_map_cleanly() {
        assert_eq!(wmo_label(0), "Clear");
        assert_eq!(wmo_label(95), "Thunderstorm");
        assert_eq!(wmo_icon(0, true), "☀");
        assert_eq!(wmo_icon(0, false), "☾");
    }
}
