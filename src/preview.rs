//! "Desktop preview": a window that shows the wallpaper image the app made (current-*.jpg), with a caption
//! and short messages. Useful where the real desktop can't be seen (Windows Sandbox, Wine).

use crate::i18n::t;
use crate::library::Meta;
use crate::ui::*;
use crate::{cfg, is_liked, is_paused, menu};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CLASS: &str = "WallpapersPreview";
const TIMER_TOAST: usize = 3;

struct Pic {
    w: i32,
    h: i32,
    bgra: Vec<u8>,
}

thread_local! {
    static HWND_: Cell<HWND> = const { Cell::new(null_mut()) };
    static TOAST: RefCell<String> = const { RefCell::new(String::new()) };
    static PIC: RefCell<Option<Pic>> = const { RefCell::new(None) };
    static CAPTION: RefCell<String> = const { RefCell::new(String::new()) };
}

pub fn hwnd() -> HWND {
    HWND_.with(|c| c.get())
}

/// Opens (or brings to the front) the preview window.
pub unsafe fn show() {
    let mut h = hwnd();
    if h.is_null() {
        register_class(CLASS, Some(proc_), null_mut());
        let cn = w(CLASS);
        let title = w(t("preview_title"));
        h = CreateWindowExW(0, cn.as_ptr(), title.as_ptr(), WS_OVERLAPPEDWINDOW, CW_USEDEFAULT, CW_USEDEFAULT, s(1200), s(720),
                            null_mut(), null_mut(), hinstance(), null());
        HWND_.with(|c| c.set(h));
    }
    ShowWindow(h, SW_SHOWNORMAL);
    SetForegroundWindow(h);
    refresh();
}

/// Loads the wallpaper image again (after it changed) and redraws.
pub fn set_image(path: &Path, meta: &Meta) {
    let pic = image::open(path).ok().map(|img| {
        let img = if img.width() > 2400 { img.thumbnail(2400, 2400) } else { img };
        let rgba = img.to_rgba8();
        let (w_, h_) = (rgba.width() as i32, rgba.height() as i32);
        let mut bgra = rgba.into_raw();
        for p in bgra.chunks_exact_mut(4) {
            p.swap(0, 2);
        }
        Pic { w: w_, h: h_, bgra }
    });
    PIC.with(|p| *p.borrow_mut() = pic);
    CAPTION.with(|c| *c.borrow_mut() = caption(meta));
    unsafe { refresh() };
}

fn caption(m: &Meta) -> String {
    if m.source.is_empty() {
        return String::new();
    }
    let cat = if m.category.is_empty() { String::new() } else { format!("{} · ", t(&m.category)) };
    let size = if m.width > 0 { format!(" · {}×{}", m.width, m.height) } else { String::new() };
    let who = if m.author.is_empty() { String::new() } else { format!(" · {}", m.author) };
    format!("{cat}{}{who}{size}", crate::source_name(&m.source))
}

pub unsafe fn refresh() {
    let h = hwnd();
    if !h.is_null() {
        set_text(h, t("preview_title"));
        InvalidateRect(h, null(), 0);
    }
}

/// Short message at the bottom of the preview for 3.5 seconds.
pub unsafe fn toast(msg: &str) {
    TOAST.with(|t_| *t_.borrow_mut() = msg.to_string());
    let h = hwnd();
    if !h.is_null() {
        InvalidateRect(h, null(), 0);
        SetTimer(h, TIMER_TOAST, 3500, None);
    }
}

unsafe extern "system" fn proc_(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(h, &mut r);
            let buf = Buffer::new(dc, r.right, r.bottom);
            paint(buf.dc, r.right, r.bottom);
            buf.blit(dc, 0, 0);
            EndPaint(h, &ps);
            0
        }
        WM_SIZE => {
            InvalidateRect(h, null(), 0);
            0
        }
        WM_RBUTTONUP => {
            menu::main_menu(h);
            0
        }
        WM_LBUTTONDBLCLK => {
            menu::post(menu::CMD_NEXT);
            0
        }
        WM_TIMER if wp == TIMER_TOAST => {
            KillTimer(h, TIMER_TOAST);
            TOAST.with(|t_| t_.borrow_mut().clear());
            InvalidateRect(h, null(), 0);
            0
        }
        WM_CLOSE => {
            ShowWindow(h, SW_HIDE);
            0
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}

unsafe fn paint(dc: HDC, w_: i32, h_: i32) {
    fill(dc, rect(0, 0, w_, h_), rgb(16, 20, 30));
    let drawn = PIC.with(|p| {
        let p = p.borrow();
        let Some(p) = p.as_ref() else { return false };
        // fit the whole image into the window
        let k = (w_ as f32 / p.w as f32).min(h_ as f32 / p.h as f32);
        let (dw, dh) = ((p.w as f32 * k) as i32, (p.h as f32 * k) as i32);
        let (dx, dy) = ((w_ - dw) / 2, (h_ - dh) / 2);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = p.w;
        bi.bmiHeader.biHeight = -p.h;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;
        SetStretchBltMode(dc, HALFTONE);
        StretchDIBits(dc, dx, dy, dw, dh, 0, 0, p.w, p.h, p.bgra.as_ptr() as _, &bi, DIB_RGB_COLORS, SRCCOPY);
        true
    });
    if !drawn {
        text(dc, t("preview_none"), rect(0, h_ / 2 - s(20), w_, s(40)), font(18, 400), rgb(200, 208, 222), CENTER);
    }

    // caption (bottom-left): category · source · author · size (+ liked / paused)
    let mut cap = CAPTION.with(|c| c.borrow().clone());
    if is_liked() {
        cap.push_str("  ♥");
    }
    if is_paused() {
        cap = format!("{cap}   ({})", t("paused_msg"));
    }
    if !cap.trim().is_empty() {
        let f = font(15, 400);
        let cw = text_width(dc, &cap, f) + s(28);
        let cr = rect(s(24), h_ - s(70), cw, s(34));
        blend_rect(dc, cr, rgb(0, 0, 0), 120);
        text(dc, &cap, rect(cr.left + s(14), cr.top + s(7), cw, s(24)), f, rgb(255, 255, 255), LEFT);
    }
    let _ = cfg();

    // toast (bottom-centre)
    let msg = TOAST.with(|t_| t_.borrow().clone());
    if !msg.is_empty() {
        let f = font(16, 600);
        let tw = text_width(dc, &msg, f).min(w_ - s(40)) + s(48);
        let tr = rect((w_ - tw) / 2, h_ - s(130), tw, s(46));
        blend_rect(dc, tr, rgb(20, 24, 36), 220);
        text(dc, &msg, rect(tr.left, tr.top + s(12), tw, s(24)), f, rgb(255, 255, 255), CENTER);
    }
}

/// Path helper for main: the file the preview should show.
pub fn current_image() -> Option<PathBuf> {
    let d = crate::util::local_dir();
    ["current-1.jpg", "current-2.jpg"]
        .iter()
        .map(|n| d.join(n))
        .filter(|p| p.exists())
        .max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
}
