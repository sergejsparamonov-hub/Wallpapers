//! Small Win32 + GDI helpers: wide strings, DPI scale, fonts, colours, simple shapes.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

pub fn mix(a: COLORREF, b: COLORREF, t: f32) -> COLORREF {
    let ch = |c: COLORREF, s: u32| ((c >> s) & 0xff) as f32;
    let m = |s| (ch(a, s) + (ch(b, s) - ch(a, s)) * t).round().clamp(0.0, 255.0) as u32;
    m(0) | m(8) << 8 | m(16) << 16
}

/// DPI scale, shared by all threads (f32 bits; 1.0 = 96 DPI).
static SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);

pub fn scale() -> f32 {
    f32::from_bits(SCALE.load(std::sync::atomic::Ordering::Relaxed))
}

thread_local! {
    /// Size factor of the widget being painted / handled on this thread (1.0 = normal size).
    static K: Cell<f32> = const { Cell::new(1.0) };
    static FONTS: RefCell<HashMap<(i32, i32), HFONT>> = RefCell::new(HashMap::new());
    static BRUSHES: RefCell<HashMap<COLORREF, HBRUSH>> = RefCell::new(HashMap::new());
}

pub fn init_scale() {
    unsafe {
        let dc = GetDC(null_mut());
        let dpi = GetDeviceCaps(dc, LOGPIXELSY as i32);
        ReleaseDC(null_mut(), dc);
        SCALE.store(((dpi.max(96) as f32) / 96.0).to_bits(), std::sync::atomic::Ordering::Relaxed);
    }
}

/// Pixels at 96 DPI → real pixels (times the widget size factor while a `widget_scale` guard is alive).
pub fn s(v: i32) -> i32 {
    (v as f32 * scale() * K.with(|k| k.get())).round() as i32
}

/// Pixels at 96 DPI → real pixels, without the widget size factor.
pub fn s0(v: i32) -> i32 {
    (v as f32 * scale()).round() as i32
}

/// Restores the previous widget size factor when dropped.
pub struct ScaleGuard(f32);

impl Drop for ScaleGuard {
    fn drop(&mut self) {
        K.with(|k| k.set(self.0));
    }
}

/// Uses size factor `k` for `s()` and `font()` on this thread until the guard is dropped.
pub fn widget_scale(k: f32) -> ScaleGuard {
    ScaleGuard(K.with(|c| c.replace(k)))
}

/// "Segoe UI" font, `px` pixels high at 96 DPI (times the widget size factor, but small widgets
/// never get text below 9 px); cached by the real height.
pub fn font(px: i32, weight: i32) -> HFONT {
    let h = s(px).max(s0(px).min(s0(9))).max(1);
    FONTS.with(|f| {
        *f.borrow_mut().entry((h, weight)).or_insert_with(|| unsafe {
            let face = w("Segoe UI");
            CreateFontW(
                -h, 0, 0, 0, weight, 0, 0, 0,
                DEFAULT_CHARSET as u32, OUT_DEFAULT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32, (DEFAULT_PITCH as u32) | (FF_SWISS as u32), face.as_ptr(),
            )
        })
    })
}

/// Cached solid brush (lives for the whole run).
pub fn brush(c: COLORREF) -> HBRUSH {
    BRUSHES.with(|b| *b.borrow_mut().entry(c).or_insert_with(|| unsafe { CreateSolidBrush(c) }))
}

pub fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}

pub unsafe fn fill(dc: HDC, r: RECT, c: COLORREF) {
    FillRect(dc, &r, brush(c));
}

pub unsafe fn round_fill(dc: HDC, r: RECT, radius: i32, c: COLORREF) {
    let old_b = SelectObject(dc, brush(c));
    let old_p = SelectObject(dc, GetStockObject(NULL_PEN));
    RoundRect(dc, r.left, r.top, r.right + 1, r.bottom + 1, radius, radius);
    SelectObject(dc, old_b);
    SelectObject(dc, old_p);
}

pub unsafe fn ellipse(dc: HDC, cx: i32, cy: i32, rx: i32, ry: i32, c: COLORREF) {
    let old_b = SelectObject(dc, brush(c));
    let old_p = SelectObject(dc, GetStockObject(NULL_PEN));
    Ellipse(dc, cx - rx, cy - ry, cx + rx + 1, cy + ry + 1);
    SelectObject(dc, old_b);
    SelectObject(dc, old_p);
}

pub unsafe fn line(dc: HDC, x1: i32, y1: i32, x2: i32, y2: i32, width: i32, c: COLORREF) {
    let pen = CreatePen(PS_SOLID, width, c);
    let old = SelectObject(dc, pen);
    MoveToEx(dc, x1, y1, null_mut());
    LineTo(dc, x2, y2);
    SelectObject(dc, old);
    DeleteObject(pen);
}

pub unsafe fn polygon(dc: HDC, pts: &[(i32, i32)], c: COLORREF) {
    let p: Vec<POINT> = pts.iter().map(|(x, y)| POINT { x: *x, y: *y }).collect();
    let old_b = SelectObject(dc, brush(c));
    let old_p = SelectObject(dc, GetStockObject(NULL_PEN));
    Polygon(dc, p.as_ptr(), p.len() as i32);
    SelectObject(dc, old_b);
    SelectObject(dc, old_p);
}

pub const LEFT: u32 = DT_LEFT;
pub const CENTER: u32 = DT_CENTER;
pub const RIGHT: u32 = DT_RIGHT;

/// One line of text in a box (vertically centred, ellipsis when too long).
pub unsafe fn text(dc: HDC, s: &str, r: RECT, f: HFONT, c: COLORREF, align: u32) {
    // an empty text would give DrawTextW a dangling pointer (crash inside the paint handler)
    if s.is_empty() {
        return;
    }
    let ws: Vec<u16> = s.encode_utf16().collect();
    let old = SelectObject(dc, f);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, c);
    let mut rr = r;
    DrawTextW(dc, ws.as_ptr(), ws.len() as i32, &mut rr, align | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
    SelectObject(dc, old);
}

/// Text that wraps over several lines inside `r` (top aligned, the end cut with "…").
pub unsafe fn text_wrap(dc: HDC, s: &str, r: RECT, f: HFONT, c: COLORREF) {
    if s.is_empty() {
        return;
    }
    let ws: Vec<u16> = s.encode_utf16().collect();
    let old = SelectObject(dc, f);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, c);
    let mut rr = r;
    DrawTextW(dc, ws.as_ptr(), ws.len() as i32, &mut rr, DT_LEFT | DT_WORDBREAK | DT_NOPREFIX | DT_END_ELLIPSIS | DT_EDITCONTROL);
    SelectObject(dc, old);
}

/// Width of a text in pixels.
pub unsafe fn text_width(dc: HDC, s: &str, f: HFONT) -> i32 {
    if s.is_empty() {
        return 0;
    }
    let ws: Vec<u16> = s.encode_utf16().collect();
    let old = SelectObject(dc, f);
    let mut sz = SIZE { cx: 0, cy: 0 };
    GetTextExtentPoint32W(dc, ws.as_ptr(), ws.len() as i32, &mut sz);
    SelectObject(dc, old);
    sz.cx
}

/// Darkens (or tints) a rectangle by blending a colour over it.
pub unsafe fn blend_rect(dc: HDC, r: RECT, c: COLORREF, alpha: u8) {
    let w = (r.right - r.left).max(1);
    let h = (r.bottom - r.top).max(1);
    let mdc = CreateCompatibleDC(dc);
    let bmp = CreateCompatibleBitmap(dc, 1, 1);
    let old = SelectObject(mdc, bmp);
    SetPixel(mdc, 0, 0, c);
    let bf = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: 0 };
    AlphaBlend(dc, r.left, r.top, w, h, mdc, 0, 0, 1, 1, bf);
    SelectObject(mdc, old);
    DeleteObject(bmp);
    DeleteDC(mdc);
}

/// Off-screen buffer for flicker-free painting.
pub struct Buffer {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    pub w: i32,
    pub h: i32,
}

impl Buffer {
    pub unsafe fn new(target: HDC, w: i32, h: i32) -> Buffer {
        let dc = CreateCompatibleDC(target);
        let bmp = CreateCompatibleBitmap(target, w.max(1), h.max(1));
        let old = SelectObject(dc, bmp);
        Buffer { dc, bmp, old, w, h }
    }
    pub unsafe fn blit(&self, target: HDC, x: i32, y: i32) {
        BitBlt(target, x, y, self.w, self.h, self.dc, 0, 0, SRCCOPY);
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

pub unsafe fn set_text(h: HWND, s: &str) {
    let ws = w(s);
    SetWindowTextW(h, ws.as_ptr());
}

pub unsafe fn get_text(h: HWND) -> String {
    let n = GetWindowTextLengthW(h);
    let mut buf = vec![0u16; n as usize + 1];
    let got = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
    String::from_utf16_lossy(&buf[..got.max(0) as usize])
}

pub unsafe fn msgbox(owner: HWND, text_s: &str, title: &str, flags: u32) -> i32 {
    let t = w(text_s);
    let c = w(title);
    MessageBoxW(owner, t.as_ptr(), c.as_ptr(), flags)
}

pub fn loword(v: usize) -> u16 {
    (v & 0xffff) as u16
}
pub fn hiword(v: usize) -> u16 {
    ((v >> 16) & 0xffff) as u16
}


pub unsafe fn hinstance() -> HINSTANCE {
    windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null())
}

pub unsafe fn app_icon(big: bool) -> HICON {
    let sz = if big { GetSystemMetrics(SM_CXICON) } else { GetSystemMetrics(SM_CXSMICON) };
    LoadImageW(hinstance(), 1 as _, IMAGE_ICON, sz, sz, LR_DEFAULTCOLOR) as HICON
}

/// Registers a window class with our icon and arrow cursor.
pub unsafe fn register_class(name: &str, proc_: WNDPROC, bg: HBRUSH) {
    let cname = w(name);
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
        lpfnWndProc: proc_,
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance(),
        hIcon: app_icon(true),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hbrBackground: bg,
        lpszMenuName: null(),
        lpszClassName: cname.as_ptr(),
        hIconSm: app_icon(false),
    };
    RegisterClassExW(&wc);
}

