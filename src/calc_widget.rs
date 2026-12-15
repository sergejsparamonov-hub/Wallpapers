//! Small calculator on the desktop, like the Windows "Standard" calculator: a fully painted window
//! with 4×6 buttons, keyboard input, copy / paste. Only the last result is saved ([Calculator] LastResult).

use crate::calc_model::{Calc, Key};
use crate::i18n::{lang, t, Lang};
use crate::ui::*;
use crate::config::Settings;
use crate::widgets::{alpha_of, grip_cursor, grip_hittest, in_grip, keep_bottom, paint_grip, resize_begin, resize_end,
                     resize_factor, resize_tick, theme, wheel_size, TIMER_RESIZE};
use crate::{cfg, commit, menu};
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CLASS: &str = "WallpapersCalc";
const TIMER_MSG: usize = 7;
const TIMER_FLASH: usize = 8;
const CF_UNICODETEXT: u32 = 13;
const WM_MOUSELEAVE: u32 = 0x02A3;

thread_local! {
    static HW: Cell<HWND> = const { Cell::new(null_mut()) };
    static MODEL: RefCell<Calc> = RefCell::new(Calc::default());
    static HOVER: Cell<i32> = const { Cell::new(-1) };
    static DOWN: Cell<i32> = const { Cell::new(-1) };
    static FLASH: Cell<i32> = const { Cell::new(-1) };
    static MSG: RefCell<Option<String>> = const { RefCell::new(None) };
    static TRACKING: Cell<bool> = const { Cell::new(false) };
    /// true while the window is active (then it may be above other windows)
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
    /// size factor while the corner is dragged
    static LIVE_K: Cell<Option<f32>> = const { Cell::new(None) };
}

/// Buttons, row by row (label, key, style: 0 = function, 1 = digit, 2 = equals).
const BUTTONS: [(&str, Key, u8); 24] = [
    ("%", Key::Percent, 0), ("CE", Key::ClearEntry, 0), ("C", Key::Clear, 0), ("\u{2190}", Key::Back, 0),
    ("1/x", Key::Inverse, 0), ("x²", Key::Square, 0), ("\u{221A}x", Key::Sqrt, 0), ("÷", Key::Op('/'), 0),
    ("7", Key::Digit(7), 1), ("8", Key::Digit(8), 1), ("9", Key::Digit(9), 1), ("×", Key::Op('*'), 0),
    ("4", Key::Digit(4), 1), ("5", Key::Digit(5), 1), ("6", Key::Digit(6), 1), ("\u{2212}", Key::Op('-'), 0),
    ("1", Key::Digit(1), 1), ("2", Key::Digit(2), 1), ("3", Key::Digit(3), 1), ("+", Key::Op('+'), 0),
    ("±", Key::Negate, 1), ("0", Key::Digit(0), 1), (".", Key::Dot, 1), ("=", Key::Equals, 2),
];

pub fn hwnd() -> HWND {
    HW.with(|h| h.get())
}

/// Size factor of the calculator (while the user drags its corner: the live value).
pub fn calc_k(c: &Settings) -> f32 {
    LIVE_K.with(|l| l.get()).unwrap_or(c.calc_size as f32 / 100.0)
}

/// Window size in real pixels (DPI and the size setting).
pub fn size(c: &Settings) -> (i32, i32) {
    let _g = widget_scale(calc_k(c));
    dims()
}

/// Window size under the current widget scale.
fn dims() -> (i32, i32) {
    (s(264), s(392))
}

/// Decimal separator of the UI language.
fn sep() -> char {
    if lang() == Lang::En { '.' } else { ',' }
}

fn local(s_: &str) -> String {
    let sp = sep();
    s_.chars().map(|c| if c == '.' { sp } else if c == '-' { '\u{2212}' } else { c }).collect()
}

// ---------------------------------------------------------------- layout

const TITLE_H: i32 = 34;
const TOP: i32 = 116;

fn button_rect(i: usize, w_: i32, h_: i32) -> RECT {
    let pad = s(8);
    let gap = s(3);
    let top = s(TOP);
    let bw = (w_ - 2 * pad - 3 * gap) / 4;
    let bh = (h_ - top - pad - 5 * gap) / 6;
    let (r, c) = ((i / 4) as i32, (i % 4) as i32);
    rect(pad + c * (bw + gap), top + r * (bh + gap), bw, bh)
}

fn value_rect(w_: i32) -> RECT {
    rect(s(12), s(56), w_ - s(24), s(56))
}

fn hit(x: i32, y: i32) -> i32 {
    let (w_, h_) = dims();
    for i in 0..BUTTONS.len() {
        let r = button_rect(i, w_, h_);
        if x >= r.left && x < r.right && y >= r.top && y < r.bottom {
            return i as i32;
        }
    }
    -1
}

fn in_value(x: i32, y: i32) -> bool {
    let r = value_rect(dims().0);
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

// ---------------------------------------------------------------- painting

unsafe fn paint(dc: HDC, w_: i32, h_: i32) {
    let c = cfg();
    let th = theme(&c);
    fill(dc, rect(0, 0, w_, h_), th.bg);
    // title row
    // (fonts have a minimum size, so on a small calculator the hotkey is left out when it does not fit)
    let title_w = text_width(dc, t("calc_title"), font(13, 600));
    text(dc, t("calc_title"), rect(s(14), s(9), w_ - s(28), s(20)), font(13, 600), th.sub, LEFT);
    let hk = c.hotkeys[1];
    let hk_label = hk.label();
    if hk.on && s(14) + title_w + s(12) + text_width(dc, &hk_label, font(11, 400)) <= w_ - s(14) {
        text(dc, &hk_label, rect(w_ - s(134), s(10), s(120), s(20)), font(11, 400), th.sub, RIGHT);
    }
    // expression + value
    let (expr, value, error) = MODEL.with(|m| {
        let m = m.borrow();
        (local(&m.expr).replace('\u{2212}', "\u{2212}"), local(m.display()), m.error)
    });
    let msg = MSG.with(|m| m.borrow().clone());
    let sub_line = msg.unwrap_or(expr);
    text(dc, &sub_line, rect(s(12), s(36), w_ - s(24), s(20)), font(13, 400), th.sub, RIGHT);
    let vr = value_rect(w_);
    if error {
        text(dc, t("calc_error"), vr, font(28, 600), th.text, RIGHT);
    } else {
        let mut px = 40;
        while px > 16 && text_width(dc, &value, font(px, 600)) > vr.right - vr.left {
            px -= 2;
        }
        let f = font(px, 600);
        let top = vr.top + (s(56) - s(px) * 5 / 4).max(0) / 2;
        text(dc, &value, RECT { top, ..vr }, f, th.text, RIGHT);
    }
    crate::widgets::paint_flag(dc, w_, h_, &th);
    // buttons
    let hover = HOVER.with(|x| x.get());
    let down = DOWN.with(|x| x.get()).max(FLASH.with(|x| x.get()));
    for (i, (label, _, style)) in BUTTONS.iter().enumerate() {
        let r = button_rect(i, w_, h_);
        let i = i as i32;
        let base = match style {
            2 => th.accent,
            1 => th.key_num,
            _ => th.key,
        };
        let col = if i == down {
            mix(base, th.bg, 0.35)
        } else if i == hover {
            if *style == 2 { mix(th.accent, rgb(255, 255, 255), 0.15) } else { th.key_hover }
        } else {
            base
        };
        round_fill(dc, r, s(6), col);
        let label = if *label == "." { sep().to_string() } else { label.to_string() };
        let fg = if *style == 2 { th.on_accent } else { th.text };
        let f = if *style == 1 { font(18, 600) } else { font(16, 400) };
        let ty = r.top + ((r.bottom - r.top) - s(if *style == 1 { 24 } else { 22 })) / 2;
        text(dc, &label, RECT { top: ty, ..r }, f, fg, CENTER);
    }
}

// ---------------------------------------------------------------- actions

unsafe fn redraw() {
    InvalidateRect(hwnd(), null(), 0);
}

unsafe fn press(k: Key) {
    let saved = MODEL.with(|m| {
        let mut m = m.borrow_mut();
        m.press(k);
        m.result.clone()
    });
    MSG.with(|m| *m.borrow_mut() = None);
    if let Some(r) = saved {
        commit(|c| c.calc_last = r.clone());
    }
    redraw();
}

unsafe fn flash(i: usize) {
    FLASH.with(|f| f.set(i as i32));
    SetTimer(hwnd(), TIMER_FLASH, 110, None);
}

unsafe fn show_msg(s_: String) {
    MSG.with(|m| *m.borrow_mut() = Some(s_));
    SetTimer(hwnd(), TIMER_MSG, 1500, None);
    redraw();
}

unsafe fn copy_value() {
    let v = MODEL.with(|m| local(m.borrow().display())).replace('\u{2212}', "-");
    let h = hwnd();
    if OpenClipboard(h) == 0 {
        return;
    }
    EmptyClipboard();
    let wide = w(&v);
    let hmem = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
    if !hmem.is_null() {
        let p = GlobalLock(hmem) as *mut u16;
        std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
        GlobalUnlock(hmem);
        SetClipboardData(CF_UNICODETEXT, hmem as HANDLE);
    }
    CloseClipboard();
    show_msg(format!("{}: {v}", t("calc_copied")));
}

unsafe fn paste() {
    let h = hwnd();
    if OpenClipboard(h) == 0 {
        return;
    }
    let mut s_ = String::new();
    let data = GetClipboardData(CF_UNICODETEXT);
    if !data.is_null() {
        let p = GlobalLock(data as _) as *const u16;
        if !p.is_null() {
            let mut n = 0;
            while *p.add(n) != 0 && n < 4096 {
                n += 1;
            }
            s_ = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            GlobalUnlock(data as _);
        }
    }
    CloseClipboard();
    let s_ = s_.trim().replace(['\u{2212}'], "-").replace('×', "*").replace('÷', "/");
    if s_.is_empty() {
        return;
    }
    let saved = MODEL.with(|m| {
        let mut m = m.borrow_mut();
        m.paste(&s_);
        m.result.clone()
    });
    if let Some(r) = saved {
        commit(|c| c.calc_last = r.clone());
    }
    redraw();
}

// ---------------------------------------------------------------- window

pub unsafe fn create() {
    register_class(CLASS, Some(proc_), null_mut());
    let cn = w(CLASS);
    let title = w("Calculator");
    let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW, cn.as_ptr(), title.as_ptr(), WS_POPUP, 0, 0, 10, 10,
                            null_mut(), null_mut(), hinstance(), null());
    HW.with(|x| x.set(h));
    MODEL.with(|m| *m.borrow_mut() = Calc::new(&cfg().calc_last));
    apply();
}

/// Applies the current settings (place, transparency, visibility).
pub unsafe fn apply() {
    let c = cfg();
    let h = hwnd();
    if h.is_null() {
        return;
    }
    let (_, r, _) = crate::wallpaper::widget_rects(&c);
    let radius = {
        let _g = widget_scale(calc_k(&c));
        s(20)
    };
    SetWindowPos(h, HWND_BOTTOM, r.x, r.y, r.w, r.h, SWP_NOACTIVATE);
    SetWindowRgn(h, CreateRoundRectRgn(0, 0, r.w + 1, r.h + 1, radius, radius), 1);
    SetLayeredWindowAttributes(h, 0, alpha_of(c.calc_transp), LWA_ALPHA);
    if c.calc_on {
        if IsWindowVisible(h) == 0 {
            ShowWindow(h, SW_SHOWNOACTIVATE);
        }
    } else {
        ShowWindow(h, SW_HIDE);
    }
    redraw();
}

/// Hotkey: show and focus the calculator; when it already has the focus, hide it.
pub unsafe fn hotkey() {
    let h = hwnd();
    if !cfg().calc_on {
        commit(|c| c.calc_on = true);
        apply();
    } else if GetForegroundWindow() == h {
        commit(|c| c.calc_on = false);
        apply();
        return;
    }
    ShowWindow(h, SW_SHOW);
    ACTIVE.with(|a| a.set(true));
    SetWindowPos(h, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
    SetForegroundWindow(h);
}

fn point(lp: LPARAM) -> (i32, i32) {
    ((lp & 0xffff) as i16 as i32, ((lp >> 16) & 0xffff) as i16 as i32)
}

/// Size while the corner is dragged (not saved yet).
unsafe fn live_size(k: f32) {
    if LIVE_K.with(|l| l.replace(Some(k))) != Some(k) {
        apply();
    }
}

/// New size from the mouse (corner or Ctrl + wheel): save it and show it everywhere.
unsafe fn set_size(pct: u32) {
    LIVE_K.with(|l| l.set(None));
    commit(|c| c.calc_size = pct);
    apply();
    crate::widget_moved();
}

unsafe extern "system" fn proc_(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // layout messages work under the widget size (not the others: moving the window and the menu run
    // message loops, and other windows must not get the widget size)
    let _g = matches!(msg, WM_NCHITTEST | WM_PAINT | WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP)
        .then(|| widget_scale(calc_k(&cfg())));
    match msg {
        WM_NCHITTEST => {
            if grip_hittest(h, lp) {
                return HTCLIENT as LRESULT;
            }
            let (sx, sy) = point(lp);
            let mut p = POINT { x: sx, y: sy };
            ScreenToClient(h, &mut p);
            if p.y < s(TITLE_H) || (hit(p.x, p.y) < 0 && !in_value(p.x, p.y)) {
                HTCAPTION as LRESULT
            } else {
                HTCLIENT as LRESULT
            }
        }
        WM_SETCURSOR if grip_cursor(h) => 1,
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
            if !ACTIVE.with(|a| a.get()) {
                keep_bottom(lp);
            }
            0
        }
        WM_ACTIVATE => {
            let on = (wp & 0xffff) != 0;
            ACTIVE.with(|a| a.set(on));
            if !on {
                SetWindowPos(h, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            DefWindowProcW(h, msg, wp, lp)
        }
        WM_MOUSEACTIVATE => {
            ACTIVE.with(|a| a.set(true));
            MA_ACTIVATE as LRESULT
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
            SetFocus(h);
            if in_grip(h, x, y) {
                resize_begin(h, calc_k(&cfg()), (s0(264), s0(392)));
                return 0;
            }
            if in_value(x, y) {
                copy_value();
                return 0;
            }
            let i = hit(x, y);
            if i >= 0 {
                DOWN.with(|d| d.set(i));
                SetCapture(h);
                redraw();
            }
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
        WM_MOUSEWHEEL => match wheel_size(wp, cfg().calc_size) {
            Some(pct) => {
                set_size(pct);
                0
            }
            None => DefWindowProcW(h, msg, wp, lp),
        },
        WM_LBUTTONUP => {
            let d = DOWN.with(|d| d.replace(-1));
            ReleaseCapture();
            let (x, y) = point(lp);
            if d >= 0 && hit(x, y) == d {
                press(BUTTONS[d as usize].1);
            } else {
                redraw();
            }
            0
        }
        WM_CHAR => {
            let ch = char::from_u32(wp as u32).unwrap_or('\0');
            match ch {
                '\u{3}' => copy_value(),
                '\u{16}' => paste(),
                _ => {
                    if let Some(k) = Calc::key_for_char(ch) {
                        if let Some(i) = BUTTONS.iter().position(|b| b.1 == k) {
                            flash(i);
                        }
                        press(k);
                    }
                }
            }
            0
        }
        WM_KEYDOWN => {
            match wp as u16 {
                VK_DELETE => press(Key::ClearEntry),
                VK_F9 => press(Key::Negate),
                _ => {}
            }
            DefWindowProcW(h, msg, wp, lp)
        }
        WM_TIMER => {
            KillTimer(h, wp);
            if wp == TIMER_MSG {
                MSG.with(|m| *m.borrow_mut() = None);
            } else {
                FLASH.with(|f| f.set(-1));
            }
            redraw();
            0
        }
        WM_EXITSIZEMOVE => {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(h, &mut r);
            commit(|c| c.calc_pos = (r.left, r.top));
            crate::widget_moved();
            0
        }
        WM_NCRBUTTONUP | WM_RBUTTONUP => {
            menu::widget_menu(h, 1);
            0
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}
