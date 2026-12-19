//! Background thread: downloads pictures, builds and sets the wallpaper, gets the weather,
//! searches places and checks updates. Results go back to the main window as messages.

use crate::config::{self, Settings, CATEGORIES, CATEGORY_QUERY, CAT_OWN, CAT_SPACE};
use crate::library::{Disliked, Library, Meta};
use crate::sources::{self, Found};
use crate::updater::{self, Latest};
use crate::util::{date_str, expand_env, local_dir, now, Rng};
use crate::weather::{self, Place, Weather};
use crate::{net, wallpaper};
use image::DynamicImage;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_WORKER: u32 = WM_APP + 20;

pub enum Job {
    /// download a new picture
    Next { cfg: Settings, explicit: bool },
    /// show a picture that is already saved
    Show { cfg: Settings, path: PathBuf },
    /// build the image again (weather on the picture, settings changed, monitors changed)
    Recompose { cfg: Settings, path: PathBuf },
    Weather { cfg: Settings },
    /// headlines of the chosen countries
    News { cfg: Settings },
    /// place search; `which` = 0 main place, 1 second place
    Find { name: String, country: String, lang: String, which: u8 },
    CheckUpdate { cfg: Settings, manual: bool },
    InstallUpdate(Latest),
    Cleanup { cfg: Settings, keep: Vec<PathBuf> },
}

pub enum Event {
    Picture { path: PathBuf, meta: Meta, new: bool, offline: bool, explicit: bool },
    PictureFailed { msg: String, explicit: bool },
    Weather(Weather),
    /// weather of the second place
    Weather2(Weather),
    WeatherFailed(String),
    News(Vec<crate::news::Item>),
    AutoPlace(Place),
    Places(Result<Vec<Place>, String>, u8),
    UpdateNotSet,
    UpdateNone,
    UpdateError(String),
    UpdateAvailable { latest: Latest, manual: bool },
    UpdateReady(PathBuf),
    Cleaned(usize),
}

struct State {
    main: usize,
    rng: Rng,
    weather: Option<Weather>,
    toggle: bool,
    auto_place: Option<(Place, i64)>,
}

impl State {
    fn send(&self, e: Event) {
        let p = Box::into_raw(Box::new(e));
        unsafe {
            if PostMessageW(self.main as _, WM_WORKER, 0, p as isize) == 0 {
                drop(Box::from_raw(p));
            }
        }
    }
}

pub fn start(main: usize) -> Sender<Job> {
    let (tx, rx) = channel::<Job>();
    std::thread::spawn(move || {
        let mut st = State { main, rng: Rng::new(), weather: load_weather_cache(), toggle: false, auto_place: None };
        while let Ok(job) = rx.recv() {
            run(&mut st, job);
        }
    });
    tx
}

fn library(c: &Settings) -> Library {
    Library::new(expand_env(&c.folder))
}

fn disliked() -> Disliked {
    Disliked::load(config::config_dir().join("disliked.txt"))
}

fn run(st: &mut State, job: Job) {
    match job {
        Job::Next { cfg, explicit } => match next_picture(st, &cfg) {
            Ok((path, meta, offline)) => st.send(Event::Picture { path, meta, new: true, offline, explicit }),
            Err(msg) => {
                logln!("new picture failed: {msg}");
                st.send(Event::PictureFailed { msg, explicit });
            }
        },
        Job::Show { cfg, path } | Job::Recompose { cfg, path } => match show(st, &cfg, &path) {
            Ok(()) => {
                let meta = Library::meta(&path).unwrap_or_default();
                st.send(Event::Picture { path, meta, new: false, offline: false, explicit: false })
            }
            Err(msg) => {
                logln!("show {} failed: {msg}", path.display());
                st.send(Event::PictureFailed { msg, explicit: false });
            }
        },
        Job::Weather { cfg } => {
            match get_weather(st, &cfg) {
                Ok(w) => {
                    st.weather = Some(w.clone());
                    st.send(Event::Weather(w));
                }
                Err(e) => {
                    logln!("weather failed: {e}");
                    st.send(Event::WeatherFailed(e));
                }
            }
            if cfg.loc2_on {
                match get_weather2(&cfg) {
                    Ok(w) => st.send(Event::Weather2(w)),
                    Err(e) => logln!("weather (second place) failed: {e}"),
                }
            }
        }
        Job::News { cfg } => {
            let items = get_news(&cfg);
            if items.is_empty() {
                logln!("news: nothing received");
            } else {
                st.send(Event::News(items));
            }
        }
        Job::Find { name, country, lang, which } => {
            let r = net::get_text(&weather::geocode_url(&name, &country, &lang), &[]).map(|j| weather::parse_geocode(&j));
            st.send(Event::Places(r, which));
        }
        Job::CheckUpdate { cfg, manual } => {
            if cfg.update_url.trim().is_empty() {
                st.send(Event::UpdateNotSet);
                return;
            }
            let r = (|| {
                let j = net::get(&updater::file_url(&cfg.update_url, "latest.json"), &[])?;
                let s = net::get(&updater::file_url(&cfg.update_url, "latest.json.sig"), &[])?;
                updater::verify(&j, &s)
            })();
            match r {
                Ok(l) if updater::is_newer(&l.version, updater::VERSION) => st.send(Event::UpdateAvailable { latest: l, manual }),
                Ok(_) => st.send(Event::UpdateNone),
                Err(e) => {
                    logln!("update check failed: {e}");
                    st.send(Event::UpdateError(e));
                }
            }
        }
        Job::InstallUpdate(l) => {
            let r = (|| {
                let data = net::request("GET", &l.url, &[], None, 120_000)?;
                if updater::sha256_hex(&data) != l.sha256.to_lowercase() {
                    return Err("the downloaded file is damaged (SHA-256 does not match)".to_string());
                }
                let dir = local_dir().join("updates");
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let p = dir.join(format!("Wallpapers-Setup-{}.exe", crate::util::safe_name(&l.version)));
                std::fs::write(&p, &data).map_err(|e| e.to_string())?;
                Ok(p)
            })();
            match r {
                Ok(p) => st.send(Event::UpdateReady(p)),
                Err(e) => st.send(Event::UpdateError(e)),
            }
        }
        Job::Cleanup { cfg, keep } => {
            let n = library(&cfg).cleanup(cfg.keep_days, cfg.size_limit_mb, &keep, now());
            if n > 0 {
                logln!("clean-up removed {n} pictures");
            }
            st.send(Event::Cleaned(n));
        }
    }
}

// ---------------------------------------------------------------- pictures

fn decode(path: &Path) -> Result<DynamicImage, String> {
    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    image::load_from_memory(&data).map_err(|e| format!("{}: {e}", path.display()))
}

/// Builds and sets the wallpaper from the main picture (+ more pictures for "each monitor").
fn apply(st: &mut State, c: &Settings, main: &Path, more: &[PathBuf]) -> Result<(), String> {
    crate::i18n::set_lang(c.lang);
    let mut c = c.clone();
    let pics = if crate::newyear_show::active() {
        // one holiday picture on every monitor, filling it
        c.fit = 0;
        vec![crate::newyear_show::picture()?]
    } else {
        let mut pics = vec![decode(main)?];
        for p in more {
            if let Ok(d) = decode(p) {
                pics.push(d);
            }
        }
        pics
    };
    let c = &c;
    let out = wallpaper::next_output(&mut st.toggle);
    wallpaper::build_image(&pics, c, st.weather.as_ref(), &out)?;
    wallpaper::set_wallpaper(&out, wallpaper::layout(c))?;
    logln!("wallpaper set: {} ({})", main.display(), out.display());
    Ok(())
}

/// Extra saved pictures for the other monitors ("different picture on each monitor").
fn extra_pictures(st: &mut State, c: &Settings, main: &Path) -> Vec<PathBuf> {
    if wallpaper::layout(c) != crate::compose::Layout::Each {
        return vec![];
    }
    let n = wallpaper::monitors().len();
    let lib = library(c);
    let mut v = Vec::new();
    for _ in 1..n {
        let mut not = vec![main.to_path_buf()];
        not.extend(v.iter().cloned());
        if let Some(p) = lib.random(None, &mut st.rng, &not) {
            v.push(p);
        }
    }
    v
}

fn show(st: &mut State, c: &Settings, path: &Path) -> Result<(), String> {
    let more = extra_pictures(st, c, path);
    apply(st, c, path, &more)
}

/// Biggest monitor size, to ask the services for big enough pictures (max 3840×2160).
fn wanted_size(c: &Settings) -> (u32, u32) {
    let mons = wallpaper::monitors();
    let (mut w, mut h) = (1920, 1080);
    for m in &mons {
        w = w.max(m.w);
        h = h.max(m.h);
    }
    if wallpaper::layout(c) == crate::compose::Layout::Span {
        let b = crate::compose::bounds(&mons);
        w = w.max(b.w as u32);
    }
    (w.min(3840), h.min(2160))
}

fn next_picture(st: &mut State, c: &Settings) -> Result<(PathBuf, Meta, bool), String> {
    let lib = library(c);
    let mut errors = Vec::new();
    for _ in 0..3 {
        match download_one(st, c, &lib) {
            Ok((path, meta)) => {
                let more = extra_pictures(st, c, &path);
                apply(st, c, &path, &more)?;
                return Ok((path, meta, false));
            }
            Err(e) => errors.push(e),
        }
    }
    // offline mode: a saved picture
    if c.offline {
        let current = PathBuf::from(&c.current);
        if let Some(p) = lib.random(None, &mut st.rng, &[current]) {
            let more = extra_pictures(st, c, &p);
            apply(st, c, &p, &more)?;
            let meta = Library::meta(&p).unwrap_or_default();
            return Ok((p, meta, true));
        }
    }
    Err(errors.join("; "))
}

/// Chooses a category and a source and downloads one picture into the folder.
fn download_one(st: &mut State, c: &Settings, lib: &Library) -> Result<(PathBuf, Meta), String> {
    let weights = c.category_weights();
    let cat = st.rng.weighted(&weights).unwrap_or(1);
    let own = c.own_list();
    let (cat_key, query) = if cat == CAT_OWN {
        ("cat_own".to_string(), own[st.rng.below(own.len())].clone())
    } else {
        (CATEGORIES[cat].to_string(), CATEGORY_QUERY[cat].to_string())
    };
    // sources that can serve this category, with weights
    let mut cands: Vec<(usize, u32)> = Vec::new();
    let has = |i: usize| c.src_on[i];
    if has(config::SRC_WALLHAVEN) { cands.push((config::SRC_WALLHAVEN, 3)); }
    if has(config::SRC_UNSPLASH) && !c.unsplash_key.is_empty() { cands.push((config::SRC_UNSPLASH, 3)); }
    if has(config::SRC_PEXELS) && !c.pexels_key.is_empty() { cands.push((config::SRC_PEXELS, 3)); }
    if has(config::SRC_NASA) && cat == CAT_SPACE { cands.push((config::SRC_NASA, 3)); }
    if has(config::SRC_AI) { cands.push((config::SRC_AI, 2)); }
    if has(config::SRC_BING) { cands.push((config::SRC_BING, 1)); }
    if has(config::SRC_LOCAL) { cands.push((config::SRC_LOCAL, 1)); }
    if cands.is_empty() {
        return Err("no picture source is turned on".into());
    }
    let mut errors = Vec::new();
    while !cands.is_empty() {
        let w: Vec<u32> = cands.iter().map(|x| x.1).collect();
        let i = st.rng.weighted(&w).unwrap_or(0);
        let (src, _) = cands.remove(i);
        match fetch(st, c, lib, src, cat, &cat_key, &query) {
            Ok(r) => return Ok(r),
            Err(e) => {
                logln!("{}: {e}", config::SOURCES[src]);
                errors.push(format!("{}: {e}", config::SOURCES[src].trim_start_matches("src_")));
            }
        }
    }
    Err(errors.join("; "))
}

fn pick_new(st: &mut State, lib: &Library, dis: &Disliked, source: &str, list: Vec<Found>) -> Result<Found, String> {
    let fresh: Vec<Found> = list.into_iter().filter(|f| !dis.contains(source, &f.id) && !lib.has(source, &f.id)).collect();
    if fresh.is_empty() {
        return Err("no new pictures".into());
    }
    let i = st.rng.below(fresh.len());
    Ok(fresh[i].clone())
}

/// For categories with a "fresh" rule (New Year 2027): drops pictures of other years ("Happy New Year 2015")
/// and, when the source tells the upload day, pictures older than `days`.
fn fresh_only(list: Vec<Found>, days: u32) -> Vec<Found> {
    if days == 0 {
        return list;
    }
    let cutoff = date_str(now() - days as i64 * 86_400);
    list.into_iter()
        .filter(|f| (f.created.is_empty() || f.created >= cutoff) && !sources::has_other_year(&f.title, config::NEW_YEAR))
        .collect()
}

/// Wallhaven for a "fresh" category: the newest pictures only, and none whose tags name another year.
fn wallhaven_fresh(st: &mut State, lib: &Library, dis: &Disliked, query: &str, (w, h): (u32, u32), days: u32) -> Result<Found, String> {
    let mut list = fresh_only(sources::parse_wallhaven(&net::get_text(&sources::wallhaven_new_url(query, w, h), &[])?), days);
    if list.is_empty() && w > 1920 {
        list = fresh_only(sources::parse_wallhaven(&net::get_text(&sources::wallhaven_new_url(query, 1920, 1080), &[])?), days);
    }
    // the tags of a picture need one more request: look at a few pictures only
    for _ in 0..6 {
        let mut f = pick_new(st, lib, dis, "wallhaven", list.clone())?;
        if let Ok(j) = net::get_text(&sources::wallhaven_info_url(&f.id), &[]) {
            f.title = sources::parse_wallhaven_tags(&j);
            if sources::has_other_year(&f.title, config::NEW_YEAR) {
                logln!("wallhaven {}: tags name another year ({}), skipped", f.id, f.title);
                list.retain(|x| x.id != f.id);
                continue;
            }
        }
        return Ok(f);
    }
    Err("no new pictures".into())
}

fn fetch(st: &mut State, c: &Settings, lib: &Library, src: usize, cat: usize, cat_key: &str, query: &str) -> Result<(PathBuf, Meta), String> {
    let dis = disliked();
    let (w, h) = wanted_size(c);
    let lang = c.lang.code();
    let fresh_days = config::CATEGORY_FRESH_DAYS.get(cat).copied().unwrap_or(0);
    let (name, found, data, prompt): (&str, Found, Option<Vec<u8>>, Option<String>) = match src {
        config::SRC_BING => {
            let list = sources::parse_bing(&net::get_text(&sources::bing_url(lang), &[])?);
            ("bing", pick_new(st, lib, &dis, "bing", list)?, None, None)
        }
        config::SRC_WALLHAVEN => {
            let f = if fresh_days > 0 {
                wallhaven_fresh(st, lib, &dis, query, (w, h), fresh_days)?
            } else {
                let mut list = sources::parse_wallhaven(&net::get_text(&sources::wallhaven_url(query, w, h, st.rng.next()), &[])?);
                if list.is_empty() && w > 1920 {
                    list = sources::parse_wallhaven(&net::get_text(&sources::wallhaven_url(query, 1920, 1080, st.rng.next()), &[])?);
                }
                let mut f = pick_new(st, lib, &dis, "wallhaven", list)?;
                // the search answer has no tags: ask for the details of this one picture (not important if it fails)
                if let Ok(j) = net::get_text(&sources::wallhaven_info_url(&f.id), &[]) {
                    f.title = sources::parse_wallhaven_tags(&j);
                }
                f
            };
            ("wallhaven", f, None, None)
        }
        config::SRC_NASA => {
            let list = sources::parse_nasa(&net::get_text(&sources::nasa_url(&c.nasa_key), &[])?);
            ("nasa", pick_new(st, lib, &dis, "nasa", list)?, None, None)
        }
        config::SRC_UNSPLASH => {
            let (url, hd) = sources::unsplash_request(query, &c.unsplash_key);
            let list = sources::parse_unsplash(&net::get_text(&url, &hd)?, w, &c.unsplash_key);
            let list = fresh_only(list, fresh_days);
            ("unsplash", pick_new(st, lib, &dis, "unsplash", list)?, None, None)
        }
        config::SRC_PEXELS => {
            let (url, hd) = sources::pexels_request(query, &c.pexels_key, 1 + st.rng.below(5));
            let list = fresh_only(sources::parse_pexels(&net::get_text(&url, &hd)?), fresh_days);
            ("pexels", pick_new(st, lib, &dis, "pexels", list)?, None, None)
        }
        config::SRC_LOCAL => {
            let dir = PathBuf::from(expand_env(&c.local_folder));
            let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
                .map_err(|e| format!("{}: {e}", dir.display()))?
                .flatten()
                .map(|e| e.path())
                .filter(|p| crate::library::is_image(p) && !p.starts_with(&lib.dir))
                .collect();
            files.retain(|p| p.to_string_lossy() != c.current);
            if files.is_empty() {
                return Err(format!("no pictures in {}", dir.display()));
            }
            let p = files[st.rng.below(files.len())].clone();
            let meta = Meta {
                id: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                source: "local".into(),
                category: String::new(),
                page: p.to_string_lossy().into_owned(),
                saved: now(),
                ..Default::default()
            };
            // own pictures are used where they are (never copied or deleted)
            decode(&p)?;
            return Ok((p, meta));
        }
        _ => {
            // AI
            // AI pictures get a few more words for some categories (e.g. "New Year 2027")
            let q = match config::CATEGORY_AI_EXTRA.get(cat) {
                Some(extra) if !extra.is_empty() => format!("{query}, {extra}"),
                _ => query.to_string(),
            };
            let prompt = sources::ai_prompt(&q, &c.ai_prompt);
            let seed = st.rng.next() % 1_000_000_000;
            let id = format!("{}-{seed}", crate::util::date_str(now()));
            let bytes = match c.ai_provider {
                1 if !c.ai_key.is_empty() => {
                    let (url, hd, body) = sources::openai_request(&prompt, &c.ai_key);
                    let j = net::request("POST", &url, &hd, Some(&body), 180_000)?;
                    sources::parse_openai(&String::from_utf8_lossy(&j)).ok_or("OpenAI gave no picture")?
                }
                2 if !c.ai_key.is_empty() => {
                    let (url, hd, body) = sources::stability_request(&prompt, &c.ai_key);
                    net::request("POST", &url, &hd, Some(&body), 180_000)?
                }
                _ => net::request("GET", &sources::pollinations_url(&prompt, seed), &[], None, 150_000)?,
            };
            let prov = ["Pollinations.ai", "OpenAI", "Stability AI"][if c.ai_key.is_empty() { 0 } else { c.ai_provider.min(2) }];
            let f = Found { id, author: format!("AI · {prov}"), ..Default::default() };
            ("ai", f, Some(bytes), Some(prompt))
        }
    };
    let bytes = match data {
        Some(b) => b,
        None => net::request("GET", &found.url, &found.headers, None, 120_000)?,
    };
    let fmt = image::guess_format(&bytes).map_err(|_| "not a picture".to_string())?;
    let img = image::load_from_memory_with_format(&bytes, fmt).map_err(|e| e.to_string())?;
    // pictures from the internet must be at least Full HD (own folder and AI pictures: the user's choice)
    let strict = !matches!(name, "local" | "ai");
    if !sources::big_enough(img.width(), img.height(), strict) {
        return Err(format!("picture too small ({}×{})", img.width(), img.height()));
    }
    let ext = match fmt {
        image::ImageFormat::Png => "png",
        image::ImageFormat::WebP => "webp",
        _ => "jpg",
    };
    if let Some(ping) = &found.ping {
        let _ = net::get(ping, &found.headers);
    }
    let meta = Meta {
        id: found.id.clone(),
        source: name.to_string(),
        category: if src == config::SRC_BING { String::new() } else { cat_key.to_string() },
        author: found.author.clone(),
        page: found.page.clone(),
        url: found.url.clone(),
        prompt,
        title: found.title.clone(),
        place: found.place.clone(),
        geo: found.geo,
        width: img.width(),
        height: img.height(),
        saved: now(),
    };
    let path = lib.save(&bytes, ext, &meta).map_err(|e| e.to_string())?;
    logln!("downloaded {} ({}×{}) from {name}", path.display(), img.width(), img.height());
    Ok((path, meta))
}

// ---------------------------------------------------------------- weather

fn cache_path() -> PathBuf {
    local_dir().join("weather.json")
}

fn cache_path2() -> PathBuf {
    local_dir().join("weather2.json")
}

pub fn load_weather_cache2() -> Option<Weather> {
    serde_json::from_slice(&std::fs::read(cache_path2()).ok()?).ok()
}

/// Weather of the second place (always the saved place: no automatic location).
fn get_weather2(c: &Settings) -> Result<Weather, String> {
    let j = net::get_text(&weather::forecast_url(c.loc2_lat, c.loc2_lon), &[])?;
    let w = weather::parse(&j, &c.loc2_place, now())?;
    let _ = std::fs::create_dir_all(local_dir());
    let _ = std::fs::write(cache_path2(), serde_json::to_vec(&w).unwrap_or_default());
    Ok(w)
}

pub fn load_weather_cache() -> Option<Weather> {
    serde_json::from_slice(&std::fs::read(cache_path()).ok()?).ok()
}

fn get_weather(st: &mut State, c: &Settings) -> Result<Weather, String> {
    let (mut name, mut lat, mut lon) = (c.place_name.clone(), c.lat, c.lon);
    if c.loc_auto {
        let fresh = st.auto_place.as_ref().filter(|(_, t)| now() - t < 6 * 3600).map(|(p, _)| p.clone());
        let place = match fresh {
            Some(p) => Some(p),
            None => net::get_text(weather::IP_URL, &[]).ok().and_then(|j| weather::parse_ip(&j)),
        };
        if let Some(p) = place {
            if st.auto_place.as_ref().map(|(q, _)| q != &p).unwrap_or(true) {
                st.send(Event::AutoPlace(p.clone()));
            }
            st.auto_place = Some((p.clone(), now()));
            (name, lat, lon) = (p.name, p.lat, p.lon);
        }
    }
    let j = net::get_text(&weather::forecast_url(lat, lon), &[])?;
    let w = weather::parse(&j, &name, now())?;
    let _ = std::fs::create_dir_all(local_dir());
    let _ = std::fs::write(cache_path(), serde_json::to_vec(&w).unwrap_or_default());
    Ok(w)
}

fn news_cache_path() -> PathBuf {
    local_dir().join("news.json")
}

pub fn load_news_cache() -> Vec<crate::news::Item> {
    std::fs::read(news_cache_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Reads all feeds of the chosen countries; a feed that fails is skipped.
fn get_news(c: &Settings) -> Vec<crate::news::Item> {
    let mut all = Vec::new();
    for fd in crate::news::feeds(c.news_countries, c.news_lang as usize) {
        match net::get_text(fd.url, &[]) {
            Ok(x) => all.extend(crate::news::parse_feed(&x, fd.source, fd.country)),
            Err(e) => logln!("news {} failed: {e}", fd.url),
        }
    }
    let v = crate::news::choose(all, crate::news::COUNT);
    if !v.is_empty() {
        let _ = std::fs::create_dir_all(local_dir());
        let _ = std::fs::write(news_cache_path(), serde_json::to_vec(&v).unwrap_or_default());
    }
    v
}
