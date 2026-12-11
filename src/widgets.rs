//! Weather widget on the desktop (painted, Android-like layout). The same painting code is used
//! for "weather drawn on the wallpaper". The widget is a layered tool window kept at the bottom of
//! the window stack, so it sits on the desktop under other windows.

use crate::config::Settings;
use crate::i18n::{t, weekday};
use crate::ui::*;
use crate::weather::{self, Sky, Weather};
use crate::{cfg, commit, menu};
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, ReleaseCapture, SetCapture, VK_LBUTTON, VK_RBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WEATHER_CLASS: &str = "WallpapersWeather";

thread_local! {
    pub static WEATHER: Cell<HWND> = const { Cell::new(null_mut()) };
    /// size factor while the corner is dragged
    static LIVE_K: Cell<Option<f32>> = const { Cell::new(None) };
    /// resize in progress: (window, cursor at start, size factor at start, size at factor 1)
    static RESIZE: Cell<Option<(HWND, POINT, f32, (i32, i32))>> = const { Cell::new(None) };
    static DATA: RefCell<Option<Weather>> = const { RefCell::new(None) };
}

pub fn weather_hwnd() -> HWND {
    WEATHER.with(|c| c.get())
}

pub fn set_data(w_: Option<Weather>) {
    DATA.with(|d| *d.borrow_mut() = w_);
    unsafe {
        InvalidateRect(weather_hwnd(), null(), 0);
    }
}

pub fn data() -> Option<Weather> {
    DATA.with(|d| d.borrow().clone())
}

// ---------------------------------------------------------------- theme

pub struct Theme {
    pub bg: COLORREF,
    pub text: COLORREF,
    pub sub: COLORREF,
    pub line: COLORREF,
    pub accent: COLORREF,
    pub cloud: COLORREF,
    pub key: COLORREF,
    pub key_num: COLORREF,
    pub key_hover: COLORREF,
}

pub fn theme(c: &Settings) -> Theme {
    if c.dark {
        Theme {
            bg: rgb(24, 30, 44), text: rgb(245, 247, 252), sub: rgb(160, 172, 194), line: rgb(56, 66, 88),
            accent: rgb(120, 190, 255), cloud: rgb(205, 214, 230),
            key: rgb(38, 46, 64), key_num: rgb(52, 62, 84), key_hover: rgb(66, 78, 104),
        }
    } else {
        Theme {
            bg: rgb(243, 245, 249), text: rgb(22, 26, 36), sub: rgb(96, 106, 122), line: rgb(222, 226, 234),
            accent: rgb(0, 95, 184), cloud: rgb(150, 162, 182),
            key: rgb(232, 235, 241), key_num: rgb(255, 255, 255), key_hover: rgb(220, 225, 234),
        }
    }
}

pub fn alpha_of(transp: u32) -> u8 {
    ((100 - transp.min(80)) * 255 / 100) as u8
}

/// Keeps a widget window at the bottom of the window stack (call from WM_WINDOWPOSCHANGING).
pub unsafe fn keep_bottom(lp: LPARAM) {
    let wp = &mut *(lp as *mut WINDOWPOS);
    wp.hwndInsertAfter = HWND_BOTTOM;
    wp.flags &= !SWP_NOZORDER;
}

fn sky_name(k: Sky) -> &'static str {
    t(weather::sky_key(k))
}

fn deg(c: &Settings, celsius: f64) -> String {
    let v = if c.fahrenheit { celsius * 9.0 / 5.0 + 32.0 } else { celsius };
    let v = v.round() as i32;
    if v < 0 { format!("\u{2212}{}°", -v) } else { format!("{v}°") }
}

// ---------------------------------------------------------------- weather icons

pub unsafe fn cloud(dc: HDC, cx: i32, cy: i32, size: i32, col: COLORREF) {
    let f = |v: f32| (v * size as f32) as i32;
    ellipse(dc, cx - f(0.22), cy + f(0.04), f(0.2), f(0.18), col);
    ellipse(dc, cx + f(0.02), cy - f(0.08), f(0.27), f(0.26), col);
    ellipse(dc, cx + f(0.26), cy + f(0.06), f(0.18), f(0.16), col);
    round_fill(dc, RECT { left: cx - f(0.42), top: cy + f(0.02), right: cx + f(0.44), bottom: cy + f(0.22) }, f(0.2), col);
}

pub unsafe fn sun(dc: HDC, cx: i32, cy: i32, size: i32) {
    let col = rgb(255, 196, 64);
    let r = size as f32;
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::PI / 4.0;
        let (sn, cs) = a.sin_cos();
        line(dc, cx + (cs * r * 0.36) as i32, cy + (sn * r * 0.36) as i32, cx + (cs * r * 0.48) as i32,
             cy + (sn * r * 0.48) as i32, (size / 16).max(2), col);
    }
    ellipse(dc, cx, cy, (r * 0.27) as i32, (r * 0.27) as i32, col);
}

pub unsafe fn icon(dc: HDC, k: Sky, cx: i32, cy: i32, size: i32, th: &Theme) {
    let f = |v: f32| (v * size as f32) as i32;
    match k {
        Sky::Sunny => sun(dc, cx, cy, size),
        Sky::Cloudy => cloud(dc, cx, cy, size, th.cloud),
        Sky::Partly => {
            sun(dc, cx - f(0.16), cy - f(0.14), f(0.8));
            cloud(dc, cx + f(0.08), cy + f(0.08), f(0.78), th.cloud);
        }
        Sky::Fog => {
            cloud(dc, cx, cy - f(0.14), f(0.86), th.cloud);
            for i in 0..3 {
                let y = cy + f(0.16) + i * f(0.1);
                let off = if i == 1 { f(0.06) } else { 0 };
                line(dc, cx - f(0.36) + off, y, cx + f(0.36) - off, y, (size / 16).max(2), th.sub);
            }
        }
        Sky::Rain => {
            cloud(dc, cx, cy - f(0.12), f(0.9), th.cloud);
            for i in 0..3 {
                let x = cx - f(0.2) + i * f(0.2);
                line(dc, x, cy + f(0.18), x - f(0.07), cy + f(0.38), (size / 18).max(2), rgb(90, 160, 240));
            }
        }
        Sky::Snow => {
            cloud(dc, cx, cy - f(0.12), f(0.9), th.cloud);
            for i in 0..3 {
                let x = cx - f(0.2) + i * f(0.2);
                let y = cy + f(0.26) + if i == 1 { f(0.08) } else { 0 };
                ellipse(dc, x, y, f(0.05), f(0.05), rgb(170, 215, 255));
            }
        }
        Sky::Storm => {
            cloud(dc, cx, cy - f(0.14), f(0.9), th.cloud);
            let y = rgb(255, 204, 51);
            polygon(dc, &[(cx + f(0.04), cy + f(0.08)), (cx - f(0.1), cy + f(0.28)), (cx, cy + f(0.28)),
                          (cx - f(0.06), cy + f(0.46)), (cx + f(0.14), cy + f(0.2)), (cx + f(0.03), cy + f(0.2))], y);
        }
        Sky::ClearNight => {
            ellipse(dc, cx, cy, f(0.3), f(0.3), rgb(240, 226, 160));
            ellipse(dc, cx + f(0.14), cy - f(0.1), f(0.26), f(0.26), th.bg);
        }
    }
}

// ---------------------------------------------------------------- weather panel (widget and "drawn on wallpaper")

/// Size of the weather panel in real pixels (DPI and the widget size setting).
pub fn panel_size(c: &Settings) -> (i32, i32) {
    let _g = widget_scale(weather_k(c));
    (s(392), s(214))
}

/// Size factor of the weather widget (while the user drags its corner: the live value).
pub fn weather_k(c: &Settings) -> f32 {
    LIVE_K.with(|l| l.get()).unwrap_or(c.weather_size as f32 / 100.0)
}

/// Paints the weather panel. `wd` = None → "no data yet" (dashes).
pub unsafe fn paint_weather(dc: HDC, w: i32, h: i32, c: &Settings, wd: Option<&Weather>) {
    let th = theme(c);
    fill(dc, rect(0, 0, w, h), th.bg);
    let pad = s(18);
    let rx = w - pad - s(236);
    let place = wd.map(|x| x.place.clone()).filter(|p| !p.is_empty()).unwrap_or_else(|| c.place_name.clone());
    text(dc, &place, rect(rx, s(16), s(236), s(24)), font(18, 600), th.text, RIGHT);
    let Some(wd) = wd else {
        icon(dc, Sky::Cloudy, pad + s(34), s(56), s(74), &th);
        text(dc, "—", rect(pad + s(78), s(14), s(140), s(80)), font(54, 300), th.text, LEFT);
        text(dc, t("w_nodata"), rect(rx, s(40), s(236), s(40)), font(14, 400), th.sub, RIGHT);
        fill(dc, rect(pad, s(110), w - 2 * pad, s(1).max(1)), th.line);
        return;
    };
    let now_sky = weather::sky(wd.code, wd.is_day);
    // top: icon + big temperature, right: place and details
    icon(dc, now_sky, pad + s(34), s(56), s(74), &th);
    text(dc, &deg(c, wd.temp), rect(pad + s(78), s(14), s(140), s(80)), font(54, 300), th.text, LEFT);
    text(dc, sky_name(now_sky), rect(rx, s(40), s(236), s(20)), font(14, 400), th.sub, RIGHT);
    if let Some(d0) = wd.days.first() {
        let hl = format!("\u{2191} {}   \u{2193} {}", deg(c, d0.max), deg(c, d0.min));
        text(dc, &hl, rect(rx, s(60), s(236), s(20)), font(14, 400), th.sub, RIGHT);
    }
    let feels = format!("{} {}", t("w_feels"), deg(c, wd.feels));
    text(dc, &feels, rect(rx, s(80), s(236), s(20)), font(13, 400), th.sub, RIGHT);
    fill(dc, rect(pad, s(110), w - 2 * pad, s(1).max(1)), th.line);
    let top = s(118);
    if c.daynight {
        let half = (w - 2 * pad) / 2;
        let day = wd.days.first().map(|d| (weather::sky(d.code, true), d.max)).unwrap_or((now_sky, wd.temp));
        let parts = [(t("w_today"), day.0, day.1), (t("w_tonight"), weather::sky(wd.night_code, false), wd.night_temp)];
        for (i, (name, k, temp)) in parts.iter().enumerate() {
            let x = pad + i as i32 * half;
            text(dc, name, rect(x, top, half, s(22)), font(14, 600), th.text, CENTER);
            icon(dc, *k, x + half / 2 - s(34), top + s(50), s(46), &th);
            text(dc, &deg(c, *temp), rect(x + half / 2 - s(6), top + s(30), s(80), s(40)), font(26, 400), th.text, LEFT);
            text(dc, sky_name(*k), rect(x, top + s(72), half, s(20)), font(13, 400), th.sub, CENTER);
        }
    } else {
        let n = (c.days.clamp(1, 5) as usize).min(wd.days.len().max(1)) as i32;
        let col_w = (w - 2 * pad) / n;
        for (i, d) in wd.days.iter().take(n as usize).enumerate() {
            let x = pad + i as i32 * col_w;
            let name = if i == 0 {
                t("w_today")
            } else {
                crate::util::weekday_of(&d.date).map(weekday).unwrap_or("")
            };
            text(dc, name, rect(x, top, col_w, s(20)), font(13, 600), th.text, CENTER);
            icon(dc, weather::sky(d.code, true), x + col_w / 2, top + s(42), s(38), &th);
            let temps = format!("{} / {}", deg(c, d.max), deg(c, d.min));
            text(dc, &temps, rect(x, top + s(66), col_w, s(20)), font(13, 400), th.sub, CENTER);
        }
    }
}

// ---------------------------------------------------------------- resizing (shared by both widgets)

pub const MIN_SIZE: u32 = 30;
pub const MAX_SIZE: u32 = 200;

fn client_point(h: HWND, lp: LPARAM) -> POINT {
    let mut p = POINT { x: (lp & 0xffff) as i16 as i32, y: ((lp >> 16) & 0xffff) as i16 as i32 };
    unsafe { ScreenToClient(h, &mut p) };
    p
}

/// Is the client point in the resize grip (bottom-right corner)?
pub unsafe fn in_grip(h: HWND, x: i32, y: i32) -> bool {
    let mut r: RECT = std::mem::zeroed();
    GetClientRect(h, &mut r);
    let g = s0(14);
    x >= r.right - g && y >= r.bottom - g
}

/// WM_NCHITTEST helper: the grip is "client" (we resize ourselves), the rest drags the window.
pub unsafe fn grip_hittest(h: HWND, lp: LPARAM) -> bool {
    let p = client_point(h, lp);
    in_grip(h, p.x, p.y)
}

/// WM_SETCURSOR helper: diagonal arrows over the grip.
pub unsafe fn grip_cursor(h: HWND) -> bool {
    let mut p = POINT { x: 0, y: 0 };
    GetCursorPos(&mut p);
    ScreenToClient(h, &mut p);
    if in_grip(h, p.x, p.y) || RESIZE.with(|r| r.get()).is_some() {
        SetCursor(LoadCursorW(null_mut(), IDC_SIZENWSE));
        return true;
    }
    false
}

/// Small diagonal lines in the corner, so the grip can be found.
pub unsafe fn paint_grip(dc: HDC, w: i32, h: i32, col: COLORREF) {
    let g = s0(4);
    for i in 1..=3 {
        let d = i * g;
        line(dc, w - d - s0(3), h - s0(3), w - s0(3), h - d - s0(3), 1, col);
    }
}

/// Timer that follows the mouse while resizing (the mouse capture alone is not enough: some systems drop it
/// when the window changes size, then the button-up never comes).
pub const TIMER_RESIZE: usize = 77;

/// Starts a resize (mouse button down on the grip). `k` = current size factor, `base` = size at factor 1.
pub unsafe fn resize_begin(h: HWND, k: f32, base: (i32, i32)) {
    let mut p = POINT { x: 0, y: 0 };
    GetCursorPos(&mut p);
    RESIZE.with(|r| r.set(Some((h, p, k, base))));
    SetCapture(h);
    SetTimer(h, TIMER_RESIZE, 30, None);
}

/// What the resize timer found: the new factor and whether the button was released (resize finished).
pub unsafe fn resize_tick(h: HWND) -> Option<(f32, bool)> {
    let Some(k) = resize_factor(h) else {
        KillTimer(h, TIMER_RESIZE);
        return None;
    };
    let btn = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
    if GetAsyncKeyState(btn as i32) < 0 {
        return Some((k, false));
    }
    resize_end(h).map(|k| (k, true))
}

/// New size factor while resizing `h` (None when no resize is going on), in 5 % steps.
pub unsafe fn resize_factor(h: HWND) -> Option<f32> {
    let (rh, p0, k0, (bw, bh)) = RESIZE.with(|r| r.get())?;
    if rh != h {
        return None;
    }
    let mut p = POINT { x: 0, y: 0 };
    GetCursorPos(&mut p);
    // the corner follows the mouse to the right or down (whichever moved more; the widget keeps its shape)
    let (dx, dy) = ((p.x - p0.x) as f32, (p.y - p0.y) as f32 * bw as f32 / bh as f32);
    let d = if dx.abs() >= dy.abs() { dx } else { dy };
    let k = ((bw as f32 * k0 + d) / bw as f32).clamp(MIN_SIZE as f32 / 100.0, MAX_SIZE as f32 / 100.0);
    Some((k * 20.0).round() / 20.0)
}

/// Ends the resize; returns the final factor.
pub unsafe fn resize_end(h: HWND) -> Option<f32> {
    let k = resize_factor(h);
    if k.is_some() {
        RESIZE.with(|r| r.set(None));
        KillTimer(h, TIMER_RESIZE);
        ReleaseCapture();
    }
    k
}

/// Ctrl + mouse wheel: new size in % (None when Ctrl is not held).
pub fn wheel_size(wp: WPARAM, pct: u32) -> Option<u32> {
    if wp & 0x0008 == 0 {
        return None; // MK_CONTROL
    }
    let delta = ((wp >> 16) & 0xffff) as i16;
    let step: i32 = if delta > 0 { 10 } else { -10 };
    Some((pct as i32 + step).clamp(MIN_SIZE as i32, MAX_SIZE as i32) as u32)
}

// ---------------------------------------------------------------- window

pub unsafe fn create() {
    register_class(WEATHER_CLASS, Some(weather_proc), null_mut());
    let wc = w(WEATHER_CLASS);
    let title = w("Weather");
    let hw = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, wc.as_ptr(), title.as_ptr(), WS_POPUP,
                             0, 0, 10, 10, null_mut(), null_mut(), hinstance(), null());
    WEATHER.with(|c| c.set(hw));
    apply();
}

/// Applies the current settings (size, place, transparency, visibility).
pub unsafe fn apply() {
    let c = cfg();
    let hw = weather_hwnd();
    if hw.is_null() {
        return;
    }
    let (wr, _) = crate::wallpaper::widget_rects(&c);
    let radius = {
        let _g = widget_scale(weather_k(&c));
        s(28)
    };
    SetWindowPos(hw, HWND_BOTTOM, wr.x, wr.y, wr.w, wr.h, SWP_NOACTIVATE);
    SetWindowRgn(hw, CreateRoundRectRgn(0, 0, wr.w + 1, wr.h + 1, radius, radius), 1);
    SetLayeredWindowAttributes(hw, 0, alpha_of(c.weather_transp), LWA_ALPHA);
    let ex = GetWindowLongW(hw, GWL_EXSTYLE) as u32;
    let ex = if c.click_through { ex | WS_EX_TRANSPARENT } else { ex & !WS_EX_TRANSPARENT };
    SetWindowLongW(hw, GWL_EXSTYLE, ex as i32);
    ShowWindow(hw, if c.weather_on && !c.weather_on_picture { SW_SHOWNOACTIVATE } else { SW_HIDE });
    InvalidateRect(hw, null(), 0);
}

unsafe fn save_pos(h: HWND) {
    let mut r: RECT = std::mem::zeroed();
    GetWindowRect(h, &mut r);
    commit(|c| c.weather_pos = (r.left, r.top));
}

/// Size while the corner is dragged (not saved yet).
unsafe fn live_size(k: f32) {
    if LIVE_K.with(|l| l.replace(Some(k))) != Some(k) {
        apply();
        crate::calc_widget::apply(); // in its default place the calculator is just below the weather
    }
}

/// New size from the mouse (corner or Ctrl + wheel): save it and show it everywhere.
unsafe fn set_size(pct: u32) {
    LIVE_K.with(|l| l.set(None));
    commit(|c| c.weather_size = pct);
    apply();
    crate::calc_widget::apply();
    crate::widget_moved();
}

unsafe extern "system" fn weather_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => {
            if grip_hittest(h, lp) { HTCLIENT as LRESULT } else { HTCAPTION as LRESULT }
        }
        WM_SETCURSOR if grip_cursor(h) => 1,
        WM_ERASEBKGND => 1,
        WM_WINDOWPOSCHANGING => {
            keep_bottom(lp);
            0
        }
        WM_PAINT => {
            let c = cfg();
            let _g = widget_scale(weather_k(&c));
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(h, &mut r);
            let buf = Buffer::new(dc, r.right, r.bottom);
            let d = data();
            paint_weather(buf.dc, r.right, r.bottom, &c, d.as_ref());
            paint_grip(buf.dc, r.right, r.bottom, theme(&c).line);
            buf.blit(dc, 0, 0);
            EndPaint(h, &ps);
            0
        }
        WM_LBUTTONDOWN => {
            // only the grip is "client", so this is the start of a resize
            resize_begin(h, weather_k(&cfg()), (s0(392), s0(214)));
            0
        }
        WM_MOUSEMOVE => {
            if let Some(k) = resize_factor(h) {
                live_size(k);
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
        WM_LBUTTONUP => {
            if let Some(k) = resize_end(h) {
                set_size((k * 100.0).round() as u32);
            }
            0
        }
        WM_MOUSEWHEEL => {
            match wheel_size(wp, cfg().weather_size) {
                Some(pct) => {
                    set_size(pct);
                    0
                }
                None => DefWindowProcW(h, msg, wp, lp),
            }
        }
        WM_EXITSIZEMOVE => {
            save_pos(h);
            crate::calc_widget::apply();
            crate::widget_moved();
            0
        }
        WM_NCRBUTTONUP | WM_RBUTTONUP => {
            menu::widget_menu(h, true);
            0
        }
        WM_NCLBUTTONDBLCLK => {
            menu::post(menu::CMD_SETTINGS);
            0
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}
