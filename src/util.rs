//! Small helpers without Windows: time, dates, random numbers, URL encoding, paths.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Days since 1970-01-01 → (year, month, day). (H. Hinnant's civil_from_days)
pub fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// (year, month, day) → days since 1970-01-01.
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Weekday of "YYYY-MM-DD", 0 = Monday.
pub fn weekday_of(date: &str) -> Option<usize> {
    let mut it = date.get(..10)?.split('-');
    let y: i64 = it.next()?.parse().ok()?;
    let m: u32 = it.next()?.parse().ok()?;
    let d: u32 = it.next()?.parse().ok()?;
    Some((days_from_civil(y, m, d) + 3).rem_euclid(7) as usize)
}

/// "YYYY-MM-DD" (UTC) for a unix time.
pub fn date_str(t: i64) -> String {
    let (y, m, d) = civil(t.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// "YYYY-MM-DD HH:MM:SS" (UTC).
pub fn datetime_str(t: i64) -> String {
    let s = t.rem_euclid(86_400);
    format!("{} {:02}:{:02}:{:02}", date_str(t), s / 3600, s % 3600 / 60, s % 60)
}

/// Small xorshift random generator (not for security).
pub struct Rng(u64);

impl Rng {
    pub fn new() -> Rng {
        let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
        Rng(n ^ 0x9E37_79B9_7F4A_7C15 | 1)
    }
    #[cfg(test)]
    pub fn seeded(s: u64) -> Rng {
        Rng(s | 1)
    }
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    /// 0 ≤ n < max
    pub fn below(&mut self, max: usize) -> usize {
        if max == 0 { 0 } else { (self.next() % max as u64) as usize }
    }
    /// Index chosen by weight; None when all weights are 0.
    pub fn weighted(&mut self, w: &[u32]) -> Option<usize> {
        let total: u64 = w.iter().map(|x| *x as u64).sum();
        if total == 0 {
            return None;
        }
        let mut r = self.next() % total;
        for (i, x) in w.iter().enumerate() {
            if r < *x as u64 {
                return Some(i);
            }
            r -= *x as u64;
        }
        None
    }
}

pub fn url_encode(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => o.push(b as char),
            b' ' => o.push_str("%20"),
            _ => o.push_str(&format!("%{b:02X}")),
        }
    }
    o
}

/// Characters allowed in our file names.
pub fn safe_name(s: &str) -> String {
    let o: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    o.chars().take(60).collect()
}

/// Replaces %NAME% environment variables (like Windows ExpandEnvironmentStrings).
pub fn expand_env(p: &str) -> String {
    let mut out = String::new();
    let mut rest = p;
    while let Some(a) = rest.find('%') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        match after.find('%') {
            Some(b) => {
                let name = &after[..b];
                match std::env::var(name) {
                    Ok(v) if !name.is_empty() => out.push_str(&v),
                    _ => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[b + 1..];
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// %LOCALAPPDATA%\Wallpapers (cache, log, current picture).
/// "56.9496° N, 24.1052° E"
pub fn geo_text(lat: f64, lon: f64) -> String {
    format!("{:.4}° {}, {:.4}° {}", lat.abs(), if lat >= 0.0 { "N" } else { "S" }, lon.abs(), if lon >= 0.0 { "E" } else { "W" })
}

/// Map address for a picture place: the exact point when known, otherwise a search by name
/// (Google Maps also finds texts like "Snowy owl, Ontario, Canada").
pub fn map_url(place: &str, geo: Option<(f64, f64)>) -> Option<String> {
    const BASE: &str = "https://www.google.com/maps/search/?api=1&query=";
    if let Some((la, lo)) = geo {
        return Some(format!("{BASE}{la:.5}%2C{lo:.5}"));
    }
    let p = place.trim();
    (!p.is_empty()).then(|| format!("{BASE}{}", url_encode(p)))
}

pub fn local_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir()).join("Wallpapers")
}

/// Version "1.2.3" → comparable tuple.
pub fn version_tuple(v: &str) -> (u32, u32, u32) {
    let mut p = v.trim().trim_start_matches('v').split(['.', '-']).map(|x| x.parse::<u32>().unwrap_or(0));
    (p.next().unwrap_or(0), p.next().unwrap_or(0), p.next().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_links() {
        assert_eq!(geo_text(56.94961, -24.10516), "56.9496° N, 24.1052° W");
        assert_eq!(map_url("", None), None);
        assert_eq!(map_url("Fitz Roy, Argentina", None).unwrap(), "https://www.google.com/maps/search/?api=1&query=Fitz%20Roy%2C%20Argentina");
        assert!(map_url("x", Some((-49.27, -73.04))).unwrap().ends_with("query=-49.27000%2C-73.04000"));
    }

    #[test]
    fn dates() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(days_from_civil(2026, 12, 11), 20_798);
        assert_eq!(civil(20_798), (2026, 12, 11));
        assert_eq!(weekday_of("2026-12-11"), Some(4)); // Friday
        assert_eq!(weekday_of("2026-12-14"), Some(0)); // Monday
        assert_eq!(date_str(20_798 * 86_400 + 3600), "2026-12-11");
        assert_eq!(datetime_str(3661), "1970-01-01 01:01:01");
    }

    #[test]
    fn weighted_pick() {
        let mut r = Rng::seeded(42);
        let mut hits = [0u32; 3];
        for _ in 0..10_000 {
            hits[r.weighted(&[10, 0, 30]).unwrap()] += 1;
        }
        assert_eq!(hits[1], 0);
        assert!(hits[2] > hits[0] * 2, "{hits:?}");
        assert_eq!(r.weighted(&[0, 0]), None);
    }

    #[test]
    fn encode_and_names() {
        assert_eq!(url_encode("calm sea, 4k"), "calm%20sea%2C%204k");
        assert_eq!(safe_name("a/b c.jpg"), "a_b_c_jpg");
        assert_eq!(version_tuple("v0.10.2"), (0, 10, 2));
        assert!(version_tuple("0.1.10") > version_tuple("0.1.9"));
        std::env::set_var("WP_TEST_X", "C:\\Users\\me");
        assert_eq!(expand_env("%WP_TEST_X%\\Pictures"), "C:\\Users\\me\\Pictures");
        assert_eq!(expand_env("100% sure"), "100% sure");
    }
}
