//! Builds the wallpaper image: pictures fitted to the monitors, darker area under the widgets,
//! weather panel drawn on the picture. No Windows calls here (tested on Linux).

use image::{imageops, imageops::FilterType, DynamicImage, Rgb, RgbImage};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mon {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub primary: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Layout {
    /// one picture, the size of the main monitor; Windows shows it on every monitor
    Single,
    /// a different picture on each monitor, joined into one wide image
    Each,
    /// one picture over all monitors
    Span,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Size and offset of a picture (sw × sh) placed into a box (tw × th).
/// mode: 0 fill (crop), 1 fit (bars), 2 stretch, 3 centre (no scaling).
pub fn fit(sw: u32, sh: u32, tw: u32, th: u32, mode: usize) -> (u32, u32, i32, i32) {
    let (sw, sh) = (sw.max(1) as f64, sh.max(1) as f64);
    let (w, h) = match mode {
        2 => (tw as f64, th as f64),
        3 => (sw, sh),
        _ => {
            let k = if mode == 1 { (tw as f64 / sw).min(th as f64 / sh) } else { (tw as f64 / sw).max(th as f64 / sh) };
            ((sw * k).round(), (sh * k).round())
        }
    };
    let (w, h) = (w.max(1.0) as u32, h.max(1.0) as u32);
    (w, h, (tw as i32 - w as i32) / 2, (th as i32 - h as i32) / 2)
}

/// Area covered by all monitors.
pub fn bounds(mons: &[Mon]) -> Rect {
    if mons.is_empty() {
        return Rect { x: 0, y: 0, w: 1920, h: 1080 };
    }
    let x0 = mons.iter().map(|m| m.x).min().unwrap();
    let y0 = mons.iter().map(|m| m.y).min().unwrap();
    let x1 = mons.iter().map(|m| m.x + m.w as i32).max().unwrap();
    let y1 = mons.iter().map(|m| m.y + m.h as i32).max().unwrap();
    Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
}

pub fn primary(mons: &[Mon]) -> Mon {
    mons.iter().copied().find(|m| m.primary).or(mons.first().copied()).unwrap_or(Mon { x: 0, y: 0, w: 1920, h: 1080, primary: true })
}

/// The canvas (screen area of the final image) for a layout.
pub fn canvas_rect(mons: &[Mon], layout: Layout) -> Rect {
    match layout {
        Layout::Single => {
            let p = primary(mons);
            Rect { x: p.x, y: p.y, w: p.w as i32, h: p.h as i32 }
        }
        _ => bounds(mons),
    }
}

/// Draws `pic` into the box `r` (canvas coordinates) with the fit mode.
pub fn draw_into(canvas: &mut RgbImage, pic: &DynamicImage, r: Rect, mode: usize) {
    if r.w <= 0 || r.h <= 0 {
        return;
    }
    let (w, h, ox, oy) = fit(pic.width(), pic.height(), r.w as u32, r.h as u32, mode);
    // bars for "fit" / "centre"
    for y in r.y.max(0)..(r.y + r.h).min(canvas.height() as i32) {
        for x in r.x.max(0)..(r.x + r.w).min(canvas.width() as i32) {
            canvas.put_pixel(x as u32, y as u32, Rgb([0, 0, 0]));
        }
    }
    let scaled = if (w, h) == (pic.width(), pic.height()) { pic.to_rgb8() } else { imageops::resize(&pic.to_rgb8(), w, h, FilterType::CatmullRom) };
    for sy in 0..h as i32 {
        let cy = r.y + oy + sy;
        if cy < r.y || cy >= r.y + r.h || cy < 0 || cy >= canvas.height() as i32 {
            continue;
        }
        for sx in 0..w as i32 {
            let cx = r.x + ox + sx;
            if cx < r.x || cx >= r.x + r.w || cx < 0 || cx >= canvas.width() as i32 {
                continue;
            }
            canvas.put_pixel(cx as u32, cy as u32, *scaled.get_pixel(sx as u32, sy as u32));
        }
    }
}

/// Builds the image: pictures[i] go to the monitors (Each), or picture 0 everywhere.
pub fn render(pics: &[DynamicImage], mons: &[Mon], layout: Layout, mode: usize) -> (RgbImage, Rect) {
    let c = canvas_rect(mons, layout);
    let mut canvas = RgbImage::new(c.w.max(1) as u32, c.h.max(1) as u32);
    if pics.is_empty() {
        return (canvas, c);
    }
    match layout {
        Layout::Single | Layout::Span => draw_into(&mut canvas, &pics[0], Rect { x: 0, y: 0, w: c.w, h: c.h }, mode),
        Layout::Each => {
            for (i, m) in mons.iter().enumerate() {
                let r = Rect { x: m.x - c.x, y: m.y - c.y, w: m.w as i32, h: m.h as i32 };
                draw_into(&mut canvas, &pics[i % pics.len()], r, mode);
            }
        }
    }
    (canvas, c)
}

/// Darkens the rectangles (and a soft fading border of `margin` px around them). strength 0..1.
/// Where two areas overlap, the darker one wins (no double-dark strip). The fade is long and smooth,
/// and a tiny dither hides 8-bit steps (no rings or "moire" after JPEG).
pub fn dim(canvas: &mut RgbImage, rects: &[Rect], margin: i32, strength: f32) {
    let (cw, ch) = (canvas.width() as i32, canvas.height() as i32);
    let m = margin.max(1) as f32;
    for r in rects {
        for y in (r.y - margin).max(0)..(r.y + r.h + margin).min(ch) {
            for x in (r.x - margin).max(0)..(r.x + r.w + margin).min(cw) {
                // this pixel is done by the first rectangle whose area contains it
                let first = rects.iter().position(|q| near(q, x, y, margin)).unwrap_or(0);
                if !std::ptr::eq(&rects[first], r) {
                    continue;
                }
                // strongest darkening of all rectangles: gaussian-like fall-off, full inside, ~0 at the margin
                let mut k = 1.0f32;
                for q in rects {
                    let dx = (q.x - x).max(x - (q.x + q.w - 1)).max(0) as f32;
                    let dy = (q.y - y).max(y - (q.y + q.h - 1)).max(0) as f32;
                    let d = (dx * dx + dy * dy).sqrt();
                    if d < m {
                        let t = d / m;
                        k = k.min(1.0 - strength * (-4.5 * t * t).exp() * (1.0 - t));
                    }
                }
                if k >= 1.0 {
                    continue;
                }
                // ordered dither (-0.5..0.5) so the gradient has no visible bands
                let dither = (((x * 7 + y * 13) & 15) as f32 / 15.0) - 0.5;
                let p = canvas.get_pixel_mut(x as u32, y as u32);
                for c in p.0.iter_mut() {
                    *c = (*c as f32 * k + dither).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

fn near(r: &Rect, x: i32, y: i32, margin: i32) -> bool {
    x >= r.x - margin && x < r.x + r.w + margin && y >= r.y - margin && y < r.y + r.h + margin
}

/// Puts a BGRA panel (alpha ignored) on the canvas at (x, y) with transparency and rounded corners.
pub fn blend_panel(canvas: &mut RgbImage, bgra: &[u8], pw: u32, ph: u32, x: i32, y: i32, alpha: f32, radius: u32) {
    let (cw, ch) = (canvas.width() as i32, canvas.height() as i32);
    let rr = radius as f32;
    for py in 0..ph as i32 {
        for px in 0..pw as i32 {
            let (cx, cy) = (x + px, y + py);
            if cx < 0 || cy < 0 || cx >= cw || cy >= ch {
                continue;
            }
            // rounded corners
            let qx = (rr - px as f32 - 0.5).max(px as f32 + 0.5 - (pw as f32 - rr)).max(0.0);
            let qy = (rr - py as f32 - 0.5).max(py as f32 + 0.5 - (ph as f32 - rr)).max(0.0);
            let cover = (rr - (qx * qx + qy * qy).sqrt() + 0.5).clamp(0.0, 1.0);
            let a = alpha * cover;
            if a <= 0.0 {
                continue;
            }
            let i = ((py as u32 * pw + px as u32) * 4) as usize;
            let src = [bgra[i + 2], bgra[i + 1], bgra[i]];
            let p = canvas.get_pixel_mut(cx as u32, cy as u32);
            for k in 0..3 {
                p.0[k] = (p.0[k] as f32 * (1.0 - a) + src[k] as f32 * a).round() as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_modes() {
        // 4:3 picture into 16:9 box
        assert_eq!(fit(400, 300, 1600, 900, 0), (1600, 1200, 0, -150)); // fill: crop top/bottom
        assert_eq!(fit(400, 300, 1600, 900, 1), (1200, 900, 200, 0)); // fit: bars left/right
        assert_eq!(fit(400, 300, 1600, 900, 2), (1600, 900, 0, 0));
        assert_eq!(fit(400, 300, 1600, 900, 3), (400, 300, 600, 300));
    }

    #[test]
    fn layouts() {
        let mons = [
            Mon { x: 0, y: 0, w: 3840, h: 2160, primary: true },
            Mon { x: -1920, y: 500, w: 1920, h: 1080, primary: false },
        ];
        assert_eq!(bounds(&mons), Rect { x: -1920, y: 0, w: 5760, h: 2160 });
        assert_eq!(canvas_rect(&mons, Layout::Single), Rect { x: 0, y: 0, w: 3840, h: 2160 });
        let red = DynamicImage::ImageRgb8(RgbImage::from_pixel(16, 9, Rgb([255, 0, 0])));
        let blue = DynamicImage::ImageRgb8(RgbImage::from_pixel(16, 9, Rgb([0, 0, 255])));
        let small = [Mon { x: 0, y: 0, w: 32, h: 18, primary: true }, Mon { x: 32, y: 0, w: 16, h: 9, primary: false }];
        let (img, r) = render(&[red, blue], &small, Layout::Each, 0);
        assert_eq!((r.w, r.h), (48, 18));
        assert_eq!(img.get_pixel(5, 5), &Rgb([255, 0, 0]));
        assert_eq!(img.get_pixel(40, 4), &Rgb([0, 0, 255]));
        assert_eq!(img.get_pixel(40, 15), &Rgb([0, 0, 0])); // below the small monitor
    }

    #[test]
    fn dim_and_panel() {
        let mut c = RgbImage::from_pixel(100, 100, Rgb([200, 200, 200]));
        dim(&mut c, &[Rect { x: 40, y: 40, w: 20, h: 20 }], 10, 0.5);
        assert!((99..=101).contains(&c.get_pixel(50, 50).0[0]));
        assert_eq!(c.get_pixel(5, 5).0[0], 200);
        let v = c.get_pixel(35, 50).0[0];
        assert!(v > 100 && v < 200);
        // two overlapping areas: the overlap is not darker than the inside of one area
        let mut c = RgbImage::from_pixel(100, 100, Rgb([200, 200, 200]));
        dim(&mut c, &[Rect { x: 10, y: 10, w: 40, h: 40 }, Rect { x: 30, y: 30, w: 40, h: 40 }], 10, 0.5);
        assert!((99..=101).contains(&c.get_pixel(40, 40).0[0]));
        assert!((99..=101).contains(&c.get_pixel(20, 20).0[0]));
        assert!((99..=101).contains(&c.get_pixel(60, 60).0[0]));
        let panel = vec![0u8; 10 * 10 * 4];
        let mut c = RgbImage::from_pixel(20, 20, Rgb([200, 200, 200]));
        blend_panel(&mut c, &panel, 10, 10, 5, 5, 1.0, 3);
        assert_eq!(c.get_pixel(10, 10).0[0], 0);
        assert_eq!(c.get_pixel(5, 5).0[0], 200); // rounded corner stays
    }
}
