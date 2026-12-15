//! News on the desktop: the newest headlines (text only) of the chosen countries in the chosen language.
//! A click on a headline opens the page in the browser. The window can be moved, resized and hidden like the others.

use crate::config::Settings;
use crate::i18n::t;
use crate::news::{self, Item};
use crate::ui::*;
use crate::widgets::{alpha_of, grip_cursor, grip_hittest, in_grip, keep_bottom, paint_flag, paint_grip, resize_begin,
                     resize_end, resize_factor, resize_tick, theme, wheel_size, TIMER_RESIZE};
use crate::{cfg, commit, menu};
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CLASS: &str = "WallpapersNews";
const WM_MOUSELEAVE: u32 = 0x02A3;
const TITLE_H: i32 = 34;
const BASE: (i32, i32) = (460, 330);

thread_local! {
    static HW: Cell<HWND> = const { Cell::new(null_mut()) };
    static ITEMS: RefCell<Vec<Item>> = const { RefCell::new(Vec::new()) };
    static HOVER: Cell<i32> = const { Cell::new(-1) };
    static DOWN: Cell<i32> = const { Cell::new(-1) };
    static TRACKING: Cell<bool> = const { Cell::new(false) };
    static LIVE_K: Cell<Option<f32>> = const { Cell::new(None) };
}

pub fn hwnd() -> HWND {
    HW.with(|h| h.get())
}

pub fn news_k(c: &Settings) -> f32 {
    LIVE_K.with(|l| l.get()).unwrap_or(c.news_size as f32 / 100.0)
}

/// Window size in real pixels (DPI and the size setting).
pub fn size(c: &Settings) -> (i32, i32) {
    let _g = widget_scale(news_k(c));
    (s(BASE.0), s(BASE.1))
}

/// New headlines from the worker.
pub fn set_items(v: Vec<Item>) {
    ITEMS.with(|i| *i.borrow_mut() = v);
    unsafe {
        redraw();
    }
}

unsafe fn redraw() {
    let h = hwnd();
    if !h.is_null() {
        InvalidateRect(h, null(), 0);
    }
}

fn row_rect(i: usize, w_: i32, h_: i32) -> RECT {
    let pad = s(8);
    let top = s(TITLE_H);
    let rh = (h_ - top - pad) / news::COUNT as i32;
    rect(pad, top + i as i32 * rh, w_ - 2 * pad, rh)
}

fn hit(x: i32, y: i32) -> i32 {
    let (w_, h_) = (s(BASE.0), s(BASE.1));
    let n = ITEMS.with(|i| i.borrow().len());
    for i in 0..n.min(news::COUNT) {
        let r = row_rect(i, w_, h_);
        if x >= r.left && x < r.right && y >= r.top && y < r.bottom {
            return i as i32;
        }
    }
    -1
}

fn age_text(it: &Item) -> String {
    match news::age(crate::util::now(), it.time) {
        Some((n, key)) => format!("{n} {}", t(key)),
        None => String::new(),
    }
}

unsafe fn paint(dc: HDC, w_: i32, h_: i32) {
    let c = cfg();
    let th = theme(&c);
    fill(dc, rect(0, 0, w_, h_), th.bg);
    // title: "News" and the countries
    let codes: Vec<&str> = crate::config::NEWS_COUNTRIES
        .iter()
        .enumerate()
        .filter(|(i, _)| c.news_countries >> i & 1 == 1)
        .map(|(_, (code, _))| *code)
        .collect();
    let title = format!("{}  \u{00B7}  {}", t("news_title"), codes.join(" "));
    text(dc, &title, rect(s(14), s(9), w_ - s(28), s(20)), font(13, 600), th.sub, LEFT);
    let items = ITEMS.with(|i| i.borrow().clone());
    if items.is_empty() {
        text(dc, t("news_loading"), rect(s(12), s(TITLE_H), w_ - s(24), h_ - s(TITLE_H) - s(8)), font(13, 400), th.sub, CENTER);
    }
    let hover = HOVER.with(|x| x.get());
    for (i, it) in items.iter().take(news::COUNT).enumerate() {
        let r = row_rect(i, w_, h_);
        if i as i32 == hover {
            round_fill(dc, r, s(6), th.key_hover);
        } else if i > 0 {
            fill(dc, rect(r.left + s(6), r.top, r.right - r.left - s(12), 1), th.line);
        }
        let inner = rect(r.left + s(8), r.top + s(3), r.right - r.left - s(16), r.bottom - r.top - s(6));
        let meta_h = s(14);
        let head = RECT { bottom: inner.bottom - meta_h, ..inner };
        text_wrap(dc, &it.title, head, font(13, 400), th.text);
        let age = age_text(it);
        let meta = if age.is_empty() { it.source.clone() } else { format!("{}  \u{00B7}  {age}", it.source) };
        text(dc, &meta, RECT { top: inner.bottom - meta_h, ..inner }, font(10, 400), th.accent, LEFT);
    }
    paint_flag(dc, w_, h_, &th);
}

// ---------------------------------------------------------------- window

pub unsafe fn create() {
    register_class(CLASS, Some(proc_), null_mut());
    let cn = w(CLASS);
    let title = w("News");
    let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, cn.as_ptr(), title.as_ptr(), WS_POPUP, 0, 0, 10, 10,
                            null_mut(), null_mut(), hinstance(), null());
    HW.with(|x| x.set(h));
    apply();
}

/// Applies the current settings (place, transparency, visibility).
pub unsafe fn apply() {
    let c = cfg();
    let h = hwnd();
    if h.is_null() {
        return;
    }
    let (_, _, r) = crate::wallpaper::widget_rects(&c);
    let radius = {
        let _g = widget_scale(news_k(&c));
        s(20)
    };
    SetWindowPos(h, HWND_BOTTOM, r.x, r.y, r.w, r.h, SWP_NOACTIVATE);
    SetWindowRgn(h, CreateRoundRectRgn(0, 0, r.w + 1, r.h + 1, radius, radius), 1);
    SetLayeredWindowAttributes(h, 0, alpha_of(c.news_transp), LWA_ALPHA);
    ShowWindow(h, if c.news_on { SW_SHOWNOACTIVATE } else { SW_HIDE });
    redraw();
}

fn point(lp: LPARAM) -> (i32, i32) {
    ((lp & 0xffff) as i16 as i32, ((lp >> 16) & 0xffff) as i16 as i32)
}

unsafe fn live_size(k: f32) {
    if LIVE_K.with(|l| l.replace(Some(k))) != Some(k) {
        apply();
    }
}

unsafe fn set_size(pct: u32) {
    LIVE_K.with(|l| l.set(None));
    commit(|c| c.news_size = pct);
    apply();
    crate::widget_moved();
}

/// Opens the page of a headline in the default browser (only http / https addresses).
unsafe fn open_item(i: i32) {
    let link = ITEMS.with(|v| v.borrow().get(i as usize).map(|it| it.link.clone()));
    if let Some(l) = link.filter(|l| news::safe_link(l)) {
        let op = w("open");
        let f = w(&l);
        ShellExecuteW(null_mut(), op.as_ptr(), f.as_ptr(), null(), null(), SW_SHOWNORMAL);
    }
}

unsafe extern "system" fn proc_(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let _g = matches!(msg, WM_NCHITTEST | WM_PAINT | WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_SETCURSOR)
        .then(|| widget_scale(news_k(&cfg())));
    match msg {
        WM_NCHITTEST => {
            if grip_hittest(h, lp) {
                return HTCLIENT as LRESULT;
            }
            let (sx, sy) = point(lp);
            let mut p = POINT { x: sx, y: sy };
            ScreenToClient(h, &mut p);
            if hit(p.x, p.y) >= 0 { HTCLIENT as LRESULT } else { HTCAPTION as LRESULT }
        }
        WM_SETCURSOR => {
            if grip_cursor(h) {
                return 1;
            }
            let mut p: POINT = std::mem::zeroed();
            GetCursorPos(&mut p);
            ScreenToClient(h, &mut p);
            if hit(p.x, p.y) >= 0 {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                return 1;
            }
            DefWindowProcW(h, msg, wp, lp)
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(h, &mut r);
            let buf = Buffer::new(dc, r.right, r.bottom);
            paint(buf.dc, r.right, r.bottom);
            paint_grip(buf.dc, r.right, r.bottom, theme(&cfg()).line);
            buf.blit(dc, 0, 0);
            EndPaint(h, &ps);
            0
        }
        WM_WINDOWPOSCHANGING => {
            keep_bottom(lp);
            0
        }
        WM_MOUSEMOVE => {
            if let Some(k) = resize_factor(h) {
                live_size(k);
                return 0;
            }
            let (x, y) = point(lp);
            let i = hit(x, y);
            if HOVER.with(|v| v.replace(i)) != i {
                redraw();
            }
            if !TRACKING.with(|t_| t_.replace(true)) {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
            }
            0
        }
        WM_MOUSELEAVE => {
            TRACKING.with(|t_| t_.set(false));
            HOVER.with(|v| v.set(-1));
            redraw();
            0
        }
        WM_LBUTTONDOWN => {
            let (x, y) = point(lp);
            if in_grip(h, x, y) {
                resize_begin(h, news_k(&cfg()), (s0(BASE.0), s0(BASE.1)));
                return 0;
            }
            DOWN.with(|d| d.set(hit(x, y)));
            0
        }
        WM_TIMER if wp == TIMER_RESIZE => {
            match resize_tick(h) {
                Some((k, false)) => live_size(k),
                Some((k, true)) => set_size((k * 100.0).round() as u32),
                None => {}
            }
            0
        }
        WM_LBUTTONUP if resize_factor(h).is_some() => {
            if let Some(k) = resize_end(h) {
                set_size((k * 100.0).round() as u32);
            }
            0
        }
        WM_LBUTTONUP => {
            let d = DOWN.with(|d| d.replace(-1));
            let (x, y) = point(lp);
            if d >= 0 && hit(x, y) == d {
                open_item(d);
            }
            0
        }
        WM_MOUSEWHEEL => match wheel_size(wp, cfg().news_size) {
            Some(pct) => {
                set_size(pct);
                0
            }
            None => DefWindowProcW(h, msg, wp, lp),
        },
        WM_EXITSIZEMOVE => {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(h, &mut r);
            commit(|c| c.news_pos = (r.left, r.top));
            crate::widget_moved();
            0
        }
        WM_NCRBUTTONUP | WM_RBUTTONUP => {
            menu::widget_menu(h, 2);
            0
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}
