//! All settings, saved as an INI file: %APPDATA%\Wallpapers\settings.ini

use crate::i18n::Lang;
use crate::secret;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Number of picture categories (without the own-words category).
pub const NCAT: usize = 13;
pub const CATEGORIES: [&str; NCAT] = [
    "cat_flowers", "cat_landscapes", "cat_cities", "cat_space", "cat_sea", "cat_mountains",
    "cat_forest", "cat_animals", "cat_abstract", "cat_cars", "cat_minimal", "cat_newyear", "cat_fireworks",
];
/// Index of "Space" (the only category NASA pictures are used for).
pub const CAT_SPACE: usize = 3;
/// Pseudo category for the user's own search words.
pub const CAT_OWN: usize = NCAT;
/// Share of the own-words category when words are given.
pub const OWN_WEIGHT: u32 = 20;

/// English search words for each category (used by the picture services and AI prompts).
pub const CATEGORY_QUERY: [&str; NCAT] = [
    "flowers", "landscape nature", "city skyline", "space galaxy nebula", "sea ocean coast", "mountains",
    "forest", "wild animals", "abstract art", "sports cars", "minimalist", "new year", "fireworks",
];

/// Extra words for AI pictures (the search words above are kept short for the picture services).
pub const CATEGORY_AI_EXTRA: [&str; NCAT] = [
    "", "", "", "", "", "", "", "", "", "", "",
    "celebration 2027, festive lights, snow, midnight", "over a city at night, colorful sky",
];

/// The year of the category "New Year ..." (the name is in i18n: cat_newyear).
pub const NEW_YEAR: u32 = 2027;

/// Only pictures uploaded in the last N days (0 = any age). For "New Year 2027" the old pictures
/// (and posters of earlier years) are not wanted.
pub const CATEGORY_FRESH_DAYS: [u32; NCAT] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 120, 0];

/// Where updates come from: <this>/latest.json and latest.json.sig of the newest GitHub release.
pub const DEFAULT_UPDATE_URL: &str = "https://github.com/sergejsparamonov-hub/Wallpapers/releases/latest/download";

pub const SOURCES: [&str; 7] = ["src_bing", "src_wallhaven", "src_nasa", "src_unsplash", "src_pexels", "src_local", "src_ai"];
pub const SRC_BING: usize = 0;
pub const SRC_WALLHAVEN: usize = 1;
pub const SRC_NASA: usize = 2;
pub const SRC_UNSPLASH: usize = 3;
pub const SRC_PEXELS: usize = 4;
pub const SRC_LOCAL: usize = 5;
pub const SRC_AI: usize = 6;

pub const INTERVALS: [(&str, u32); 10] = [
    ("int_15m", 15), ("int_30m", 30), ("int_1h", 60), ("int_3h", 180), ("int_6h", 360),
    ("int_12h", 720), ("int_1d", 1440), ("int_2d", 2880), ("int_3d", 4320), ("int_7d", 10080),
];

pub const HOTKEYS: [&str; 4] = ["hk_next", "hk_calc", "hk_weather", "hk_like"];

/// ISO codes of the countries in the weather country list (same order as the list).
pub const COUNTRY_CODES: [&str; 8] = ["LV", "LT", "EE", "UA", "FI", "DE", "PL", "SE"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hotkey {
    pub on: bool,
    pub vk: u8,
    /// bits as used by the hotkey control: 1 = Shift, 2 = Ctrl, 4 = Alt
    pub mods: u8,
}

impl Hotkey {
    pub fn label(&self) -> String {
        let mut s = String::new();
        if self.mods & 2 != 0 { s.push_str("Ctrl+"); }
        if self.mods & 4 != 0 { s.push_str("Alt+"); }
        if self.mods & 1 != 0 { s.push_str("Shift+"); }
        let k = self.vk as char;
        if k.is_ascii_alphanumeric() { s.push(k) } else { s.push_str(&format!("0x{:02X}", self.vk)) }
        s
    }
    fn to_ini(self) -> String {
        format!("{},{},{}", self.on as u8, self.mods, self.vk)
    }
    fn from_ini(s: &str, def: Hotkey) -> Hotkey {
        let p: Vec<_> = s.split(',').map(|x| x.trim().parse::<u8>()).collect();
        match p.as_slice() {
            [Ok(on), Ok(m), Ok(vk)] => Hotkey { on: *on != 0, mods: *m & 7, vk: *vk },
            _ => def,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub lang: Lang,
    pub dark: bool,
    pub autostart: bool,
    pub interval: usize,
    pub fit: usize,
    pub offline: bool,
    pub monitors_on: bool,
    pub monitors_span: bool,
    pub cat_on: [bool; NCAT],
    pub cat_weight: [u32; NCAT],
    pub own_words: String,
    pub src_on: [bool; 7],
    pub unsplash_key: String,
    pub pexels_key: String,
    pub nasa_key: String,
    pub local_folder: String,
    pub ai_provider: usize,
    pub ai_key: String,
    pub ai_prompt: String,
    pub folder: String,
    pub keep_days: u32,
    pub size_limit_mb: u32,
    pub weather_on: bool,
    pub loc_auto: bool,
    pub country: usize,
    pub city: String,
    pub place_name: String,
    pub lat: f64,
    pub lon: f64,
    pub fahrenheit: bool,
    pub daynight: bool,
    pub days: u32,
    pub weather_on_picture: bool,
    pub weather_transp: u32,
    /// widget size in % of the normal size (30..200)
    pub weather_size: u32,
    pub dim: bool,
    pub click_through: bool,
    pub calc_on: bool,
    pub calc_transp: u32,
    pub calc_size: u32,
    pub calc_last: String,
    pub hotkeys: [Hotkey; 4],
    pub update_mode: usize,
    pub update_url: String,
    pub weather_pos: (i32, i32),
    pub calc_pos: (i32, i32),
    // state (not shown in the settings window)
    pub next_change: i64,
    pub paused: bool,
    pub current: String,
    pub last_cleanup: i64,
    pub last_update_check: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            lang: Lang::En,
            dark: true,
            autostart: true,
            interval: 6,
            fit: 0,
            offline: true,
            monitors_on: false,
            monitors_span: false,
            cat_on: [true, true, true, true, true, true, true, false, false, false, false, true, true],
            cat_weight: [15, 25, 15, 10, 20, 10, 5, 0, 0, 0, 0, 10, 10],
            own_words: String::new(),
            src_on: [true, true, true, false, false, false, false],
            unsplash_key: String::new(),
            pexels_key: String::new(),
            nasa_key: String::new(),
            local_folder: r"%USERPROFILE%\Pictures".into(),
            ai_provider: 0,
            ai_key: String::new(),
            ai_prompt: String::new(),
            folder: r"%USERPROFILE%\Pictures\Wallpapers".into(),
            keep_days: 20,
            size_limit_mb: 0,
            weather_on: true,
            loc_auto: false,
            country: 0,
            city: "Rīga".into(),
            place_name: "Rīga".into(),
            lat: 56.9496,
            lon: 24.1052,
            fahrenheit: false,
            daynight: false,
            days: 5,
            weather_on_picture: false,
            weather_transp: 15,
            weather_size: 50,
            dim: false,
            click_through: false,
            calc_on: true,
            calc_transp: 10,
            calc_size: 50,
            calc_last: String::new(),
            hotkeys: [
                Hotkey { on: true, mods: 6, vk: b'N' },
                Hotkey { on: true, mods: 6, vk: b'C' },
                Hotkey { on: true, mods: 6, vk: b'W' },
                Hotkey { on: true, mods: 6, vk: b'L' },
            ],
            update_mode: 0,
            update_url: DEFAULT_UPDATE_URL.into(),
            weather_pos: (i32::MIN, 0),
            calc_pos: (i32::MIN, 0),
            next_change: 0,
            paused: false,
            current: String::new(),
            last_cleanup: 0,
            last_update_check: 0,
        }
    }
}

impl Settings {
    pub fn interval_secs(&self) -> i64 {
        INTERVALS[self.interval.min(INTERVALS.len() - 1)].1 as i64 * 60
    }
    /// Words of the own-words category.
    pub fn own_list(&self) -> Vec<String> {
        self.own_words.split(',').map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect()
    }
    /// Weights of the categories + the own-words category.
    pub fn category_weights(&self) -> Vec<u32> {
        let mut w: Vec<u32> = (0..NCAT).map(|i| if self.cat_on[i] { self.cat_weight[i] } else { 0 }).collect();
        w.push(if self.own_list().is_empty() { 0 } else { OWN_WEIGHT });
        w
    }
}

/// Share in % of each category (0 when off), summing to 100 when anything is on.
pub fn shares(on: &[bool], w: &[u32]) -> Vec<u32> {
    let total: u32 = on.iter().zip(w).filter(|(o, _)| **o).map(|(_, w)| *w).sum();
    if total == 0 {
        return vec![0; w.len()];
    }
    let raw: Vec<f64> = on.iter().zip(w).map(|(o, w)| if *o { *w as f64 * 100.0 / total as f64 } else { 0.0 }).collect();
    let mut out: Vec<u32> = raw.iter().map(|x| x.floor() as u32).collect();
    let mut rest = 100 - out.iter().sum::<u32>();
    let mut idx: Vec<usize> = (0..raw.len()).filter(|i| raw[*i] > 0.0).collect();
    idx.sort_by(|a, b| (raw[*b] - raw[*b].floor()).partial_cmp(&(raw[*a] - raw[*a].floor())).unwrap());
    for i in idx {
        if rest == 0 { break; }
        out[i] += 1;
        rest -= 1;
    }
    out
}

fn b(v: bool) -> &'static str { if v { "1" } else { "0" } }

impl Settings {
    pub fn to_ini(&self) -> String {
        let mut o = String::from("; Wallpapers settings. Keys are encrypted for this Windows user.\r\n");
        let mut sec = |name: &str, kv: Vec<(String, String)>| {
            o.push_str(&format!("\r\n[{name}]\r\n"));
            for (k, v) in kv {
                o.push_str(&format!("{k}={}\r\n", v.replace(['\r', '\n'], " ")));
            }
        };
        sec("General", vec![
            ("Language".into(), self.lang.code().into()),
            ("Style".into(), if self.dark { "dark" } else { "light" }.into()),
            ("StartWithWindows".into(), b(self.autostart).into()),
            ("IntervalMinutes".into(), INTERVALS[self.interval].1.to_string()),
            ("Fit".into(), ["fill", "fit", "stretch", "center"][self.fit].into()),
            ("OfflineMode".into(), b(self.offline).into()),
            ("MultiMonitor".into(), b(self.monitors_on).into()),
            ("MultiMonitorMode".into(), if self.monitors_span { "span" } else { "each" }.into()),
        ]);
        let mut cats = Vec::new();
        for (i, c) in CATEGORIES.iter().enumerate() {
            cats.push((c.trim_start_matches("cat_").to_string(), format!("{},{}", b(self.cat_on[i]), self.cat_weight[i])));
        }
        cats.push(("OwnWords".into(), self.own_words.clone()));
        sec("Categories", cats);
        let mut srcs = Vec::new();
        for (i, s) in SOURCES.iter().enumerate() {
            srcs.push((s.trim_start_matches("src_").to_string(), b(self.src_on[i]).into()));
        }
        srcs.push(("UnsplashKey".into(), secret::protect(&self.unsplash_key)));
        srcs.push(("PexelsKey".into(), secret::protect(&self.pexels_key)));
        srcs.push(("NasaKey".into(), secret::protect(&self.nasa_key)));
        srcs.push(("LocalFolder".into(), self.local_folder.clone()));
        srcs.push(("AiProvider".into(), ["pollinations", "openai", "stability"][self.ai_provider].into()));
        srcs.push(("AiKey".into(), secret::protect(&self.ai_key)));
        srcs.push(("AiPrompt".into(), self.ai_prompt.clone()));
        sec("Sources", srcs);
        sec("Pictures", vec![
            ("Folder".into(), self.folder.clone()),
            ("KeepDays".into(), self.keep_days.to_string()),
            ("SizeLimitMB".into(), self.size_limit_mb.to_string()),
        ]);
        sec("Weather", vec![
            ("Show".into(), b(self.weather_on).into()),
            ("LocationAuto".into(), b(self.loc_auto).into()),
            ("Country".into(), COUNTRY_CODES[self.country.min(COUNTRY_CODES.len() - 1)].into()),
            ("City".into(), self.city.clone()),
            ("Place".into(), self.place_name.clone()),
            ("Lat".into(), format!("{:.4}", self.lat)),
            ("Lon".into(), format!("{:.4}", self.lon)),
            ("Units".into(), if self.fahrenheit { "F" } else { "C" }.into()),
            ("View".into(), if self.daynight { "daynight" } else { "days" }.into()),
            ("Days".into(), self.days.to_string()),
            ("Where".into(), if self.weather_on_picture { "picture" } else { "widget" }.into()),
            ("Transparency".into(), self.weather_transp.to_string()),
            ("Size".into(), self.weather_size.to_string()),
            // new key in 0.1.1: the old "DimUnder" (on by default in 0.1.0) is ignored, so it is off after the update
            ("Darken".into(), b(self.dim).into()),
            ("ClickThrough".into(), b(self.click_through).into()),
            ("Position".into(), format!("{},{}", self.weather_pos.0, self.weather_pos.1)),
        ]);
        sec("Calculator", vec![
            ("Show".into(), b(self.calc_on).into()),
            ("Transparency".into(), self.calc_transp.to_string()),
            ("Size".into(), self.calc_size.to_string()),
            ("LastResult".into(), self.calc_last.clone()),
            ("Position".into(), format!("{},{}", self.calc_pos.0, self.calc_pos.1)),
        ]);
        let hk = HOTKEYS.iter().zip(self.hotkeys).map(|(k, h)| (k.trim_start_matches("hk_").to_string(), h.to_ini())).collect();
        sec("Hotkeys", hk);
        sec("Updates", vec![
            ("Mode".into(), ["ask", "auto", "off"][self.update_mode].into()),
            ("Url".into(), self.update_url.clone()),
        ]);
        sec("State", vec![
            ("NextChange".into(), self.next_change.to_string()),
            ("Paused".into(), b(self.paused).into()),
            ("Current".into(), self.current.clone()),
            ("LastCleanup".into(), self.last_cleanup.to_string()),
            ("LastUpdateCheck".into(), self.last_update_check.to_string()),
        ]);
        o
    }

    pub fn from_ini(text: &str) -> Settings {
        let mut m: BTreeMap<String, String> = BTreeMap::new();
        let mut sec = String::new();
        for line in text.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with(';') || l.starts_with('#') {
                continue;
            }
            if l.starts_with('[') && l.ends_with(']') {
                sec = l[1..l.len() - 1].trim().to_lowercase();
                continue;
            }
            if let Some((k, v)) = l.split_once('=') {
                m.insert(format!("{sec}.{}", k.trim().to_lowercase()), v.trim().to_string());
            }
        }
        let d = Settings::default();
        let g = |k: &str| m.get(k).map(|s| s.as_str());
        let gb = |k: &str, def: bool| g(k).map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(def);
        let gu = |k: &str, def: u32| g(k).and_then(|v| v.parse().ok()).unwrap_or(def);
        let gi = |k: &str, def: i64| g(k).and_then(|v| v.parse().ok()).unwrap_or(def);
        let gf = |k: &str, def: f64| g(k).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(def);
        let gs = |k: &str, def: &str| g(k).unwrap_or(def).to_string();
        let gk = |k: &str| g(k).map(secret::unprotect).unwrap_or_default();
        let gpos = |k: &str| {
            g(k).and_then(|v| v.split_once(',')).and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?))).unwrap_or((i32::MIN, 0))
        };
        let pick = |k: &str, opts: &[&str], def: usize| g(k).and_then(|v| opts.iter().position(|o| o.eq_ignore_ascii_case(v))).unwrap_or(def);

        let mut s = Settings {
            lang: g("general.language").and_then(Lang::from_code).unwrap_or(d.lang),
            dark: g("general.style").map(|v| v != "light").unwrap_or(d.dark),
            autostart: gb("general.startwithwindows", d.autostart),
            interval: g("general.intervalminutes")
                .and_then(|v| v.parse::<u32>().ok())
                .and_then(|mins| INTERVALS.iter().position(|(_, m)| *m == mins))
                .unwrap_or(d.interval),
            fit: pick("general.fit", &["fill", "fit", "stretch", "center"], 0),
            offline: gb("general.offlinemode", d.offline),
            monitors_on: gb("general.multimonitor", d.monitors_on),
            monitors_span: g("general.multimonitormode") == Some("span"),
            own_words: gs("categories.ownwords", ""),
            unsplash_key: gk("sources.unsplashkey"),
            pexels_key: gk("sources.pexelskey"),
            nasa_key: gk("sources.nasakey"),
            local_folder: gs("sources.localfolder", &d.local_folder),
            ai_provider: pick("sources.aiprovider", &["pollinations", "openai", "stability"], 0),
            ai_key: gk("sources.aikey"),
            ai_prompt: gs("sources.aiprompt", ""),
            folder: gs("pictures.folder", &d.folder),
            keep_days: gu("pictures.keepdays", d.keep_days),
            size_limit_mb: gu("pictures.sizelimitmb", d.size_limit_mb),
            weather_on: gb("weather.show", d.weather_on),
            loc_auto: gb("weather.locationauto", d.loc_auto),
            country: pick("weather.country", &COUNTRY_CODES, 0),
            city: gs("weather.city", &d.city),
            place_name: gs("weather.place", &d.place_name),
            lat: gf("weather.lat", d.lat).clamp(-90.0, 90.0),
            lon: gf("weather.lon", d.lon).clamp(-180.0, 180.0),
            fahrenheit: g("weather.units") == Some("F"),
            daynight: g("weather.view") == Some("daynight"),
            days: gu("weather.days", d.days).clamp(1, 5),
            weather_on_picture: g("weather.where") == Some("picture"),
            weather_transp: gu("weather.transparency", d.weather_transp).min(80),
            weather_size: gu("weather.size", d.weather_size).clamp(30, 200),
            dim: gb("weather.darken", d.dim),
            click_through: gb("weather.clickthrough", d.click_through),
            weather_pos: gpos("weather.position"),
            calc_on: gb("calculator.show", d.calc_on),
            calc_transp: gu("calculator.transparency", d.calc_transp).min(80),
            calc_size: gu("calculator.size", d.calc_size).clamp(30, 200),
            calc_last: gs("calculator.lastresult", ""),
            calc_pos: gpos("calculator.position"),
            update_mode: pick("updates.mode", &["ask", "auto", "off"], 0),
            // empty (0.1.0 / early 0.1.1 settings) = the GitHub releases address
            update_url: Some(gs("updates.url", "")).filter(|u| !u.trim().is_empty()).unwrap_or(d.update_url.clone()),
            next_change: gi("state.nextchange", 0),
            paused: gb("state.paused", false),
            current: gs("state.current", ""),
            last_cleanup: gi("state.lastcleanup", 0),
            last_update_check: gi("state.lastupdatecheck", 0),
            ..d.clone()
        };
        for (i, c) in CATEGORIES.iter().enumerate() {
            if let Some(v) = g(&format!("categories.{}", c.trim_start_matches("cat_"))) {
                if let Some((on, w)) = v.split_once(',') {
                    s.cat_on[i] = on.trim() == "1";
                    s.cat_weight[i] = w.trim().parse::<u32>().unwrap_or(d.cat_weight[i]).min(100);
                }
            }
        }
        for (i, src) in SOURCES.iter().enumerate() {
            s.src_on[i] = gb(&format!("sources.{}", src.trim_start_matches("src_")), d.src_on[i]);
        }
        for (i, k) in HOTKEYS.iter().enumerate() {
            if let Some(v) = g(&format!("hotkeys.{}", k.trim_start_matches("hk_"))) {
                s.hotkeys[i] = Hotkey::from_ini(v, d.hotkeys[i]);
            }
        }
        s
    }
}

/// %APPDATA%\Wallpapers (or ./Wallpapers when APPDATA is missing).
pub fn config_dir() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("Wallpapers")
}

pub fn ini_path() -> PathBuf {
    config_dir().join("settings.ini")
}

pub fn load() -> Option<Settings> {
    let bytes = std::fs::read(ini_path()).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    Some(Settings::from_ini(text.trim_start_matches('\u{feff}')))
}

pub fn save(s: &Settings) -> std::io::Result<PathBuf> {
    let dir = config_dir();
    std::fs::create_dir_all(&dir)?;
    let p = ini_path();
    let tmp = p.with_extension("ini.tmp");
    std::fs::write(&tmp, s.to_ini())?;
    std::fs::rename(&tmp, &p)?;
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_round_trip() {
        let mut s = Settings::default();
        s.lang = Lang::Uk;
        s.interval = 2;
        s.cat_on[7] = true;
        s.cat_weight[7] = 42;
        s.city = "Daugavpils".into();
        s.place_name = "Daugavpils, Latvija".into();
        s.lat = 55.8747;
        s.lon = 26.5362;
        s.country = 3;
        s.fahrenheit = true;
        s.daynight = true;
        s.days = 3;
        s.calc_last = "504.1666".into();
        s.hotkeys[1] = Hotkey { on: false, mods: 3, vk: b'K' };
        s.weather_pos = (100, -20);
        s.monitors_on = true;
        s.monitors_span = true;
        s.update_mode = 2;
        s.update_url = "https://github.com/x/Wallpapers/releases/latest/download".into();
        s.unsplash_key = "secret-key".into();
        s.ai_provider = 1;
        s.ai_key = "sk-test".into();
        s.next_change = 1_765_000_000;
        s.paused = true;
        s.current = r"C:\Users\me\Pictures\Wallpapers\a.jpg".into();
        let text = s.to_ini();
        assert!(!text.contains("secret-key"), "keys must not be stored as plain text");
        let back = Settings::from_ini(&text);
        assert_eq!(back, s);
    }

    #[test]
    fn bad_ini_gives_defaults() {
        let s = Settings::from_ini("garbage\n[General]\nIntervalMinutes=abc\n[Weather]\nDays=99\nTransparency=300\nSize=999\nLat=x");
        assert_eq!(s.interval, Settings::default().interval);
        assert_eq!(s.days, 5);
        assert_eq!(s.weather_transp, 80);
        assert_eq!(s.weather_size, 200);
        assert_eq!(s.lat, Settings::default().lat);
    }

    #[test]
    fn old_darkening_setting_is_ignored() {
        // 0.1.0 saved DimUnder=1 for everyone; after the update the darkening must be off
        let s = Settings::from_ini("[Weather]\nDimUnder=1");
        assert!(!s.dim);
        assert_eq!(s.weather_size, 50);
        assert!(Settings::from_ini("[Weather]\nDarken=1").dim);
        assert_eq!(Settings::from_ini("[Updates]\nUrl=").update_url, DEFAULT_UPDATE_URL);
    }

    #[test]
    fn shares_sum_to_100() {
        let d = Settings::default();
        let sh = shares(&d.cat_on, &d.cat_weight);
        assert_eq!(sh.iter().sum::<u32>(), 100);
        assert_eq!(shares(&[false, true], &[50, 0]), vec![0, 0]);
        assert_eq!(shares(&[true, false], &[10, 90]), vec![100, 0]);
    }

    #[test]
    fn own_words_category() {
        let mut s = Settings::default();
        assert_eq!(s.category_weights()[CAT_OWN], 0);
        s.own_words = "lighthouse, , aurora".into();
        assert_eq!(s.own_list(), vec!["lighthouse", "aurora"]);
        assert_eq!(s.category_weights()[CAT_OWN], OWN_WEIGHT);
    }

    #[test]
    fn hotkey_label() {
        assert_eq!(Hotkey { on: true, mods: 6, vk: b'N' }.label(), "Ctrl+Alt+N");
    }
}
