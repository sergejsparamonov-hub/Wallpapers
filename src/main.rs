//! Wallpapers — HD/4K desktop wallpapers from the internet, weather and a small calculator on the desktop.
//! Windows program (plain Win32); on Linux only the unit tests run.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod calc;
mod calc_model;
mod compose;
mod config;
mod i18n;
mod library;
mod news;
mod newyear;
#[macro_use]
mod log;
mod santa;
mod secret;
mod sources;
mod updater;
mod util;
mod weather;
#[cfg(windows)]
mod calc_widget;
#[cfg(windows)]
mod menu;
#[cfg(windows)]
mod news_widget;
#[cfg(windows)]
mod newyear_show;
#[cfg(windows)]
mod net;
#[cfg(windows)]
mod preview;
#[cfg(windows)]
mod settings;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod wallpaper;
#[cfg(windows)]
mod widgets;
#[cfg(windows)]
mod worker;

#[cfg(not(windows))]
fn main() {
    eprintln!("Wallpapers is a Windows program. On Linux only `cargo test` is useful.");
}

#[cfg(windows)]
fn main() {
    unsafe { app::run() }
}

#[cfg(windows)]
pub use app::*;

#[cfg(windows)]
mod app {
    use crate::config::{self, Settings};
    use crate::i18n::{self, t, Lang};
    use crate::library::{Disliked, Library, Meta};
    use crate::menu::*;
    use crate::ui::*;
    use crate::util::{expand_env, now};
    use crate::worker::{self, Event, Job};
    use crate::{calc_widget, news_widget, newyear_show, preview, settings, updater, wallpaper, widgets};
    use std::cell::{Cell, RefCell};
    use std::path::{Path, PathBuf};
    use std::ptr::{null, null_mut};
    use std::sync::mpsc::Sender;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows_sys::Win32::UI::Controls::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    use windows_sys::Win32::UI::Shell::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const MAIN_CLASS: &str = "WallpapersMain";
    const WM_TRAY: u32 = WM_APP + 1;
    const TRAY_ID: u32 = 1;
    const TIMER_TICK: usize = 1;
    const TIMER_START: usize = 2;
    const TIMER_DISPLAY: usize = 3;
    const TIMER_NEWYEAR: usize = 4;
    /// commands from a second copy (command line): wParam
    const ARG_SETTINGS: usize = 1;
    const ARG_QUIT: usize = 2;
    const ARG_NEXT: usize = 3;
    const ARG_PREVIEW: usize = 4;
    const ARG_NEWYEAR: usize = 5;
    const RETRY_SECS: i64 = 15 * 60;
    const WEATHER_SECS: i64 = 30 * 60;
    const NEWS_SECS: i64 = 20 * 60;

    thread_local! {
        static SETTINGS: RefCell<Settings> = RefCell::new(Settings::default());
        static MAIN: Cell<HWND> = const { Cell::new(null_mut()) };
        static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
        static ARGS_MSG: Cell<u32> = const { Cell::new(0) };
        static WORKER: RefCell<Option<Sender<Job>>> = const { RefCell::new(None) };
        static META: RefCell<Meta> = RefCell::new(Meta::default());
        static HISTORY: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        static HIST_POS: Cell<usize> = const { Cell::new(usize::MAX) };
        static BUSY: Cell<bool> = const { Cell::new(false) };
        static LAST_WEATHER: Cell<i64> = const { Cell::new(0) };
        static LAST_NEWS: Cell<i64> = const { Cell::new(0) };
        /// is the New Year picture on the desktop? (None right after the start)
        static NEWYEAR: Cell<Option<bool>> = const { Cell::new(None) };
        static STARTED: Cell<i64> = const { Cell::new(0) };
        static AUTO_PLACE: RefCell<String> = const { RefCell::new(String::new()) };
    }

    // ------------------------------------------------------------ shared state

    pub fn cfg() -> Settings {
        SETTINGS.with(|s| s.borrow().clone())
    }

    pub fn set_cfg(c: Settings) {
        SETTINGS.with(|s| *s.borrow_mut() = c);
    }

    /// Changes a setting that must be saved now (widget position, last calc result, state).
    /// When the settings window is open, its not-yet-saved changes stay unsaved.
    pub fn commit(f: impl Fn(&mut Settings)) {
        SETTINGS.with(|s| f(&mut s.borrow_mut()));
        let to_save = settings::with_snapshot(&f).unwrap_or_else(cfg);
        if let Err(e) = config::save(&to_save) {
            logln!("saving settings failed: {e}");
        }
    }

    pub fn main_hwnd() -> HWND {
        MAIN.with(|m| m.get())
    }
    pub fn is_paused() -> bool {
        cfg().paused
    }
    fn library() -> Library {
        Library::new(expand_env(&cfg().folder))
    }
    fn current() -> Option<PathBuf> {
        let c = cfg().current;
        (!c.is_empty()).then(|| PathBuf::from(c))
    }
    pub fn is_liked() -> bool {
        current().map(|p| library().is_liked(&p)).unwrap_or(false)
    }
    pub fn auto_place() -> String {
        AUTO_PLACE.with(|a| a.borrow().clone())
    }

    pub fn expand_folder(p: &str) -> String {
        expand_env(p)
    }

    /// Name of a picture service for people.
    pub fn source_name(s_: &str) -> String {
        match s_ {
            "bing" => "Bing".into(),
            "wallhaven" => "Wallhaven".into(),
            "nasa" => "NASA APOD".into(),
            "unsplash" => "Unsplash".into(),
            "pexels" => "Pexels".into(),
            "local" => t("src_local").to_string(),
            "ai" => "AI".into(),
            x => x.to_string(),
        }
    }

    fn is_wine() -> bool {
        unsafe {
            let n = w("ntdll.dll");
            let m = GetModuleHandleW(n.as_ptr());
            !m.is_null() && GetProcAddress(m, b"wine_get_version\0".as_ptr()).is_some()
        }
    }

    /// Shows the current settings everywhere (language, widgets, preview, tray tip).
    pub fn apply_live() {
        let c = cfg();
        i18n::set_lang(c.lang);
        unsafe {
            widgets::apply();
            calc_widget::apply();
            news_widget::apply();
            preview::refresh();
            tray(NIM_MODIFY, None);
        }
    }

    // ------------------------------------------------------------ worker

    fn send(job: Job) {
        WORKER.with(|w_| {
            if let Some(tx) = w_.borrow().as_ref() {
                let _ = tx.send(job);
            }
        });
    }

    /// Downloads a new picture (ignored while one is still coming).
    pub fn next_picture(explicit: bool) {
        // in the New Year days there is only the holiday picture
        if newyear_show::active() {
            if explicit {
                unsafe { toast(t("ny_mode")) };
            }
            return;
        }
        if BUSY.with(|b| b.replace(true)) {
            return;
        }
        HIST_POS.with(|p| p.set(usize::MAX));
        if explicit {
            unsafe { toast(t("loading")) };
        }
        send(Job::Next { cfg: cfg(), explicit });
    }

    /// Builds the wallpaper again from the current picture (settings, weather or monitors changed).
    pub fn recompose() {
        // the holiday picture needs no saved picture
        let path = if newyear_show::active() { Some(current().unwrap_or_default()) } else { current().filter(|p| p.exists()) };
        if let Some(p) = path {
            send(Job::Recompose { cfg: cfg(), path: p });
        }
    }

    /// A widget was moved or resized with the mouse: draw the wallpaper again and update Settings.
    pub fn widget_moved() {
        recompose();
        if settings::is_open() {
            unsafe { settings::refresh() };
        }
    }

    pub fn refresh_weather() {
        let c = cfg();
        if c.weather_on {
            LAST_WEATHER.with(|l| l.set(now()));
            send(Job::Weather { cfg: c });
        }
    }

    pub fn refresh_news() {
        let c = cfg();
        if c.news_on {
            LAST_NEWS.with(|l| l.set(now()));
            send(Job::News { cfg: c });
        }
    }

    pub fn find_place(name: &str, country: &str, which: u8) {
        send(Job::Find { name: name.to_string(), country: country.to_string(), lang: cfg().lang.code().to_string(), which });
    }

    pub fn check_update(manual: bool) {
        commit(|c| c.last_update_check = now());
        send(Job::CheckUpdate { cfg: cfg(), manual });
    }

    fn cleanup() {
        commit(|c| c.last_cleanup = now());
        let mut keep: Vec<PathBuf> = current().into_iter().collect();
        keep.extend(HISTORY.with(|h| h.borrow().iter().rev().take(5).map(PathBuf::from).collect::<Vec<_>>()));
        send(Job::Cleanup { cfg: cfg(), keep });
    }

    // ------------------------------------------------------------ history (Previous / Next)

    fn history_path() -> PathBuf {
        config::config_dir().join("history.txt")
    }

    fn load_history() {
        let v: Vec<String> = std::fs::read_to_string(history_path())
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(String::from)
            .collect();
        HISTORY.with(|h| *h.borrow_mut() = v);
    }

    fn save_history() {
        let text = HISTORY.with(|h| h.borrow().join("\n"));
        let _ = std::fs::write(history_path(), text);
    }

    fn push_history(p: &Path) {
        HISTORY.with(|h| {
            let mut h = h.borrow_mut();
            let s_ = p.to_string_lossy().into_owned();
            h.retain(|x| x != &s_);
            h.push(s_);
            let n = h.len();
            if n > 50 {
                h.drain(..n - 50);
            }
        });
        save_history();
    }

    fn replace_history(old: &Path, new: &Path) {
        HISTORY.with(|h| {
            for x in h.borrow_mut().iter_mut() {
                if Path::new(x.as_str()) == old {
                    *x = new.to_string_lossy().into_owned();
                }
            }
        });
        save_history();
    }

    /// Previous (-1) / next (+1) picture of the history; at the end, Next downloads a new one.
    fn walk(step: isize) {
        let list = HISTORY.with(|h| h.borrow().clone());
        let cur = cfg().current;
        let mut i = HIST_POS.with(|p| p.get());
        if i == usize::MAX || i >= list.len() {
            i = list.iter().rposition(|x| *x == cur).unwrap_or(list.len());
        }
        let mut j = i as isize;
        loop {
            j += step;
            if j < 0 {
                unsafe { toast(t("hist_start")) };
                return;
            }
            if j as usize >= list.len() {
                next_picture(true);
                return;
            }
            if Path::new(&list[j as usize]).exists() {
                break;
            }
        }
        HIST_POS.with(|p| p.set(j as usize));
        send(Job::Show { cfg: cfg(), path: PathBuf::from(&list[j as usize]) });
    }

    // ------------------------------------------------------------ tray and messages

    unsafe fn copy_w(dst: &mut [u16], s_: &str) {
        let v: Vec<u16> = s_.encode_utf16().take(dst.len() - 1).collect();
        dst[..v.len()].copy_from_slice(&v);
        dst[v.len()] = 0;
    }

    unsafe fn tray(op: NOTIFY_ICON_MESSAGE, balloon: Option<&str>) {
        let mut nd: NOTIFYICONDATAW = std::mem::zeroed();
        nd.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nd.hWnd = main_hwnd();
        nd.uID = TRAY_ID;
        nd.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        nd.uCallbackMessage = WM_TRAY;
        nd.hIcon = app_icon(false);
        let m = META.with(|m| m.borrow().clone());
        let tip = if m.source.is_empty() {
            t("app_title").to_string()
        } else {
            let cat = if m.category.is_empty() { String::new() } else { format!("{} · ", t(&m.category)) };
            format!("{} — {cat}{}", t("app_title"), source_name(&m.source))
        };
        copy_w(&mut nd.szTip, &tip);
        if let Some(b) = balloon {
            nd.uFlags |= NIF_INFO;
            copy_w(&mut nd.szInfo, b);
            copy_w(&mut nd.szInfoTitle, t("app_title"));
            nd.dwInfoFlags = NIIF_INFO | NIIF_NOSOUND;
        }
        Shell_NotifyIconW(op, &nd);
    }

    /// Short message: on the preview (when open), otherwise nothing.
    unsafe fn toast(msg: &str) {
        preview::toast(msg);
    }

    /// Message on the preview and as a tray balloon.
    unsafe fn notify(msg: &str) {
        preview::toast(msg);
        tray(NIM_MODIFY, Some(msg));
    }

    // ------------------------------------------------------------ hotkeys

    /// Registers the enabled hotkeys; returns the labels of those Windows refused (already used).
    pub fn register_hotkeys() -> Vec<String> {
        let c = cfg();
        let mut failed = Vec::new();
        unsafe {
            for i in 0..4 {
                UnregisterHotKey(main_hwnd(), i + 1);
            }
            for (i, hk) in c.hotkeys.iter().enumerate() {
                if !hk.on || hk.vk == 0 {
                    continue;
                }
                let mut m = MOD_NOREPEAT;
                if hk.mods & 1 != 0 { m |= MOD_SHIFT; }
                if hk.mods & 2 != 0 { m |= MOD_CONTROL; }
                if hk.mods & 4 != 0 { m |= MOD_ALT; }
                if RegisterHotKey(main_hwnd(), i as i32 + 1, m, hk.vk as u32) == 0 {
                    failed.push(hk.label());
                }
            }
        }
        failed
    }

    // ------------------------------------------------------------ commands

    unsafe fn open_path(p: &str) {
        let op = w("open");
        let f = w(p);
        ShellExecuteW(null_mut(), op.as_ptr(), f.as_ptr(), null(), null(), SW_SHOWNORMAL);
    }

    pub unsafe fn open_folder(p: &str) {
        let _ = std::fs::create_dir_all(p);
        open_path(p);
    }

    unsafe fn about_picture() {
        let Some(p) = current() else {
            msgbox(main_hwnd(), t("preview_none"), t("app_title"), MB_ICONINFORMATION);
            return;
        };
        let m = META.with(|m| m.borrow().clone());
        let c = cfg();
        let mut s_ = String::new();
        if !m.title.is_empty() {
            s_.push_str(&format!("{}: {}\n", t("info_what"), m.title));
        }
        if !m.place.is_empty() {
            s_.push_str(&format!("{}: {}\n", t("info_place"), m.place));
        }
        if let Some((la, lo)) = m.geo {
            s_.push_str(&format!("{}: {}\n", t("info_coords"), crate::util::geo_text(la, lo)));
        }
        if !m.title.is_empty() || !m.place.is_empty() || m.geo.is_some() {
            s_.push('\n');
        }
        if !m.category.is_empty() {
            s_.push_str(&format!("{}: {}\n", t("info_category"), t(&m.category)));
        }
        s_.push_str(&format!("{}: {}\n", t("info_source"), source_name(&m.source)));
        if !m.author.is_empty() {
            s_.push_str(&format!("{}: {}\n", t("info_author"), m.author));
        }
        if m.width > 0 {
            s_.push_str(&format!("{}: {}×{}\n", t("info_size"), m.width, m.height));
        }
        s_.push_str(&format!("{}: {}\n", t("info_saved"), p.display()));
        if !m.page.is_empty() && m.page.starts_with("http") {
            s_.push_str(&format!("{}: {}\n", t("info_link"), m.page));
        }
        if m.source != "local" {
            let del = if is_liked() { "—".to_string() } else { t("info_days").replace("{d}", &c.keep_days.to_string()) };
            s_.push_str(&format!("{}: {del}\n", t("info_delete")));
        }
        if let Some(pr) = &m.prompt {
            s_.push_str(&format!("\n{}: {pr}", t("info_prompt")));
        }
        let title = t("menu_about_pic").trim_end_matches('…');
        match crate::util::map_url(&m.place, m.geo) {
            Some(url) => {
                let q = format!("{}\n\n{}", s_.trim_end(), t("info_map_q"));
                if msgbox(main_hwnd(), &q, title, MB_ICONINFORMATION | MB_YESNO) == IDYES {
                    open_path(&url);
                }
            }
            None => {
                msgbox(main_hwnd(), s_.trim_end(), title, MB_ICONINFORMATION);
            }
        }
    }

    unsafe fn like() {
        let Some(p) = current() else { return };
        let lib = library();
        if !p.starts_with(&lib.dir) {
            notify(t("like_own"));
            return;
        }
        match lib.like(&p) {
            Ok(np) => {
                replace_history(&p, &np);
                let s_ = np.to_string_lossy().into_owned();
                commit(|c| c.current = s_.clone());
                notify(t("liked_msg"));
                preview::refresh();
            }
            Err(e) => notify(&format!("{}: {e}", t("calc_error"))),
        }
    }

    unsafe fn dislike() {
        let Some(p) = current() else { return };
        let m = META.with(|m| m.borrow().clone());
        if !m.id.is_empty() && m.source != "local" && m.source != "ai" {
            let mut d = Disliked::load(config::config_dir().join("disliked.txt"));
            d.add(&m.source, &m.id);
        }
        library().delete(&p);
        notify(t("disliked_msg"));
        next_picture(false);
    }

    unsafe fn show_update(latest: updater::Latest) {
        let c = cfg();
        let text_ = t("upd_found_text")
            .replace("{v}", &latest.version)
            .replace("{notes}", &latest.notes_for(c.lang.code()));
        if msgbox(main_hwnd(), &text_, t("upd_found_title"), MB_YESNO | MB_ICONINFORMATION) == IDYES {
            notify(t("upd_installing"));
            send(Job::InstallUpdate(latest));
        }
    }

    pub unsafe fn quit() {
        if settings::is_open() {
            // unsaved changes in the settings window are thrown away
            SendMessageW(settings::wnd(), WM_CLOSE, 0, 0);
        }
        tray(NIM_DELETE, None);
        PostQuitMessage(0);
    }

    /// Switches the New Year show on and off at the right time.
    unsafe fn newyear_sync() {
        let on = newyear_show::active();
        newyear_show::set_windows(on);
        let flag = crate::util::local_dir().join("newyear.flag");
        let before = NEWYEAR.with(|n| n.replace(Some(on)));
        if on {
            if before != Some(true) {
                let _ = std::fs::create_dir_all(crate::util::local_dir());
                let _ = std::fs::write(&flag, b"1");
                recompose();
            }
        } else if flag.exists() {
            // the show is over (maybe while the program was not running): the old picture and the slideshow return
            let _ = std::fs::remove_file(&flag);
            if current().map(|p| p.exists()).unwrap_or(false) {
                commit(|c| c.next_change = now() + c.interval_secs());
                recompose();
            } else {
                next_picture(false);
            }
        }
    }

    pub unsafe fn command(cmd: u32) {
        if matches!(cmd, CMD_NEXT | CMD_PREV | CMD_LIKE | CMD_DISLIKE) && newyear_show::active() {
            notify(t("ny_mode"));
            return;
        }
        if cmd == CMD_ABOUT_PIC && newyear_show::active() {
            msgbox(main_hwnd(), newyear_show::CREDIT, t("menu_about_pic").trim_end_matches('…'), MB_ICONINFORMATION);
            return;
        }
        match cmd {
            CMD_NEXT => walk(1),
            CMD_PREV => walk(-1),
            CMD_LIKE => like(),
            CMD_DISLIKE => dislike(),
            CMD_PAUSE => {
                let p = !is_paused();
                commit(|c| {
                    c.paused = p;
                    if !p {
                        c.next_change = now() + c.interval_secs();
                    }
                });
                notify(t(if p { "paused_msg" } else { "resumed_msg" }));
                preview::refresh();
            }
            CMD_ABOUT_PIC => about_picture(),
            CMD_OPEN_FOLDER => open_folder(&expand_env(&cfg().folder)),
            CMD_PREVIEW => preview::show(),
            CMD_SHOW_WEATHER => {
                commit(|c| c.weather_on = !c.weather_on);
                apply_live();
                settings::refresh();
                let c = cfg();
                if c.weather_on && widgets::data_of(0).is_none() {
                    refresh_weather();
                }
                if c.weather_on_picture {
                    recompose();
                }
            }
            CMD_SHOW_CALC => {
                commit(|c| c.calc_on = !c.calc_on);
                apply_live();
                settings::refresh();
            }
            CMD_SHOW_NEWS => {
                commit(|c| c.news_on = !c.news_on);
                apply_live();
                refresh_news();
                settings::refresh();
            }
            CMD_CHECK_UPDATE => check_update(true),
            CMD_SETTINGS => settings::open(),
            CMD_EXIT => quit(),
            _ => {}
        }
    }

    // ------------------------------------------------------------ timer and worker events

    /// Runs every minute: picture change, weather, clean-up, update check.
    unsafe fn tick() {
        let c = cfg();
        let t_ = now();
        if !c.paused && t_ >= c.next_change {
            next_picture(false);
        }
        if c.weather_on && t_ - LAST_WEATHER.with(|l| l.get()) >= WEATHER_SECS {
            refresh_weather();
        }
        if c.news_on && t_ - LAST_NEWS.with(|l| l.get()) >= NEWS_SECS {
            refresh_news();
        }
        if t_ - c.last_cleanup >= 24 * 3600 {
            cleanup();
        }
        let up = t_ - STARTED.with(|s_| s_.get());
        if c.update_mode != 2 && up >= 120 && t_ - c.last_update_check >= 24 * 3600 {
            check_update(false);
        }
    }

    unsafe fn on_event(e: Event) {
        match e {
            Event::Picture { path, meta, new, offline, explicit } => {
                let s_ = path.to_string_lossy().into_owned();
                if new {
                    BUSY.with(|b| b.set(false));
                    push_history(&path);
                    commit(|c| {
                        c.current = s_.clone();
                        c.next_change = now() + c.interval_secs();
                    });
                } else if cfg().current != s_ {
                    commit(|c| c.current = s_.clone());
                }
                META.with(|m| *m.borrow_mut() = meta.clone());
                if let Some(img) = preview::current_image() {
                    preview::set_image(&img, &meta);
                }
                tray(NIM_MODIFY, None);
                if offline && explicit {
                    notify(t("offline_used"));
                } else if offline {
                    logln!("offline: used a saved picture");
                }
            }
            Event::PictureFailed { msg, explicit } => {
                BUSY.with(|b| b.set(false));
                commit(|c| c.next_change = now() + RETRY_SECS);
                if explicit {
                    let short: String = msg.chars().take(200).collect();
                    notify(&format!("{} {short}", t("dl_failed")));
                }
            }
            Event::Weather(wd) => {
                widgets::set_data(Some(wd));
                if cfg().weather_on_picture {
                    recompose();
                }
            }
            Event::News(v) => news_widget::set_items(v),
            Event::Weather2(wd) => widgets::set_data2(Some(wd)),
            Event::WeatherFailed(e) => {
                logln!("weather: {e}");
                // keep the last data; try again in 15 minutes
                LAST_WEATHER.with(|l| l.set(now() - WEATHER_SECS + RETRY_SECS));
            }
            Event::AutoPlace(p) => {
                AUTO_PLACE.with(|a| *a.borrow_mut() = p.name.clone());
                settings::refresh_place();
            }
            Event::Places(r, which) => settings::places(r, which),
            Event::UpdateNotSet => settings::update_result(Some(t("upd_not_set").to_string())),
            Event::UpdateNone => settings::update_result(Some(t("upd_none").to_string())),
            Event::UpdateError(e) => settings::update_result(Some(format!("{} {e}", t("upd_error")))),
            Event::UpdateAvailable { latest, manual } => {
                settings::update_result(None);
                if cfg().update_mode == 1 && !manual {
                    notify(t("upd_installing"));
                    send(Job::InstallUpdate(latest));
                } else {
                    show_update(latest);
                }
            }
            Event::UpdateReady(path) => {
                logln!("starting the update {}", path.display());
                let op = w("open");
                let f = w(&path.to_string_lossy());
                let a = w("/S");
                ShellExecuteW(null_mut(), op.as_ptr(), f.as_ptr(), a.as_ptr(), null(), SW_SHOWNORMAL);
                quit();
            }
            Event::Cleaned(n) => {
                if n > 0 {
                    settings::refresh_stats();
                }
            }
        }
    }

    unsafe fn arg_command(a: usize) {
        match a {
            ARG_SETTINGS => settings::open(),
            ARG_QUIT => quit(),
            ARG_NEXT => next_picture(true),
            ARG_PREVIEW => preview::show(),
            ARG_NEWYEAR => {
                newyear_show::start_test();
                newyear_sync();
            }
            _ => {}
        }
    }

    unsafe extern "system" fn main_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_COMMAND => {
                command(loword(wp) as u32);
                0
            }
            WM_TRAY => {
                match (lp as u32) & 0xffff {
                    WM_RBUTTONUP | WM_CONTEXTMENU => main_menu(h),
                    WM_LBUTTONDBLCLK => command(CMD_SETTINGS),
                    _ => {}
                }
                0
            }
            WM_HOTKEY => {
                match wp {
                    1 => command(CMD_NEXT),
                    2 => calc_widget::hotkey(),
                    3 => command(CMD_SHOW_WEATHER),
                    4 => command(CMD_LIKE),
                    _ => {}
                }
                0
            }
            WM_TIMER => {
                match wp {
                    TIMER_START => {
                        KillTimer(h, TIMER_START);
                        tick();
                    }
                    TIMER_NEWYEAR => newyear_sync(),
                    TIMER_DISPLAY => {
                        KillTimer(h, TIMER_DISPLAY);
                        apply_live();
                        recompose();
                    }
                    _ => tick(),
                }
                0
            }
            WM_DISPLAYCHANGE => {
                SetTimer(h, TIMER_DISPLAY, 2500, None);
                0
            }
            worker::WM_WORKER => {
                let e = Box::from_raw(lp as *mut Event);
                on_event(*e);
                0
            }
            WM_QUERYENDSESSION => 1,
            WM_ENDSESSION => {
                if wp != 0 {
                    let _ = config::save(&settings::with_snapshot(|_| {}).unwrap_or_else(cfg));
                }
                0
            }
            _ if msg == TASKBAR_CREATED.with(|t_| t_.get()) && msg != 0 => {
                tray(NIM_ADD, None);
                0
            }
            _ if msg == ARGS_MSG.with(|t_| t_.get()) && msg != 0 => {
                arg_command(wp);
                0
            }
            _ => DefWindowProcW(h, msg, wp, lp),
        }
    }

    fn parse_args() -> usize {
        let mut a = 0;
        for x in std::env::args().skip(1) {
            a = match x.trim_start_matches(['-', '/']).to_ascii_lowercase().as_str() {
                "settings" => ARG_SETTINGS,
                "quit" | "exit" => ARG_QUIT,
                "next" => ARG_NEXT,
                "preview" => ARG_PREVIEW,
                "newyear" => ARG_NEWYEAR,
                _ => a,
            };
        }
        a
    }

    pub unsafe fn run() {
        // a crash message goes to the log file (otherwise it is lost: the app has no console)
        std::panic::set_hook(Box::new(|info| logln!("PANIC: {info}")));
        let arg = parse_args();
        let am = w("WallpapersCommand");
        let args_msg = RegisterWindowMessageW(am.as_ptr());
        ARGS_MSG.with(|a| a.set(args_msg));

        // only one copy at a time: give the command to the running one
        let mname = w("Local\\WallpapersSingleInstance");
        let _mutex = windows_sys::Win32::System::Threading::CreateMutexW(null(), 0, mname.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let cn = w(MAIN_CLASS);
            let other = FindWindowW(cn.as_ptr(), null());
            if !other.is_null() {
                AllowSetForegroundWindow(ASFW_ANY);
                PostMessageW(other, args_msg, if arg == 0 { ARG_SETTINGS } else { arg }, 0);
            }
            return;
        }
        if arg == ARG_QUIT {
            return;
        }

        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES | ICC_BAR_CLASSES | ICC_HOTKEY_CLASS | ICC_WIN95_CLASSES,
        };
        InitCommonControlsEx(&icc);
        init_scale();
        logln!("Wallpapers {} started", updater::VERSION);

        let loaded = config::load();
        let first_run = loaded.is_none();
        let c = loaded.unwrap_or_else(|| {
            let ui_lang = windows_sys::Win32::Globalization::GetUserDefaultUILanguage();
            Settings { lang: Lang::from_langid(ui_lang), autostart: wallpaper::autostart_set(), ..Settings::default() }
        });
        i18n::set_lang(c.lang);
        set_cfg(c);
        if first_run {
            let _ = config::save(&cfg());
        }
        STARTED.with(|s_| s_.set(now()));
        load_history();
        if let Some(p) = current() {
            META.with(|m| *m.borrow_mut() = Library::meta(&p).unwrap_or_default());
        }

        register_class(MAIN_CLASS, Some(main_proc), null_mut());
        let cn = w(MAIN_CLASS);
        let title = w("Wallpapers");
        let main = CreateWindowExW(0, cn.as_ptr(), title.as_ptr(), WS_OVERLAPPED, 0, 0, 0, 0, null_mut(), null_mut(), hinstance(), null());
        MAIN.with(|m| m.set(main));
        let tc = w("TaskbarCreated");
        TASKBAR_CREATED.with(|t_| t_.set(RegisterWindowMessageW(tc.as_ptr())));
        WORKER.with(|w_| *w_.borrow_mut() = Some(worker::start(main as usize)));

        widgets::set_data(worker::load_weather_cache());
        widgets::set_data2(worker::load_weather_cache2());
        widgets::create();
        calc_widget::create();
        news_widget::set_items(worker::load_news_cache());
        news_widget::create();
        tray(NIM_ADD, None);
        let failed = register_hotkeys();
        if is_wine() || arg == ARG_PREVIEW {
            preview::show();
            if let Some(img) = preview::current_image() {
                preview::set_image(&img, &META.with(|m| m.borrow().clone()));
            }
        }
        if first_run || arg == ARG_SETTINGS {
            settings::open();
        }
        if !failed.is_empty() {
            notify(&format!("{} {}", t("hk_conflict"), failed.join(", ")));
        }
        if arg == ARG_NEXT {
            next_picture(true);
        }
        if arg == ARG_NEWYEAR {
            newyear_show::start_test();
        }
        newyear_sync();
        refresh_weather();
        refresh_news();
        SetTimer(main, TIMER_NEWYEAR, 1000, None);
        SetTimer(main, TIMER_START, 3000, None);
        SetTimer(main, TIMER_TICK, 60_000, None);

        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            let sw = settings::wnd();
            if !sw.is_null() && IsDialogMessageW(sw, &m) != 0 {
                continue;
            }
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        let _ = config::save(&settings::with_snapshot(|_| {}).unwrap_or_else(cfg));
        logln!("Wallpapers stopped");
    }
}
