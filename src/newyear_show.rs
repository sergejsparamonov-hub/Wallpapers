//! New Year 2027 on the desktop: one transparent, click-through window per monitor with fireworks, snow,
//! the greeting (in Ukrainian) and the countdown, and the holiday picture used as the wallpaper in those days.

use crate::compose::Mon;
use crate::newyear::{self, Area, Local, Show};
use crate::santa::{self, Santa};
use crate::ui::*;
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicI64, Ordering};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::Shell::SHQueryUserNotificationState;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CLASS: &str = "WallpapersNewYear";
const FRAME_MS: u32 = 40;
const TEST_SECS: i64 = 120;
const PICTURE: &[u8] = include_bytes!("../res/newyear.jpg");

/// Start of the test show (unix seconds), 0 = none.
static TEST_FROM: AtomicI64 = AtomicI64::new(0);

/// `wallpapers.exe --newyear`: show everything now for two minutes.
pub fn start_test() {
    TEST_FROM.store(crate::util::now(), Ordering::SeqCst);
}

/// The time the show goes by: the clock of the computer, or the pretended one of a test.
fn time() -> Local {
    let from = TEST_FROM.load(Ordering::SeqCst);
    if from != 0 {
        let e = crate::util::now() - from;
        if (0..TEST_SECS).contains(&e) {
            return newyear::test_time(e);
        }
    }
    let t: SYSTEMTIME = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    Local {
        year: t.wYear as i64,
        month: t.wMonth as u32,
        day: t.wDay as u32,
        hour: t.wHour as u32,
        min: t.wMinute as u32,
        sec: t.wSecond as u32,
    }
}

pub fn active() -> bool {
    newyear::active(time())
}

/// Who made the holiday picture (its licence asks to say so).
pub const CREDIT: &str = "Included photo: by Jan Fidler, CC BY 2.0 (cropped)\nhttps://commons.wikimedia.org/w/index.php?curid=46100832";

/// The holiday picture, cut to a wide screen (16:9). The photo is 3:2: most is cut at the bottom,
/// so the top of the fireworks stays.
pub fn picture() -> Result<image::DynamicImage, String> {
    let img = image::load_from_memory(PICTURE).map_err(|e| format!("New Year picture: {e}"))?;
    let (w, h) = (img.width(), img.height());
    let wide = (w * 9 / 16).min(h);
    Ok(img.crop_imm(0, (h - wide) / 5, w, wide))
}

/// A text rendered once: coverage of every pixel and where it goes.
struct Label {
    text: String,
    mask: Vec<u8>,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

struct Screen {
    hwnd: HWND,
    mon: Mon,
    show: Show,
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    drawn: Vec<Area>,
    title: Option<Label>,
    count: Option<Label>,
    /// only on the main monitor
    santa: Option<Santa>,
    speech: Option<Label>,
    first: bool,
}

impl Drop for Screen {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

thread_local! {
    static SCREENS: RefCell<Vec<Screen>> = const { RefCell::new(Vec::new()) };
}

/// A 32-bit memory picture, top row first.
unsafe fn dib(w: i32, h: i32) -> Option<(HDC, HBITMAP, HGDIOBJ, *mut u32)> {
    let dc = CreateCompatibleDC(null_mut());
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bi.bmiHeader.biWidth = w;
    bi.bmiHeader.biHeight = -h;
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    bi.bmiHeader.biCompression = BI_RGB;
    let mut bits: *mut std::ffi::c_void = null_mut();
    let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if bmp.is_null() || bits.is_null() {
        DeleteDC(dc);
        return None;
    }
    let old = SelectObject(dc, bmp);
    Some((dc, bmp, old, bits as *mut u32))
}

/// Renders `text` `px` pixels high, centred at (cx, top).
unsafe fn label(text: &str, px: i32, cx: i32, top: i32, max_w: i32) -> Option<Label> {
    let face = w("Segoe UI");
    let make = |px: i32| {
        CreateFontW(-px, 0, 0, 0, 700, 0, 0, 0, DEFAULT_CHARSET as u32, OUT_DEFAULT_PRECIS as u32,
                    CLIP_DEFAULT_PRECIS as u32, ANTIALIASED_QUALITY as u32, DEFAULT_PITCH as u32, face.as_ptr())
    };
    let wide: Vec<u16> = text.encode_utf16().collect();
    let screen = CreateCompatibleDC(null_mut());
    let mut px = px.max(10);
    let mut size = SIZE { cx: 0, cy: 0 };
    let font = loop {
        let font = make(px);
        let old = SelectObject(screen, font);
        GetTextExtentPoint32W(screen, wide.as_ptr(), wide.len() as i32, &mut size);
        SelectObject(screen, old);
        if size.cx <= max_w || px <= 12 {
            break font;
        }
        DeleteObject(font);
        px = px * 9 / 10;
    };
    DeleteDC(screen);
    let (lw, lh) = (size.cx.min(max_w).max(1) + 8, size.cy.max(1) + 8);
    let result = dib(lw, lh).map(|(dc, bmp, old, bits)| {
        let old_font = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, rgb(255, 255, 255));
        TextOutW(dc, 4, 4, wide.as_ptr(), wide.len() as i32);
        GdiFlush();
        let mask = std::slice::from_raw_parts(bits, (lw * lh) as usize).iter().map(|p| (*p & 0xff) as u8).collect();
        SelectObject(dc, old_font);
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        Label { text: text.to_string(), mask, x: cx - lw / 2, y: top, w: lw, h: lh }
    });
    DeleteObject(font);
    result
}

/// Draws a label with a dark shadow, so it can be read on any picture.
fn put(buf: &mut [u32], sw: i32, sh: i32, l: &Label, color: (u8, u8, u8), drawn: &mut Vec<Area>) {
    let off = (l.h / 30).max(2);
    for (dx, dy, c, strength) in [(off, off, (0u8, 0u8, 20u8), 200u32), (0, 0, color, 255)] {
        for y in 0..l.h {
            let ty = l.y + y + dy;
            if ty < 0 || ty >= sh {
                continue;
            }
            for x in 0..l.w {
                let tx = l.x + x + dx;
                let m = l.mask[(y * l.w + x) as usize] as u32;
                if m == 0 || tx < 0 || tx >= sw {
                    continue;
                }
                let i = (ty * sw + tx) as usize;
                buf[i] = newyear::over(buf[i], c, m * strength / 255);
            }
        }
    }
    let (x0, y0) = (l.x.max(0), l.y.max(0));
    let (x1, y1) = ((l.x + l.w + off).min(sw), (l.y + l.h + off).min(sh));
    if x0 < x1 && y0 < y1 {
        drawn.push((x0, y0, x1 - x0, y1 - y0));
    }
}

/// Draws a label in dark letters without a shadow (inside a bubble, so its place is already in the list of drawn areas).
fn ink(buf: &mut [u32], sw: i32, sh: i32, l: &Label) {
    for y in 0..l.h {
        for x in 0..l.w {
            let (tx, ty) = (l.x + x, l.y + y);
            let m = l.mask[(y * l.w + x) as usize] as u32;
            if m > 0 && tx >= 0 && tx < sw && ty >= 0 && ty < sh {
                let i = (ty * sw + tx) as usize;
                buf[i] = newyear::over(buf[i], (29, 39, 51), m);
            }
        }
    }
}

/// Is a game, a film in full screen or a presentation running? Then the show rests.
/// The "full screen application" answer of Windows is not used: with only the desktop open it means our own
/// show window (0.1.5 stopped then). So the active window itself is looked at.
unsafe fn busy() -> bool {
    let mut state = 0;
    // 4 = presentation mode
    if SHQueryUserNotificationState(&mut state) == 0 && state == 4 {
        return true;
    }
    let h = GetForegroundWindow();
    if h.is_null() || IsWindowVisible(h) == 0 {
        return false;
    }
    let mut name = [0u16; 128];
    let n = GetClassNameW(h, name.as_mut_ptr(), name.len() as i32).max(0) as usize;
    let mut r: RECT = std::mem::zeroed();
    GetWindowRect(h, &mut r);
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
        return false;
    }
    let m = mi.rcMonitor;
    let covers = r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
    let title_bar = GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION;
    newyear::full_screen_app(&String::from_utf16_lossy(&name[..n]), covers, title_bar)
}

impl Screen {
    unsafe fn new(mon: Mon, seed: u64) -> Option<Screen> {
        let (w_, h_) = (mon.w as i32, mon.h as i32);
        let (dc, bmp, old, bits) = dib(w_, h_)?;
        let cn = w(CLASS);
        let title = w("New Year 2027");
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let hwnd = CreateWindowExW(ex, cn.as_ptr(), title.as_ptr(), WS_POPUP, mon.x, mon.y, w_, h_, null_mut(), null_mut(), hinstance(), null());
        if hwnd.is_null() {
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            return None;
        }
        let santa = if mon.primary {
            // he walks on the taskbar
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            let ok = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi) != 0;
            let floor = if ok { mi.rcWork.bottom - mi.rcMonitor.top } else { h_ };
            Santa::new(mon.w, mon.h, floor.clamp(h_ / 2, h_), (seed ^ 0x5a17a).wrapping_mul(0x9e37_79b9_7f4a_7c15))
        } else {
            None
        };
        Some(Screen { hwnd, mon, show: Show::new(mon.w, mon.h, seed), dc, bmp, old, bits, drawn: Vec::new(), title: None, count: None, santa, speech: None, first: true })
    }

    unsafe fn frame(&mut self) {
        let t = time();
        let (w_, h_) = (self.mon.w as i32, self.mon.h as i32);
        let buf = std::slice::from_raw_parts_mut(self.bits, (w_ * h_) as usize);
        // clear only what was drawn last time
        let mut dirty = std::mem::take(&mut self.drawn);
        for &(x, y, dw, dh) in &dirty {
            for row in y..y + dh {
                let at = (row * w_ + x) as usize;
                buf[at..at + dw as usize].fill(0);
            }
        }
        self.show.step(FRAME_MS as f32 / 1000.0, newyear::big_salute(t));
        self.show.draw(buf, &mut self.drawn);
        if self.mon.primary {
            if self.title.is_none() {
                self.title = label("З Новим роком 2027!", h_ / 11, w_ / 2, h_ * 70 / 100, w_ * 9 / 10);
            }
            if let Some(l) = &self.title {
                put(buf, w_, h_, l, (255, 214, 80), &mut self.drawn);
            }
            match newyear::countdown(t) {
                Some(left) => {
                    let text = newyear::countdown_text(left);
                    if self.count.as_ref().map(|l| l.text != text).unwrap_or(true) {
                        // the last ten seconds: big, in the middle of the screen
                        let (px, top) = if left <= 10 { (h_ / 4, h_ * 30 / 100) } else { (h_ / 18, h_ * 83 / 100) };
                        self.count = label(&text, px, w_ / 2, top, w_ * 9 / 10);
                    }
                    if let Some(l) = &self.count {
                        put(buf, w_, h_, l, (255, 255, 255), &mut self.drawn);
                    }
                }
                None => self.count = None,
            }
        }
        if let Some(santa) = &mut self.santa {
            santa.step(FRAME_MS as f32 / 1000.0, newyear::just_now(t));
            santa.draw(buf, &mut self.drawn);
            match santa.bubble() {
                Some(b) => {
                    if self.speech.as_ref().map(|l| l.text != b.text).unwrap_or(true) {
                        self.speech = label(b.text, santa.letters(), 0, 0, w_ / 2);
                    }
                    if let Some(l) = &mut self.speech {
                        (l.x, l.y) = santa::draw_bubble(buf, w_, h_, &b, (l.w, l.h), &mut self.drawn);
                        ink(buf, w_, h_, l);
                    }
                }
                None => self.speech = None,
            }
        }
        // tell Windows only about the part that changed
        dirty.extend_from_slice(&self.drawn);
        let mut r = RECT { left: w_, top: h_, right: 0, bottom: 0 };
        for &(x, y, dw, dh) in &dirty {
            r.left = r.left.min(x);
            r.top = r.top.min(y);
            r.right = r.right.max(x + dw);
            r.bottom = r.bottom.max(y + dh);
        }
        let pos = POINT { x: self.mon.x, y: self.mon.y };
        let size = SIZE { cx: w_, cy: h_ };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let mut info: UPDATELAYEREDWINDOWINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32;
        info.pptDst = &pos;
        info.psize = &size;
        info.hdcSrc = self.dc;
        info.pptSrc = &src;
        info.pblend = &blend;
        info.dwFlags = ULW_ALPHA;
        info.prcDirty = if self.first || r.right <= r.left { null() } else { &r };
        UpdateLayeredWindowIndirect(self.hwnd, &info);
        if self.first {
            self.first = false;
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            SetWindowPos(self.hwnd, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}

unsafe extern "system" fn proc_(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            if !busy() {
                SCREENS.with(|s| {
                    if let Ok(mut s) = s.try_borrow_mut() {
                        if let Some(sc) = s.iter_mut().find(|sc| sc.hwnd == h) {
                            sc.frame();
                        }
                    }
                });
            }
            0
        }
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}

/// Opens the show windows (again when the monitors changed) or closes them.
pub unsafe fn set_windows(on: bool) {
    let mons = if on { crate::wallpaper::monitors() } else { Vec::new() };
    let same = SCREENS.with(|s| {
        let s = s.borrow();
        s.len() == mons.len() && s.iter().zip(&mons).all(|(a, b)| a.mon == *b)
    });
    if same {
        return;
    }
    // taken out first: destroying a window sends messages to it
    let old = SCREENS.with(|s| std::mem::take(&mut *s.borrow_mut()));
    drop(old);
    if mons.is_empty() {
        return;
    }
    static REGISTERED: std::sync::Once = std::sync::Once::new();
    REGISTERED.call_once(|| register_class(CLASS, Some(proc_), null_mut()));
    let seed = crate::util::now() as u64;
    let new: Vec<Screen> = mons.iter().enumerate().filter_map(|(i, m)| Screen::new(*m, seed + i as u64 * 7919 + 1)).collect();
    let handles: Vec<HWND> = new.iter().map(|s| s.hwnd).collect();
    SCREENS.with(|s| *s.borrow_mut() = new);
    for h in handles {
        SetTimer(h, 1, FRAME_MS, None);
    }
}
