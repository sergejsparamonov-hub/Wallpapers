//! Tray / desktop right-click menu and the small widget menu.

use crate::i18n::t;
use crate::ui::w;
use crate::{cfg, is_liked, is_paused, main_hwnd};
use std::ptr::null;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const CMD_NEXT: u32 = 100;
pub const CMD_PREV: u32 = 101;
pub const CMD_LIKE: u32 = 102;
pub const CMD_DISLIKE: u32 = 103;
pub const CMD_PAUSE: u32 = 104;
pub const CMD_ABOUT_PIC: u32 = 105;
pub const CMD_OPEN_FOLDER: u32 = 106;
pub const CMD_SHOW_WEATHER: u32 = 107;
pub const CMD_SHOW_CALC: u32 = 108;
pub const CMD_CHECK_UPDATE: u32 = 109;
pub const CMD_SETTINGS: u32 = 110;
pub const CMD_EXIT: u32 = 111;
pub const CMD_PREVIEW: u32 = 112;
pub const CMD_SHOW_NEWS: u32 = 113;

/// Runs a command later from the main window (safe to call from any window procedure).
pub fn post(cmd: u32) {
    unsafe {
        PostMessageW(main_hwnd(), WM_COMMAND, cmd as usize, 0);
    }
}

unsafe fn item(m: HMENU, id: u32, label: &str, checked: bool) {
    let s = w(label);
    AppendMenuW(m, MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED }, id as usize, s.as_ptr());
}

unsafe fn sep(m: HMENU) {
    AppendMenuW(m, MF_SEPARATOR, 0, null());
}

fn with_key(label: &str, hk: usize) -> String {
    let h = cfg().hotkeys[hk];
    if h.on { format!("{label}\t{}", h.label()) } else { label.to_string() }
}

unsafe fn run(owner: HWND, m: HMENU) {
    let mut p = POINT { x: 0, y: 0 };
    GetCursorPos(&mut p);
    SetForegroundWindow(owner);
    let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, owner, null());
    PostMessageW(owner, WM_NULL, 0, 0);
    DestroyMenu(m);
    if cmd > 0 {
        post(cmd as u32);
    }
}

/// Full menu (tray icon and right-click on the preview window).
pub unsafe fn main_menu(owner: HWND) {
    let c = cfg();
    let m = CreatePopupMenu();
    item(m, CMD_NEXT, &with_key(t("menu_next"), 0), false);
    item(m, CMD_PREV, t("menu_prev"), false);
    sep(m);
    item(m, CMD_LIKE, &with_key(t("menu_like"), 3), is_liked());
    item(m, CMD_DISLIKE, t("menu_dislike"), false);
    item(m, CMD_PAUSE, t("menu_pause"), is_paused());
    item(m, CMD_ABOUT_PIC, t("menu_about_pic"), false);
    item(m, CMD_OPEN_FOLDER, t("menu_open_folder"), false);
    item(m, CMD_PREVIEW, t("menu_preview"), false);
    sep(m);
    item(m, CMD_SHOW_WEATHER, &with_key(t("menu_show_weather"), 2), c.weather_on);
    item(m, CMD_SHOW_CALC, &with_key(t("menu_show_calc"), 1), c.calc_on);
    item(m, CMD_SHOW_NEWS, t("menu_show_news"), c.news_on);
    sep(m);
    item(m, CMD_CHECK_UPDATE, t("menu_check_update"), false);
    item(m, CMD_SETTINGS, t("menu_settings"), false);
    sep(m);
    item(m, CMD_EXIT, t("menu_exit"), false);
    SetMenuDefaultItem(m, CMD_SETTINGS, 0);
    run(owner, m);
}

/// Small menu on a widget: Hide + Settings.
/// `kind`: 0 weather, 1 calculator, 2 news.
pub unsafe fn widget_menu(owner: HWND, kind: u8) {
    let m = CreatePopupMenu();
    let cmd = match kind {
        0 => CMD_SHOW_WEATHER,
        1 => CMD_SHOW_CALC,
        _ => CMD_SHOW_NEWS,
    };
    item(m, cmd, t("menu_hide"), false);
    sep(m);
    item(m, CMD_SETTINGS, t("menu_settings"), false);
    run(owner, m);
}
