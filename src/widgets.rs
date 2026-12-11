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
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WEATHER_CLASS: &str = "WallpapersWeather";

thread_local! {
    pub static WEATHER: Cell<HWND> = const { Cell::new(null_mut()) };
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

pub fn panel_size(_c: &Settings) -> (i32, i32) {
    (s(392), s(214))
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
    SetWindowPos(hw, HWND_BOTTOM, wr.x, wr.y, wr.w, wr.h, SWP_NOACTIVATE);
    SetWindowRgn(hw, CreateRoundRectRgn(0, 0, wr.w + 1, wr.h + 1, s(28), s(28)), 1);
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

unsafe extern "system" fn weather_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => HTCAPTION as LRESULT,
        WM_ERASEBKGND => 1,
        WM_WINDOWPOSCHANGING => {
            keep_bottom(lp);
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(h, &mut r);
            let buf = Buffer::new(dc, r.right, r.bottom);
            let d = data();
            paint_weather(buf.dc, r.right, r.bottom, &cfg(), d.as_ref());
            buf.blit(dc, 0, 0);
            EndPaint(h, &ps);
            0
        }
        WM_EXITSIZEMOVE => {
            save_pos(h);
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
