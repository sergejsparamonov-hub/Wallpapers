//! Windows side of the wallpaper: monitors, widget places, weather panel as pixels, setting the wallpaper.

use crate::compose::{self, Layout, Mon, Rect};
use crate::config::Settings;
use crate::ui::{s, s0, w, widget_scale};
use crate::weather::Weather;
use crate::widgets;
use image::DynamicImage;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

unsafe extern "system" fn mon_cb(h: HMONITOR, _dc: HDC, _r: *mut RECT, data: LPARAM) -> BOOL {
    let v = &mut *(data as *mut Vec<Mon>);
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(h, &mut mi) != 0 {
        let r = mi.rcMonitor;
        v.push(Mon {
            x: r.left,
            y: r.top,
            w: (r.right - r.left).max(1) as u32,
            h: (r.bottom - r.top).max(1) as u32,
            primary: mi.dwFlags & MONITORINFOF_PRIMARY != 0,
        });
    }
    1
}

pub fn monitors() -> Vec<Mon> {
    let mut v: Vec<Mon> = Vec::new();
    unsafe {
        EnumDisplayMonitors(null_mut(), null(), Some(mon_cb), &mut v as *mut Vec<Mon> as LPARAM);
    }
    if v.is_empty() {
        unsafe {
            v.push(Mon { x: 0, y: 0, w: GetSystemMetrics(SM_CXSCREEN) as u32, h: GetSystemMetrics(SM_CYSCREEN) as u32, primary: true });
        }
    }
    v
}

pub fn layout(c: &Settings) -> Layout {
    if !c.monitors_on {
        Layout::Single
    } else if c.monitors_span {
        Layout::Span
    } else {
        Layout::Each
    }
}

/// Work area (screen without the taskbar) of the main monitor.
fn work_area() -> RECT {
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as _, 0);
        if r.right <= r.left {
            r = RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) };
        }
        r
    }
}

/// Screen rectangles of the weather widget, the calculator and the news (saved place or the default one:
/// top-right corner, calculator below the weather, news to the left of the weather).
pub fn widget_rects(c: &Settings) -> (Rect, Rect, Rect) {
    let (pw, ph) = widgets::panel_size(c);
    let (cw, ch) = crate::calc_widget::size(c);
    let wa = work_area();
    let wx = if c.weather_pos.0 == i32::MIN { (wa.right - pw - s0(32), wa.top + s0(32)) } else { c.weather_pos };
    let weather = keep_on_screen(Rect { x: wx.0, y: wx.1, w: pw, h: ph });
    let cx = if c.calc_pos.0 == i32::MIN { (wa.right - cw - s0(32), weather.y + ph + s0(16)) } else { c.calc_pos };
    let (nw, nh) = crate::news_widget::size(c);
    let nx = if c.news_pos.0 == i32::MIN { (weather.x - nw - s0(16), weather.y) } else { c.news_pos };
    (weather, keep_on_screen(Rect { x: cx.0, y: cx.1, w: cw, h: ch }), keep_on_screen(Rect { x: nx.0, y: nx.1, w: nw, h: nh }))
}

/// A widget that got bigger must not go past the right or bottom edge of the work area of its monitor.
fn keep_on_screen(r: Rect) -> Rect {
    let wa = unsafe {
        let mon = MonitorFromRect(&RECT { left: r.x, top: r.y, right: r.x + r.w, bottom: r.y + r.h }, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if mon.is_null() || GetMonitorInfoW(mon, &mut mi) == 0 {
            return r;
        }
        mi.rcWork
    };
    let x = r.x.min(wa.right - r.w).max(wa.left.min(r.x));
    let y = r.y.min(wa.bottom - r.h).max(wa.top.min(r.y));
    Rect { x, y, ..r }
}

/// The weather panel as BGRA pixels (drawn with the same code as the widget).
pub fn weather_pixels(c: &Settings, wd: Option<&Weather>) -> (u32, u32, Vec<u8>) {
    let (pw, ph) = widgets::panel_size(c);
    unsafe {
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        ReleaseDC(null_mut(), screen);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = pw;
        bi.bmiHeader.biHeight = -ph;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut std::ffi::c_void = null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let old = SelectObject(dc, bmp);
        let _g = widget_scale(widgets::weather_k(c));
        widgets::paint_weather(dc, pw, ph, c, wd);
        GdiFlush();
        let n = (pw * ph * 4) as usize;
        let v = if bits.is_null() { vec![0; n] } else { std::slice::from_raw_parts(bits as *const u8, n).to_vec() };
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        (pw as u32, ph as u32, v)
    }
}

/// Builds the final image for the pictures and saves it as JPEG.
pub fn build_image(pics: &[DynamicImage], c: &Settings, wd: Option<&Weather>, out: &Path) -> Result<(), String> {
    let mons = monitors();
    let lay = layout(c);
    let (mut canvas, origin) = compose::render(pics, &mons, lay, c.fit);
    let (wr, cr, nr) = widget_rects(c);
    let to_canvas = |r: Rect| Rect { x: r.x - origin.x, y: r.y - origin.y, ..r };
    let weather_shown = c.weather_on;
    if c.dim {
        let mut areas = Vec::new();
        if weather_shown {
            areas.push(to_canvas(wr));
        }
        if c.calc_on {
            areas.push(to_canvas(cr));
        }
        if c.news_on {
            areas.push(to_canvas(nr));
        }
        compose::dim(&mut canvas, &areas, s0(64), 0.35);
    }
    if c.weather_on && c.weather_on_picture {
        let (pw, ph, px) = weather_pixels(c, wd);
        let r = to_canvas(wr);
        let alpha = (100 - c.weather_transp.min(80)) as f32 / 100.0;
        compose::blend_panel(&mut canvas, &px, pw, ph, r.x, r.y, alpha, (s(14) as f32 * widgets::weather_k(c)).round() as u32);
    }
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let f = std::fs::File::create(out).map_err(|e| e.to_string())?;
    let mut bw = std::io::BufWriter::new(f);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bw, 92).encode_image(&canvas).map_err(|e| e.to_string())?;
    Ok(())
}

fn reg_sz(key: &str, name: &str, val: &str) {
    let k = w(key);
    let n = w(name);
    let v = w(val);
    unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), REG_SZ, v.as_ptr() as _, (v.len() * 2) as u32);
    }
}

/// Tells Windows to use the image as the desktop wallpaper.
pub fn set_wallpaper(path: &Path, lay: Layout) -> Result<(), String> {
    // 10 = fill, 22 = span over all monitors
    reg_sz("Control Panel\\Desktop", "WallpaperStyle", if lay == Layout::Single { "10" } else { "22" });
    reg_sz("Control Panel\\Desktop", "TileWallpaper", "0");
    let p = w(&path.to_string_lossy());
    let ok = unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, p.as_ptr() as _, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) };
    if ok == 0 { Err("SystemParametersInfo failed".into()) } else { Ok(()) }
}

/// Start with Windows (HKCU Run key).
pub fn set_autostart(on: bool) {
    let key = w("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let name = w("Wallpapers");
    unsafe {
        if on {
            let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            let v = w(&format!("\"{exe}\""));
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, v.as_ptr() as _, (v.len() * 2) as u32);
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
        }
    }
}

/// Is the Run key there? (used on the first start, after the installer)
pub fn autostart_set() -> bool {
    let key = w("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let name = w("Wallpapers");
    let mut size = 0u32;
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), &mut size) == 0
    }
}

/// The two file names used in turn (Windows may keep showing an old picture when the same name is reused).
pub fn next_output(toggle: &mut bool) -> PathBuf {
    *toggle = !*toggle;
    crate::util::local_dir().join(if *toggle { "current-1.jpg" } else { "current-2.jpg" })
}
