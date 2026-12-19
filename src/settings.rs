//! Settings window: left navigation (like Windows 11 Settings) + one page per topic.
//! Changes are shown live; Save writes the INI file and closes, Close throws the changes away.

use crate::config::{shares, NEWS_COUNTRIES, SWITCH_SECS, Hotkey, Settings, CATEGORIES, COUNTRY_CODES, HOTKEYS, INTERVALS, SOURCES};
use crate::i18n::{t, Lang};
use crate::ui::*;
use crate::weather::Place;
use crate::{apply_live, cfg, preview, register_hotkeys, set_cfg};
use crate::widgets::{MAX_SIZE, MIN_SIZE};
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::System::SystemServices::{SS_LEFT, SS_RIGHT};

const TBM_GETPOS: u32 = WM_USER;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetFocus, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CLASS: &str = "WallpapersSettings";
const W: i32 = 860;
const H: i32 = 610;
const SIDEBAR: i32 = 210;
const PX: i32 = 236;
const PY: i32 = 70;
const PAGE_W: i32 = W - PX - 28;

const PAGES: [&str; 11] = [
    "tab_general", "tab_categories", "tab_sources", "tab_pictures", "tab_weather", "tab_place2", "tab_calc", "tab_news", "tab_hotkeys",
    "tab_updates", "tab_about",
];
const COUNTRIES: [&str; 8] = ["c_lv", "c_lt", "c_ee", "c_ua", "c_fi", "c_de", "c_pl", "c_se"];

const SIDE_BG: COLORREF = rgb(241, 243, 247);
const PAGE_BG: COLORREF = rgb(255, 255, 255);
const ACCENT: COLORREF = rgb(0, 103, 192);
const TEXT: COLORREF = rgb(26, 30, 38);
const NOTE: COLORREF = rgb(98, 106, 120);

const WM_REBUILD: u32 = WM_APP + 5;

// control ids
const ID_NAV: i32 = 1000;
const ID_SAVE: i32 = 1001;
const ID_CLOSE: i32 = 1002;
const ID_NOTE: i32 = 1999;
const ID_VALUE: i32 = 1998;
const ID_WARN: i32 = 1997;
const ID_LANG: i32 = 1100;
const ID_THEME: i32 = 1101;
const ID_AUTOSTART: i32 = 1102;
const ID_INTERVAL: i32 = 1103;
const ID_FIT: i32 = 1104;
const ID_OFFLINE: i32 = 1105;
const ID_MON: i32 = 1106;
const ID_MON_EACH: i32 = 1107;
const ID_MON_SPAN: i32 = 1108;
const ID_CAT_ON: i32 = 1200;
const ID_CAT_W: i32 = 1220;
const ID_CAT_PCT: i32 = 1240;
const ID_OWN: i32 = 1260;
const ID_SRC: i32 = 1300;
const ID_UNS_KEY: i32 = 1310;
const ID_PEX_KEY: i32 = 1311;
const ID_AI_PROV: i32 = 1312;
const ID_AI_PROMPT: i32 = 1313;
const ID_FOLDER: i32 = 1400;
const ID_BROWSE: i32 = 1401;
const ID_OPENF: i32 = 1402;
const ID_KEEP: i32 = 1403;
const ID_SIZE: i32 = 1404;
const ID_W_ON: i32 = 1500;
const ID_LOC_AUTO: i32 = 1501;
const ID_LOC_MAN: i32 = 1502;
const ID_COUNTRY: i32 = 1503;
const ID_CITY: i32 = 1504;
const ID_FIND: i32 = 1505;
const ID_UNITS: i32 = 1506;
const ID_VIEW: i32 = 1507;
const ID_DAYS: i32 = 1508;
const ID_PLACE: i32 = 1509;
const ID_W_TR: i32 = 1510;
const ID_W_TR_PCT: i32 = 1511;
const ID_DIM: i32 = 1512;
const ID_CLICK: i32 = 1513;
const ID_W_SIZE: i32 = 1514;
const ID_W_SIZE_PCT: i32 = 1515;
const ID_C_ON: i32 = 1600;
const ID_C_TR: i32 = 1601;
const ID_C_TR_PCT: i32 = 1602;
const ID_C_SIZE: i32 = 1603;
const ID_C_SIZE_PCT: i32 = 1604;
const ID_HK_ON: i32 = 1700;
const ID_HK: i32 = 1710;
const ID_UPD: i32 = 1800;
const ID_CHECK: i32 = 1801;
const ID_LASTCHECK: i32 = 1802;
const ID_UPD_URL: i32 = 1803;
const ID_UPD_MSG: i32 = 1804;
const ID_LOCAL: i32 = 1320;
const ID_LOCAL_BROWSE: i32 = 1321;
const ID_AI_KEY: i32 = 1322;
const ID_NASA_KEY: i32 = 1323;
const ID_PLACE_NOW: i32 = 1520;
const ID_STATS: i32 = 1420;
const ID_P2_ON: i32 = 1530;
const ID_COUNTRY2: i32 = 1531;
const ID_CITY2: i32 = 1532;
const ID_FIND2: i32 = 1533;
const ID_PLACE_NOW2: i32 = 1534;
const ID_SWITCH: i32 = 1535;
const ID_ANIM: i32 = 1536;
const ID_N_ON: i32 = 1900;
const ID_N_C: i32 = 1901;
const ID_N_LANG: i32 = 1910;
const ID_N_TR: i32 = 1911;
const ID_N_TR_PCT: i32 = 1912;
const ID_N_SIZE: i32 = 1913;
const ID_N_SIZE_PCT: i32 = 1914;

thread_local! {
    static WND: Cell<HWND> = const { Cell::new(null_mut()) };
    static PAGE: Cell<usize> = const { Cell::new(0) };
    static CTLS: RefCell<Vec<(HWND, usize)>> = const { RefCell::new(Vec::new()) };
    static OTHERS: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) };
    static BUILDING: Cell<bool> = const { Cell::new(false) };
    static SNAPSHOT: RefCell<Option<Settings>> = const { RefCell::new(None) };
    static UPD_MSG: RefCell<String> = const { RefCell::new(String::new()) };
    static HK_WARN: RefCell<String> = const { RefCell::new(String::new()) };
}

pub fn wnd() -> HWND {
    WND.with(|c| c.get())
}

pub fn is_open() -> bool {
    !wnd().is_null()
}

/// Settings saved on disk while the window is open (changes in the window are not saved yet).
pub fn with_snapshot(f: impl FnOnce(&mut Settings)) -> Option<Settings> {
    SNAPSHOT.with(|s| s.borrow_mut().as_mut().map(|x| {
        f(x);
        x.clone()
    }))
}

pub unsafe fn open() {
    if is_open() {
        ShowWindow(wnd(), SW_RESTORE);
        SetForegroundWindow(wnd());
        return;
    }
    register_class(CLASS, Some(proc_), null_mut());
    SNAPSHOT.with(|s| *s.borrow_mut() = Some(cfg()));
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
    let mut r = rect(0, 0, s(W), s(H));
    AdjustWindowRectEx(&mut r, style, 0, 0);
    let (ww, wh) = (r.right - r.left, r.bottom - r.top);
    // left of centre, so the widgets in the top-right corner stay visible
    let x = ((GetSystemMetrics(SM_CXSCREEN) - ww) / 2 - s(200)).max(s(16));
    let y = ((GetSystemMetrics(SM_CYSCREEN) - wh) / 2).max(0);
    let cn = w(CLASS);
    let title = w(t("settings_title"));
    let h = CreateWindowExW(0, cn.as_ptr(), title.as_ptr(), style, x, y, ww, wh, null_mut(), null_mut(), hinstance(), null());
    WND.with(|c| c.set(h));
    build();
    ShowWindow(h, SW_SHOW);
    SetForegroundWindow(h);
}

/// Rebuilds the open window (after a language change or a change from the tray menu).
pub unsafe fn refresh() {
    if is_open() {
        PostMessageW(wnd(), WM_REBUILD, 0, 0);
    }
}

// ---------------------------------------------------------------- control helpers

unsafe fn add(class: &str, txt: &str, style: u32, ex: u32, x: i32, y: i32, w_: i32, h_: i32, id: i32, page: usize) -> HWND {
    let cn = w(class);
    let tx = w(txt);
    let vis = if page == PAGE.with(|p| p.get()) { WS_VISIBLE } else { 0 };
    let h = CreateWindowExW(ex, cn.as_ptr(), tx.as_ptr(), WS_CHILD | vis | style, s(PX + x), s(PY + y), s(w_), s(h_), wnd(),
                            id as usize as HMENU, hinstance(), null());
    SendMessageW(h, WM_SETFONT, font(14, 400) as usize, 1);
    CTLS.with(|c| c.borrow_mut().push((h, page)));
    h
}

unsafe fn label(txt: &str, x: i32, y: i32, w_: i32, page: usize) -> HWND {
    add("STATIC", txt, SS_LEFT, 0, x, y + 3, w_, 20, 0, page)
}

unsafe fn note(txt: &str, x: i32, y: i32, w_: i32, h_: i32, page: usize) -> HWND {
    let h = add("STATIC", txt, SS_LEFT, 0, x, y, w_, h_, ID_NOTE, page);
    SendMessageW(h, WM_SETFONT, font(13, 400) as usize, 1);
    h
}

unsafe fn check(id: i32, txt: &str, x: i32, y: i32, w_: i32, on: bool, page: usize) -> HWND {
    let h = add("BUTTON", txt, BS_AUTOCHECKBOX as u32 | WS_TABSTOP, 0, x, y, w_, 24, id, page);
    SendMessageW(h, BM_SETCHECK, if on { BST_CHECKED as usize } else { 0 }, 0);
    h
}

unsafe fn radio(id: i32, txt: &str, x: i32, y: i32, w_: i32, on: bool, first: bool, page: usize) -> HWND {
    let st = BS_AUTORADIOBUTTON as u32 | WS_TABSTOP | if first { WS_GROUP } else { 0 };
    let h = add("BUTTON", txt, st, 0, x, y, w_, 24, id, page);
    SendMessageW(h, BM_SETCHECK, if on { BST_CHECKED as usize } else { 0 }, 0);
    h
}

unsafe fn combo(id: i32, x: i32, y: i32, w_: i32, items: &[&str], sel: usize, page: usize) -> HWND {
    let h = add("COMBOBOX", "", CBS_DROPDOWNLIST as u32 | WS_VSCROLL | WS_TABSTOP, 0, x, y, w_, 300, id, page);
    for it in items {
        let s_ = w(it);
        SendMessageW(h, CB_ADDSTRING, 0, s_.as_ptr() as isize);
    }
    SendMessageW(h, CB_SETCURSEL, sel, 0);
    h
}

unsafe fn edit(id: i32, txt: &str, x: i32, y: i32, w_: i32, h_: i32, style: u32, page: usize) -> HWND {
    add("EDIT", txt, ES_AUTOHSCROLL as u32 | WS_TABSTOP | style, WS_EX_CLIENTEDGE, x, y, w_, h_, id, page)
}

unsafe fn button(id: i32, txt: &str, x: i32, y: i32, w_: i32, page: usize) -> HWND {
    add("BUTTON", txt, BS_PUSHBUTTON as u32 | WS_TABSTOP, 0, x, y, w_, 30, id, page)
}

unsafe fn trackbar(id: i32, x: i32, y: i32, w_: i32, max: u32, pos: u32, page: usize) -> HWND {
    trackbar_from(id, x, y, w_, 0, max, pos, page)
}

unsafe fn trackbar_from(id: i32, x: i32, y: i32, w_: i32, min: u32, max: u32, pos: u32, page: usize) -> HWND {
    let h = add("msctls_trackbar32", "", TBS_NOTICKS as u32 | WS_TABSTOP, 0, x, y, w_, 24, id, page);
    SendMessageW(h, TBM_SETRANGEMIN, 0, min as isize);
    SendMessageW(h, TBM_SETRANGEMAX, 0, max as isize);
    SendMessageW(h, TBM_SETPOS, 1, pos as isize);
    h
}

unsafe fn hotkey(id: i32, x: i32, y: i32, w_: i32, hk: Hotkey, page: usize) -> HWND {
    let h = add("msctls_hotkey32", "", WS_TABSTOP, WS_EX_CLIENTEDGE, x, y, w_, 26, id, page);
    SendMessageW(h, HKM_SETHOTKEY, hk.vk as usize | (hk.mods as usize) << 8, 0);
    h
}

unsafe fn item(id: i32) -> HWND {
    GetDlgItem(wnd(), id)
}
unsafe fn checked(id: i32) -> bool {
    SendMessageW(item(id), BM_GETCHECK, 0, 0) == BST_CHECKED as isize
}
unsafe fn cursel(id: i32) -> usize {
    SendMessageW(item(id), CB_GETCURSEL, 0, 0).max(0) as usize
}
unsafe fn tbpos(id: i32) -> u32 {
    SendMessageW(item(id), TBM_GETPOS, 0, 0).max(0) as u32
}
unsafe fn txt(id: i32) -> String {
    get_text(item(id))
}
unsafe fn enable(id: i32, on: bool) {
    EnableWindow(item(id), on as i32);
}

// ---------------------------------------------------------------- building

unsafe fn destroy_children() {
    for (h, _) in CTLS.with(|c| std::mem::take(&mut *c.borrow_mut())) {
        DestroyWindow(h);
    }
    for h in OTHERS.with(|c| std::mem::take(&mut *c.borrow_mut())) {
        DestroyWindow(h);
    }
}

unsafe fn build() {
    BUILDING.with(|b| b.set(true));
    destroy_children();
    set_text(wnd(), t("settings_title"));
    let c = cfg();
    let hi = hinstance();

    // navigation list
    let lb = w("LISTBOX");
    let nav = CreateWindowExW(0, lb.as_ptr(), null(),
                              WS_CHILD | WS_VISIBLE | WS_TABSTOP | (LBS_OWNERDRAWFIXED | LBS_HASSTRINGS | LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32,
                              s(10), s(78), s(SIDEBAR - 20), s(40 * PAGES.len() as i32), wnd(), ID_NAV as usize as HMENU, hi, null());
    SendMessageW(nav, WM_SETFONT, font(14, 400) as usize, 1);
    for p in PAGES {
        let s_ = w(t(p));
        SendMessageW(nav, LB_ADDSTRING, 0, s_.as_ptr() as isize);
    }
    SendMessageW(nav, LB_SETCURSEL, PAGE.with(|p| p.get()), 0);
    // bottom buttons
    let bt = w("BUTTON");
    let save_t = w(t("btn_save"));
    let close_t = w(t("btn_close"));
    let save = CreateWindowExW(0, bt.as_ptr(), save_t.as_ptr(), WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
                               s(W - 252), s(H - 50), s(110), s(34), wnd(), ID_SAVE as usize as HMENU, hi, null());
    let close = CreateWindowExW(0, bt.as_ptr(), close_t.as_ptr(), WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32,
                                s(W - 132), s(H - 50), s(110), s(34), wnd(), ID_CLOSE as usize as HMENU, hi, null());
    for h in [save, close] {
        SendMessageW(h, WM_SETFONT, font(14, 400) as usize, 1);
    }
    OTHERS.with(|o| o.borrow_mut().extend([nav, save, close]));

    let lx = 210; // x of the value column
    // 0 General
    let p = 0;
    label(t("lbl_language"), 0, 0, 200, p);
    let names: Vec<&str> = Lang::ALL.iter().map(|l| l.name()).collect();
    combo(ID_LANG, lx, 0, 240, &names, c.lang as usize, p);
    label(t("lbl_theme"), 0, 38, 200, p);
    combo(ID_THEME, lx, 38, 240, &[t("theme_dark"), t("theme_light"), t("theme_ukraine")], c.theme.min(2) as usize, p);
    label(t("lbl_interval"), 0, 76, 200, p);
    let ints: Vec<&str> = INTERVALS.iter().map(|(k, _)| t(k)).collect();
    combo(ID_INTERVAL, lx, 76, 240, &ints, c.interval, p);
    label(t("lbl_fit"), 0, 114, 200, p);
    combo(ID_FIT, lx, 114, 240, &[t("fit_fill"), t("fit_fit"), t("fit_stretch"), t("fit_center")], c.fit, p);
    check(ID_AUTOSTART, t("chk_autostart"), 0, 156, PAGE_W, c.autostart, p);
    check(ID_OFFLINE, t("chk_offline"), 0, 186, PAGE_W, c.offline, p);
    add("BUTTON", t("grp_monitors"), BS_GROUPBOX as u32, 0, 0, 226, PAGE_W, 144, 0, p);
    check(ID_MON, t("chk_monitors"), 16, 252, PAGE_W - 32, c.monitors_on, p);
    radio(ID_MON_EACH, t("mon_each"), 40, 282, PAGE_W - 60, !c.monitors_span, true, p);
    radio(ID_MON_SPAN, t("mon_span"), 40, 310, PAGE_W - 60, c.monitors_span, false, p);
    let mons = crate::wallpaper::monitors();
    let list: Vec<String> = mons.iter().map(|m| format!("{}×{}", m.w, m.h)).collect();
    note(&t("mon_found").replace("{n}", &mons.len().to_string()).replace("{list}", &list.join(", ")), 16, 342, PAGE_W - 32, 20, p);

    // 1 Categories
    let p = 1;
    note(t("cat_hint"), 0, 0, PAGE_W, 36, p);
    for (i, k) in CATEGORIES.iter().enumerate() {
        let y = 40 + i as i32 * 26;
        check(ID_CAT_ON + i as i32, t(k), 0, y, 170, c.cat_on[i], p);
        trackbar(ID_CAT_W + i as i32, 180, y - 1, 330, 100, c.cat_weight[i], p);
        add("STATIC", "", SS_RIGHT, 0, 520, y + 3, 60, 20, ID_CAT_PCT + i as i32, p);
    }
    label(t("lbl_own_words"), 0, 392, PAGE_W, p);
    edit(ID_OWN, &c.own_words, 0, 416, PAGE_W, 26, 0, p);

    // 2 Sources
    let p = 2;
    note(t("src_hint"), 0, 0, PAGE_W, 20, p);
    for (i, k) in SOURCES.iter().enumerate() {
        let y = 28 + i as i32 * 30;
        let wide = if i == 5 { 200 } else { 330 };
        check(ID_SRC + i as i32, t(k), 0, y, wide, c.src_on[i], p);
        if i == 2 || i == 3 || i == 4 {
            label(t("lbl_api_key"), 340, y, 50, p);
            let (v, id) = match i {
                2 => (&c.nasa_key, ID_NASA_KEY),
                3 => (&c.unsplash_key, ID_UNS_KEY),
                _ => (&c.pexels_key, ID_PEX_KEY),
            };
            edit(id, v, 395, y - 1, PAGE_W - 395, 26, ES_PASSWORD as u32, p);
        }
        if i == 5 {
            edit(ID_LOCAL, &c.local_folder, 210, y - 1, PAGE_W - 210 - 110, 26, 0, p);
            button(ID_LOCAL_BROWSE, t("btn_browse"), PAGE_W - 100, y - 3, 100, p);
        }
    }
    label(t("lbl_ai_provider"), 20, 248, 150, p);
    combo(ID_AI_PROV, 170, 246, 200, &[t("ai_pollinations"), t("ai_openai"), t("ai_stability")], c.ai_provider, p);
    label(t("lbl_ai_key"), 384, 248, 50, p);
    edit(ID_AI_KEY, &c.ai_key, 440, 247, PAGE_W - 440, 26, ES_PASSWORD as u32, p);
    label(t("lbl_ai_prompt"), 20, 284, PAGE_W - 20, p);
    edit(ID_AI_PROMPT, &c.ai_prompt, 20, 308, PAGE_W - 20, 58, (ES_MULTILINE | ES_AUTOVSCROLL) as u32, p);
    note(t("src_google_note"), 0, 384, PAGE_W, 40, p);

    // 3 Pictures
    let p = 3;
    label(t("lbl_folder"), 0, 0, PAGE_W, p);
    edit(ID_FOLDER, &c.folder, 0, 26, PAGE_W - 220, 26, 0, p);
    button(ID_BROWSE, t("btn_browse"), PAGE_W - 210, 24, 100, p);
    button(ID_OPENF, t("btn_open"), PAGE_W - 100, 24, 100, p);
    label(t("lbl_keep_days"), 0, 74, 400, p);
    edit(ID_KEEP, &c.keep_days.to_string(), 410, 72, 90, 26, ES_NUMBER as u32, p);
    label(t("lbl_size_limit"), 0, 110, 400, p);
    edit(ID_SIZE, &c.size_limit_mb.to_string(), 410, 108, 90, 26, ES_NUMBER as u32, p);
    note(t("pics_note"), 0, 152, PAGE_W, 40, p);
    add("STATIC", &stats_text(), SS_LEFT, 0, 0, 200, PAGE_W, 20, ID_STATS, p);

    // 4 Weather
    let p = 4;
    check(ID_W_ON, t("chk_weather"), 0, 0, PAGE_W, c.weather_on, p);
    label(t("lbl_location"), 0, 34, 200, p);
    radio(ID_LOC_AUTO, t("loc_auto"), 20, 58, PAGE_W - 20, c.loc_auto, true, p);
    radio(ID_LOC_MAN, t("loc_manual"), 20, 86, PAGE_W - 20, !c.loc_auto, false, p);
    label(t("lbl_country"), 44, 120, 80, p);
    let cs: Vec<&str> = COUNTRIES.iter().map(|k| t(k)).collect();
    combo(ID_COUNTRY, 128, 117, 160, &cs, c.country.min(COUNTRIES.len() - 1), p);
    label(t("lbl_city"), 302, 120, 64, p);
    edit(ID_CITY, &c.city, 368, 117, 130, 26, 0, p);
    button(ID_FIND, t("btn_find"), 506, 115, PAGE_W - 506, p);
    add("STATIC", &place_text(&c), SS_LEFT, 0, 44, 150, PAGE_W - 44, 20, ID_PLACE_NOW, p);
    let dy = 22;
    label(t("lbl_units"), 0, 160 + dy, 160, p);
    combo(ID_UNITS, 170, 157 + dy, 200, &[t("units_c"), t("units_f")], c.fahrenheit as usize, p);
    label(t("lbl_view"), 0, 196 + dy, 160, p);
    combo(ID_VIEW, 170, 193 + dy, 200, &[t("view_days"), t("view_daynight")], c.daynight as usize, p);
    label(t("lbl_days"), 386, 196 + dy, 70, p);
    combo(ID_DAYS, 460, 193 + dy, 70, &["1", "2", "3", "4", "5"], (c.days.clamp(1, 5) - 1) as usize, p);
    label(t("lbl_place"), 0, 232 + dy, 160, p);
    combo(ID_PLACE, 170, 229 + dy, 280, &[t("place_widget"), t("place_picture")], c.weather_on_picture as usize, p);
    label(t("lbl_transparency"), 0, 270 + dy, 160, p);
    trackbar(ID_W_TR, 170, 266 + dy, 300, 80, c.weather_transp, p);
    add("STATIC", "", SS_LEFT, 0, 480, 270 + dy, 60, 20, ID_W_TR_PCT, p);
    check(ID_DIM, t("chk_dim"), 0, 306 + dy, PAGE_W, c.dim, p);
    check(ID_CLICK, t("chk_click_through"), 0, 336 + dy, PAGE_W, c.click_through, p);
    label(t("lbl_size"), 0, 372 + dy, 160, p);
    trackbar_from(ID_W_SIZE, 170, 368 + dy, 300, MIN_SIZE, MAX_SIZE, c.weather_size, p);
    add("STATIC", "", SS_LEFT, 0, 480, 372 + dy, 60, 20, ID_W_SIZE_PCT, p);
    note(t("size_note"), 0, 400 + dy, PAGE_W, 20, p);

    // 5 Second place and animation
    let p = 5;
    check(ID_P2_ON, t("chk_place2"), 0, 0, PAGE_W, c.loc2_on, p);
    label(t("lbl_country"), 24, 40, 80, p);
    let cs2: Vec<&str> = COUNTRIES.iter().map(|k| t(k)).collect();
    combo(ID_COUNTRY2, 108, 37, 160, &cs2, c.loc2_country.min(COUNTRIES.len() - 1), p);
    label(t("lbl_city"), 282, 40, 64, p);
    edit(ID_CITY2, &c.loc2_city, 348, 37, 150, 26, 0, p);
    button(ID_FIND2, t("btn_find"), 506, 35, PAGE_W - 506, p);
    add("STATIC", &place_text2(&c), SS_LEFT, 0, 24, 70, PAGE_W - 24, 20, ID_PLACE_NOW2, p);
    label(t("lbl_switch"), 0, 116, 200, p);
    let sw: Vec<String> = SWITCH_SECS.iter().map(|&v| if v == 0 { t("sw_manual").to_string() } else { t("sw_secs").replace("{n}", &v.to_string()) }).collect();
    let swr: Vec<&str> = sw.iter().map(|x| x.as_str()).collect();
    combo(ID_SWITCH, 210, 113, 280, &swr, SWITCH_SECS.iter().position(|&v| v == c.switch_secs).unwrap_or(0), p);
    note(t("switch_note"), 0, 152, PAGE_W, 40, p);
    check(ID_ANIM, t("chk_anim"), 0, 210, PAGE_W, c.anim, p);

    // 6 Calculator
    let p = 6;
    check(ID_C_ON, t("chk_calc"), 0, 0, PAGE_W, c.calc_on, p);
    label(t("lbl_transparency"), 0, 40, 160, p);
    trackbar(ID_C_TR, 170, 36, 300, 80, c.calc_transp, p);
    add("STATIC", "", SS_LEFT, 0, 480, 40, 60, 20, ID_C_TR_PCT, p);
    label(t("lbl_size"), 0, 80, 160, p);
    trackbar_from(ID_C_SIZE, 170, 76, 300, MIN_SIZE, MAX_SIZE, c.calc_size, p);
    add("STATIC", "", SS_LEFT, 0, 480, 80, 60, 20, ID_C_SIZE_PCT, p);
    note(t("size_note"), 0, 110, PAGE_W, 20, p);
    label(t("lbl_last_result"), 0, 146, 260, p);
    let last = if c.calc_last.is_empty() { "—".to_string() } else { c.calc_last.clone() };
    add("STATIC", &last, SS_LEFT, 0, 270, 149, PAGE_W - 270, 20, ID_VALUE, p);
    note(t("calc_note"), 0, 186, PAGE_W, 64, p);

    // 7 News
    let p = 7;
    check(ID_N_ON, t("chk_news"), 0, 0, PAGE_W, c.news_on, p);
    label(t("lbl_news_countries"), 0, 40, PAGE_W, p);
    for (i, (_, k)) in NEWS_COUNTRIES.iter().enumerate() {
        check(ID_N_C + i as i32, t(k), 20 + i as i32 * 170, 66, 160, c.news_countries >> i & 1 == 1, p);
    }
    label(t("lbl_news_lang"), 0, 112, 200, p);
    combo(ID_N_LANG, 210, 109, 240, &["English", "Latviešu", "Українська"], c.news_lang.min(2), p);
    label(t("lbl_transparency"), 0, 154, 160, p);
    trackbar(ID_N_TR, 170, 150, 300, 80, c.news_transp, p);
    add("STATIC", "", SS_LEFT, 0, 480, 154, 60, 20, ID_N_TR_PCT, p);
    label(t("lbl_size"), 0, 194, 160, p);
    trackbar_from(ID_N_SIZE, 170, 190, 300, MIN_SIZE, MAX_SIZE, c.news_size, p);
    add("STATIC", "", SS_LEFT, 0, 480, 194, 60, 20, ID_N_SIZE_PCT, p);
    note(t("size_note"), 0, 224, PAGE_W, 20, p);
    note(t("news_note"), 0, 258, PAGE_W, 80, p);

    // 8 Hotkeys
    let p = 8;
    note(t("hk_hint"), 0, 0, PAGE_W, 36, p);
    for (i, k) in HOTKEYS.iter().enumerate() {
        let y = 50 + i as i32 * 40;
        check(ID_HK_ON + i as i32, t(k), 0, y, 300, c.hotkeys[i].on, p);
        hotkey(ID_HK + i as i32, 310, y - 1, 220, c.hotkeys[i], p);
    }
    let warn = HK_WARN.with(|h| h.borrow().clone());
    add("STATIC", &warn, SS_LEFT, 0, 0, 216, PAGE_W, 44, ID_WARN, p);

    // 9 Updates
    let p = 9;
    label(t("lbl_update_mode"), 0, 0, 230, p);
    combo(ID_UPD, 240, 0, 290, &[t("upd_ask"), t("upd_auto"), t("upd_off")], c.update_mode, p);
    label(t("lbl_version"), 0, 44, 230, p);
    add("STATIC", crate::updater::VERSION, SS_LEFT, 0, 240, 47, 290, 20, ID_VALUE, p);
    label(t("lbl_last_check"), 0, 74, 230, p);
    let lc = if c.last_update_check == 0 { t("never").to_string() } else { format!("{} UTC", crate::util::datetime_str(c.last_update_check)) };
    add("STATIC", &lc, SS_LEFT, 0, 240, 77, 290, 20, ID_LASTCHECK, p);
    label(t("upd_url"), 0, 110, 230, p);
    edit(ID_UPD_URL, &c.update_url, 240, 108, PAGE_W - 240, 26, 0, p);
    button(ID_CHECK, t("btn_check"), 0, 148, 200, p);
    let um = UPD_MSG.with(|m| m.borrow().clone());
    add("STATIC", &um, SS_LEFT, 0, 212, 154, PAGE_W - 212, 40, ID_UPD_MSG, p);
    note(t("upd_source"), 0, 200, PAGE_W, 60, p);

    // 10 About
    let p = 10;
    add("STATIC", &t("about_text").replace("{v}", crate::updater::VERSION), SS_LEFT, 0, 0, 0, PAGE_W, 176, 0, p);
    add("STATIC", &format!("{}\n{}", crate::config::ini_path().display(), crate::util::local_dir().join("wallpapers.log").display()),
        SS_LEFT, 0, 0, 178, PAGE_W, 40, ID_NOTE, p);
    add("STATIC", crate::newyear_show::CREDIT, SS_LEFT, 0, 0, 230, PAGE_W, 40, ID_NOTE, p);

    BUILDING.with(|b| b.set(false));
    update_enables();
    update_values();
    InvalidateRect(wnd(), null(), 1);
}

unsafe fn show_page(p: usize) {
    PAGE.with(|c| c.set(p));
    for (h, pg) in CTLS.with(|c| c.borrow().clone()) {
        ShowWindow(h, if pg == p { SW_SHOW } else { SW_HIDE });
    }
    let r = rect(s(SIDEBAR), 0, s(W), s(PY));
    InvalidateRect(wnd(), &r, 1);
}

unsafe fn update_enables() {
    let mon = checked(ID_MON);
    enable(ID_MON_EACH, mon);
    enable(ID_MON_SPAN, mon);
    for i in 0..CATEGORIES.len() as i32 {
        enable(ID_CAT_W + i, checked(ID_CAT_ON + i));
    }
    enable(ID_NASA_KEY, checked(ID_SRC + 2));
    enable(ID_UNS_KEY, checked(ID_SRC + 3));
    enable(ID_LOCAL, checked(ID_SRC + 5));
    enable(ID_LOCAL_BROWSE, checked(ID_SRC + 5));
    enable(ID_PEX_KEY, checked(ID_SRC + 4));
    let ai = checked(ID_SRC + 6);
    enable(ID_AI_PROV, ai);
    enable(ID_AI_PROMPT, ai);
    enable(ID_AI_KEY, ai && cursel(ID_AI_PROV) != 0);
    let man = checked(ID_LOC_MAN);
    for id in [ID_COUNTRY, ID_CITY, ID_FIND] {
        enable(id, man);
    }
    let p2 = checked(ID_P2_ON);
    for id in [ID_COUNTRY2, ID_CITY2, ID_FIND2, ID_SWITCH] {
        enable(id, p2);
    }
    for i in 0..NEWS_COUNTRIES.len() as i32 {
        enable(ID_N_C + i, checked(ID_N_ON));
    }
    enable(ID_N_LANG, checked(ID_N_ON));
    enable(ID_DAYS, cursel(ID_VIEW) == 0);
    for i in 0..HOTKEYS.len() as i32 {
        enable(ID_HK + i, checked(ID_HK_ON + i));
    }
}

unsafe fn update_values() {
    let on: Vec<bool> = (0..CATEGORIES.len() as i32).map(|i| checked(ID_CAT_ON + i)).collect();
    let wt: Vec<u32> = (0..CATEGORIES.len() as i32).map(|i| tbpos(ID_CAT_W + i)).collect();
    for (i, v) in shares(&on, &wt).iter().enumerate() {
        set_text(item(ID_CAT_PCT + i as i32), &format!("{v} %"));
    }
    set_text(item(ID_W_TR_PCT), &format!("{} %", tbpos(ID_W_TR)));
    set_text(item(ID_C_TR_PCT), &format!("{} %", tbpos(ID_C_TR)));
    set_text(item(ID_W_SIZE_PCT), &format!("{} %", tbpos(ID_W_SIZE)));
    set_text(item(ID_C_SIZE_PCT), &format!("{} %", tbpos(ID_C_SIZE)));
    set_text(item(ID_N_TR_PCT), &format!("{} %", tbpos(ID_N_TR)));
    set_text(item(ID_N_SIZE_PCT), &format!("{} %", tbpos(ID_N_SIZE)));
}

/// Reads every control into a Settings value.
unsafe fn collect() -> Settings {
    let mut c = cfg();
    c.lang = Lang::ALL[cursel(ID_LANG).min(3)];
    c.theme = cursel(ID_THEME).min(2) as u32;
    c.interval = cursel(ID_INTERVAL);
    c.fit = cursel(ID_FIT);
    c.autostart = checked(ID_AUTOSTART);
    c.offline = checked(ID_OFFLINE);
    c.monitors_on = checked(ID_MON);
    c.monitors_span = checked(ID_MON_SPAN);
    for i in 0..CATEGORIES.len() {
        c.cat_on[i] = checked(ID_CAT_ON + i as i32);
        c.cat_weight[i] = tbpos(ID_CAT_W + i as i32);
    }
    c.own_words = txt(ID_OWN);
    for i in 0..SOURCES.len() {
        c.src_on[i] = checked(ID_SRC + i as i32);
    }
    c.unsplash_key = txt(ID_UNS_KEY);
    c.pexels_key = txt(ID_PEX_KEY);
    c.nasa_key = txt(ID_NASA_KEY);
    c.local_folder = txt(ID_LOCAL);
    c.ai_key = txt(ID_AI_KEY);
    c.ai_provider = cursel(ID_AI_PROV);
    c.ai_prompt = txt(ID_AI_PROMPT).replace("\r\n", " ");
    c.folder = txt(ID_FOLDER);
    c.keep_days = txt(ID_KEEP).parse().unwrap_or(c.keep_days);
    c.size_limit_mb = txt(ID_SIZE).parse().unwrap_or(c.size_limit_mb);
    c.weather_on = checked(ID_W_ON);
    c.loc_auto = checked(ID_LOC_AUTO);
    c.country = cursel(ID_COUNTRY);
    c.city = txt(ID_CITY);
    c.fahrenheit = cursel(ID_UNITS) == 1;
    c.daynight = cursel(ID_VIEW) == 1;
    c.days = cursel(ID_DAYS) as u32 + 1;
    c.weather_on_picture = cursel(ID_PLACE) == 1;
    c.weather_transp = tbpos(ID_W_TR);
    c.weather_size = tbpos(ID_W_SIZE).clamp(MIN_SIZE, MAX_SIZE);
    c.dim = checked(ID_DIM);
    c.click_through = checked(ID_CLICK);
    c.loc2_on = checked(ID_P2_ON);
    c.loc2_country = cursel(ID_COUNTRY2);
    c.loc2_city = txt(ID_CITY2);
    c.switch_secs = SWITCH_SECS[cursel(ID_SWITCH).min(SWITCH_SECS.len() - 1)];
    c.anim = checked(ID_ANIM);
    c.news_on = checked(ID_N_ON);
    c.news_countries = (0..NEWS_COUNTRIES.len()).fold(0u32, |a, i| a | (checked(ID_N_C + i as i32) as u32) << i);
    c.news_lang = cursel(ID_N_LANG).min(2);
    c.news_transp = tbpos(ID_N_TR);
    c.news_size = tbpos(ID_N_SIZE).clamp(MIN_SIZE, MAX_SIZE);
    c.calc_on = checked(ID_C_ON);
    c.calc_transp = tbpos(ID_C_TR);
    c.calc_size = tbpos(ID_C_SIZE).clamp(MIN_SIZE, MAX_SIZE);
    for i in 0..HOTKEYS.len() {
        let v = SendMessageW(item(ID_HK + i as i32), HKM_GETHOTKEY, 0, 0) as usize;
        let (vk, mods) = ((v & 0xff) as u8, ((v >> 8) & 0x07) as u8);
        c.hotkeys[i].on = checked(ID_HK_ON + i as i32);
        if vk != 0 {
            c.hotkeys[i].vk = vk;
            c.hotkeys[i].mods = mods;
        }
    }
    c.update_mode = cursel(ID_UPD);
    c.update_url = txt(ID_UPD_URL).trim().to_string();
    c
}

unsafe fn on_change() {
    if BUILDING.with(|b| b.get()) || !is_open() {
        return;
    }
    let c = collect();
    set_cfg(c);
    update_enables();
    update_values();
    apply_live();
}

/// Settings that change how the wallpaper image looks.
fn look(c: &Settings) -> impl PartialEq {
    ((c.fit, c.monitors_on, c.monitors_span, c.weather_on, c.weather_on_picture, c.dim, c.calc_on, c.weather_transp),
     (c.weather_size, c.calc_size),
     (c.theme, c.lang, c.fahrenheit, c.daynight, c.days, c.weather_pos, c.calc_pos),
     (c.loc2_on, c.news_on, c.news_size, c.news_pos))
}

fn place(c: &Settings) -> impl PartialEq {
    (c.weather_on, c.loc_auto, c.place_name.clone(), c.lat.to_bits(), c.lon.to_bits(),
     (c.loc2_on, c.loc2_place.clone(), c.loc2_lat.to_bits(), c.loc2_lon.to_bits()))
}

/// What decides which headlines are read.
fn news_key(c: &Settings) -> impl PartialEq {
    (c.news_on, c.news_countries, c.news_lang)
}

unsafe fn save() {
    let c = collect();
    set_cfg(c.clone());
    let old = SNAPSHOT.with(|s| s.borrow_mut().take()).unwrap_or_else(|| c.clone());
    crate::wallpaper::set_autostart(c.autostart);
    if c.interval != old.interval {
        crate::commit(|x| x.next_change = crate::util::now() + x.interval_secs());
    }
    if news_key(&c) != news_key(&old) {
        crate::refresh_news();
    }
    if place(&c) != place(&old) {
        crate::refresh_weather();
    } else if look(&c) != look(&old) {
        crate::recompose();
    }
    let failed = register_hotkeys();
    let msg = match crate::config::save(&c) {
        Ok(p) => format!("{} {}", t("saved"), p.display()),
        Err(e) => format!("{} {e}", t("calc_error")),
    };
    apply_live();
    if !failed.is_empty() {
        let list = failed.join(", ");
        HK_WARN.with(|h| *h.borrow_mut() = format!("{} {list}", t("hk_conflict")));
        msgbox(wnd(), &format!("{} {list}", t("hk_conflict")), t("app_title"), MB_ICONWARNING);
        // keep the window open on the Hotkeys page so the user can pick another combination
        SNAPSHOT.with(|s| *s.borrow_mut() = Some(cfg()));
        PAGE.with(|p| p.set(8));
        build();
        return;
    }
    HK_WARN.with(|h| h.borrow_mut().clear());
    preview::toast(&msg);
    crate::log::write(&msg);
    DestroyWindow(wnd());
}

unsafe fn discard() {
    if let Some(snap) = SNAPSHOT.with(|s| s.borrow_mut().take()) {
        set_cfg(snap);
        apply_live();
    }
    DestroyWindow(wnd());
}

fn stats_text() -> String {
    let lib = crate::library::Library::new(crate::util::expand_env(&cfg().folder));
    let (n, bytes, liked) = lib.stats();
    t("pics_stats")
        .replace("{n}", &n.to_string())
        .replace("{mb}", &format!("{:.0}", bytes as f64 / 1_048_576.0))
        .replace("{liked}", &liked.to_string())
}

fn place_text(c: &Settings) -> String {
    let auto = crate::auto_place();
    if c.loc_auto {
        if auto.is_empty() { String::new() } else { format!("{} {auto}", t("place_now")) }
    } else {
        format!("{} {} ({:.2}, {:.2})", t("place_now"), c.place_name, c.lat, c.lon)
    }
}

pub unsafe fn refresh_stats() {
    if is_open() {
        set_text(item(ID_STATS), &stats_text());
    }
}

fn place_text2(c: &Settings) -> String {
    format!("{} {} ({:.2}, {:.2})", t("place_now"), c.loc2_place, c.loc2_lat, c.loc2_lon)
}

pub unsafe fn refresh_place() {
    if is_open() {
        set_text(item(ID_PLACE_NOW), &place_text(&cfg()));
        set_text(item(ID_PLACE_NOW2), &place_text2(&cfg()));
    }
}

/// Result of an update check (None = a new version was found, the question comes next).
pub unsafe fn update_result(msg: Option<String>) {
    let m = msg.unwrap_or_default();
    UPD_MSG.with(|u| *u.borrow_mut() = m.clone());
    if is_open() {
        set_text(item(ID_UPD_MSG), &m);
        let c = cfg();
        set_text(item(ID_LASTCHECK), &format!("{} UTC", crate::util::datetime_str(c.last_update_check)));
    }
}

unsafe fn choose_place(p: &Place, which: u8) {
    let (name, lat, lon) = (p.name.clone(), p.lat, p.lon);
    let mut c = cfg();
    if which == 1 {
        c.loc2_place = name;
        c.loc2_lat = lat;
        c.loc2_lon = lon;
    } else {
        c.place_name = name;
        c.lat = lat;
        c.lon = lon;
    }
    set_cfg(c);
    refresh_place();
}

/// Answer of the place search: one place is taken at once, several are offered in a menu.
pub unsafe fn places(r: Result<Vec<Place>, String>, which: u8) {
    if !is_open() {
        return;
    }
    let find_id = if which == 1 { ID_FIND2 } else { ID_FIND };
    EnableWindow(item(find_id), 1);
    let list = match r {
        Ok(l) => l,
        Err(e) => {
            msgbox(wnd(), &format!("{} {e}", t("upd_error")), t("app_title"), MB_ICONWARNING);
            return;
        }
    };
    match list.len() {
        0 => {
            msgbox(wnd(), t("find_none"), t("app_title"), MB_ICONINFORMATION);
        }
        1 => choose_place(&list[0], which),
        _ => {
            let m = CreatePopupMenu();
            for (i, p) in list.iter().enumerate().take(10) {
                let s_ = w(&p.name);
                AppendMenuW(m, MF_STRING, i + 1, s_.as_ptr());
            }
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(item(find_id), &mut r);
            let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTALIGN, r.right, r.bottom, 0, wnd(), null());
            DestroyMenu(m);
            if cmd > 0 {
                choose_place(&list[cmd as usize - 1], which);
            }
        }
    }
}

unsafe fn find(which: u8) {
    let (city_id, country_id, find_id) = if which == 1 { (ID_CITY2, ID_COUNTRY2, ID_FIND2) } else { (ID_CITY, ID_COUNTRY, ID_FIND) };
    let name = txt(city_id);
    if name.trim().is_empty() {
        return;
    }
    let cc = COUNTRY_CODES[cursel(country_id).min(COUNTRY_CODES.len() - 1)];
    EnableWindow(item(find_id), 0);
    crate::find_place(&name, cc, which);
}

/// Folder picker (classic Windows folder dialog).
unsafe fn browse(start: &str) -> Option<String> {
    use windows_sys::Win32::UI::Shell::{SHBrowseForFolderW, SHGetPathFromIDListW, BROWSEINFOW};
    let title = w(t("browse_title"));
    let mut bi: BROWSEINFOW = std::mem::zeroed();
    bi.hwndOwner = wnd();
    bi.lpszTitle = title.as_ptr();
    bi.ulFlags = 0x0001 | 0x0040; // BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE
    let _ = start;
    let pidl = SHBrowseForFolderW(&bi);
    if pidl.is_null() {
        return None;
    }
    let mut buf = [0u16; 1024];
    let ok = SHGetPathFromIDListW(pidl, buf.as_mut_ptr()) != 0;
    windows_sys::Win32::System::Com::CoTaskMemFree(pidl as _);
    if !ok {
        return None;
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
    Some(String::from_utf16_lossy(&buf[..n]))
}

// ---------------------------------------------------------------- window procedure

unsafe extern "system" fn proc_(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => {
            let dc = wp as HDC;
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(h, &mut r);
            fill(dc, r, PAGE_BG);
            fill(dc, rect(0, 0, s(SIDEBAR), r.bottom), SIDE_BG);
            1
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(h, &mut r);
            // app name + version in the sidebar
            text(dc, t("app_title"), rect(s(22), s(18), s(SIDEBAR - 30), s(28)), font(20, 700), TEXT, LEFT);
            text(dc, crate::updater::VERSION, rect(s(22), s(44), s(SIDEBAR - 30), s(20)), font(12, 400), NOTE, LEFT);
            // page title
            let p = PAGE.with(|c| c.get());
            text(dc, t(PAGES[p]), rect(s(PX), s(14), s(PAGE_W), s(40)), font(24, 600), TEXT, LEFT);
            fill(dc, rect(s(SIDEBAR), r.bottom - s(66), r.right - s(SIDEBAR), 1), rgb(228, 231, 237));
            EndPaint(h, &ps);
            0
        }
        WM_CTLCOLORSTATIC => {
            let dc = wp as HDC;
            let id = GetDlgCtrlID(lp as HWND);
            let col = match id {
                ID_NOTE => NOTE,
                ID_WARN => rgb(196, 43, 28),
                ID_VALUE | ID_LASTCHECK | ID_W_TR_PCT | ID_C_TR_PCT | ID_W_SIZE_PCT | ID_C_SIZE_PCT | ID_PLACE_NOW | ID_PLACE_NOW2 | ID_N_TR_PCT | ID_N_SIZE_PCT | ID_UPD_MSG | ID_STATS => ACCENT,
                x if (ID_CAT_PCT..ID_CAT_PCT + 20).contains(&x) => ACCENT,
                _ => TEXT,
            };
            SetTextColor(dc, col);
            SetBkColor(dc, PAGE_BG);
            brush(PAGE_BG) as LRESULT
        }
        WM_CTLCOLORLISTBOX => {
            SetBkColor(wp as HDC, SIDE_BG);
            brush(SIDE_BG) as LRESULT
        }
        WM_MEASUREITEM => {
            let mi = lp as *mut MEASUREITEMSTRUCT;
            (*mi).itemHeight = s(40) as u32;
            1
        }
        WM_DRAWITEM => {
            let di = &*(lp as *const DRAWITEMSTRUCT);
            if di.CtlID as i32 == ID_NAV && di.itemID != u32::MAX {
                let dc = di.hDC;
                let r = di.rcItem;
                fill(dc, r, SIDE_BG);
                let sel = di.itemState & ODS_SELECTED != 0;
                if sel {
                    round_fill(dc, RECT { left: r.left + s(2), top: r.top + s(3), right: r.right - s(2), bottom: r.bottom - s(3) }, s(10), PAGE_BG);
                    round_fill(dc, RECT { left: r.left + s(4), top: r.top + s(12), right: r.left + s(8), bottom: r.bottom - s(12) }, s(4), ACCENT);
                }
                let label_ = t(PAGES[di.itemID as usize % PAGES.len()]);
                text(dc, label_, RECT { left: r.left + s(20), top: r.top, right: r.right - s(6), bottom: r.bottom },
                     font(14, if sel { 600 } else { 400 }), TEXT, LEFT);
            }
            1
        }
        WM_COMMAND => {
            let id = loword(wp) as i32;
            let code = hiword(wp) as u32;
            match id {
                ID_NAV if code == LBN_SELCHANGE => {
                    let sel = SendMessageW(item(ID_NAV), LB_GETCURSEL, 0, 0).max(0) as usize;
                    show_page(sel);
                }
                1 /* IDOK, Enter */ if GetFocus() == item(ID_CITY) => find(0),
                1 if GetFocus() == item(ID_CITY2) => find(1),
                ID_SAVE | 1 /* IDOK, Enter */ => save(),
                ID_CLOSE | 2 /* IDCANCEL, Esc */ => discard(),
                ID_BROWSE => {
                    if let Some(p) = browse(&txt(ID_FOLDER)) {
                        set_text(item(ID_FOLDER), &p);
                    }
                }
                ID_LOCAL_BROWSE => {
                    if let Some(p) = browse(&txt(ID_LOCAL)) {
                        set_text(item(ID_LOCAL), &p);
                    }
                }
                ID_OPENF => crate::open_folder(&crate::expand_folder(&txt(ID_FOLDER))),
                ID_FIND => find(0),
                ID_FIND2 => find(1),
                ID_CHECK => {
                    // the address typed in the box is used at once (saved with Save)
                    on_change();
                    UPD_MSG.with(|u| *u.borrow_mut() = String::new());
                    set_text(item(ID_UPD_MSG), t("loading"));
                    crate::check_update(true);
                }
                // the language list rebuilds the whole window, so wait until its drop-down is closed
                ID_LANG if code == CBN_SELCHANGE || code == CBN_CLOSEUP => {
                    let dropped = SendMessageW(item(ID_LANG), CB_GETDROPPEDSTATE, 0, 0) != 0;
                    let chosen = Lang::ALL[cursel(ID_LANG).min(3)];
                    if !dropped && chosen != cfg().lang {
                        on_change();
                        PostMessageW(h, WM_REBUILD, 1, 0);
                    }
                }
                _ if code == BN_CLICKED || code == CBN_SELCHANGE || code == EN_CHANGE => on_change(),
                _ => {}
            }
            0
        }
        WM_HSCROLL => {
            on_change();
            0
        }
        WM_REBUILD => {
            build();
            if wp == 1 {
                SetFocus(item(ID_LANG));
            }
            0
        }
        WM_CLOSE => {
            discard();
            0
        }
        WM_DESTROY => {
            CTLS.with(|c| c.borrow_mut().clear());
            OTHERS.with(|c| c.borrow_mut().clear());
            WND.with(|c| c.set(null_mut()));
            0
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}
