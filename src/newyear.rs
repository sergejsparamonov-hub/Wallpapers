//! New Year 2027: when the show runs, the countdown, and the fireworks and snow drawn into a pixel buffer.
//! No Windows calls here (tested on Linux).
//!
//! The show runs from 31.12.2026 00:00 until 02.01.2027 23:59 by the clock of the computer.

use crate::util::{days_from_civil, Rng};

/// Local date and time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Local {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub min: u32,
    pub sec: u32,
}

impl Local {
    fn secs(&self) -> i64 {
        days_from_civil(self.year, self.month, self.day) * 86_400
            + self.hour as i64 * 3600
            + self.min as i64 * 60
            + self.sec as i64
    }
}

fn midnight() -> i64 {
    days_from_civil(2027, 1, 1) * 86_400
}

/// Is this a day of the show (31.12.2026, 1.1.2027, 2.1.2027)?
pub fn active(t: Local) -> bool {
    let d = days_from_civil(t.year, t.month, t.day);
    d >= days_from_civil(2026, 12, 31) && d <= days_from_civil(2027, 1, 2)
}

/// Seconds left until the New Year (None after midnight).
pub fn countdown(t: Local) -> Option<i64> {
    let left = midnight() - t.secs();
    (left > 0).then_some(left)
}

/// The first ten minutes of 2027: many more rockets.
pub fn big_salute(t: Local) -> bool {
    let after = t.secs() - midnight();
    (0..600).contains(&after)
}

/// The first minute and a half of 2027: he comes to say it.
pub fn just_now(t: Local) -> bool {
    (0..90).contains(&(t.secs() - midnight()))
}

/// Text under the title: "05:12:09" before midnight, only the seconds in the last ten.
pub fn countdown_text(left: i64) -> String {
    if left <= 10 {
        left.to_string()
    } else {
        format!("{:02}:{:02}:{:02}", left / 3600, left / 60 % 60, left % 60)
    }
}

/// Test mode (`wallpapers.exe --newyear`): starts 10 seconds before midnight and runs from there.
pub fn test_time(elapsed: i64) -> Local {
    let s = 50 + elapsed.max(0);
    if s < 60 {
        Local { year: 2026, month: 12, day: 31, hour: 23, min: 59, sec: s as u32 }
    } else {
        let a = s - 60;
        Local { year: 2027, month: 1, day: 1, hour: (a / 3600) as u32, min: (a / 60 % 60) as u32, sec: (a % 60) as u32 }
    }
}

/// Is the active window a full-screen program (game, film)? `class` = its window class. The desktop, the taskbar,
/// the Start menu, the task view and our own windows also cover the screen, but are not programs; a window with
/// a title bar is only maximised.
pub fn full_screen_app(class: &str, covers_monitor: bool, title_bar: bool) -> bool {
    const SHELL: [&str; 8] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Windows.UI.Core.CoreWindow",
                              "XamlExplorerHostIslandWindow", "MultitaskingViewFrame", "ForegroundStaging"];
    covers_monitor && !title_bar && !SHELL.contains(&class) && !class.starts_with("Wallpapers")
}

// ---------------------------------------------------------------- fireworks

const COLORS: [(u8, u8, u8); 7] =
    [(255, 200, 60), (255, 90, 90), (90, 200, 255), (130, 255, 140), (220, 130, 255), (255, 255, 255), (255, 215, 0)];

#[derive(Clone, Copy)]
struct Spark {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    /// seconds left
    life: f32,
    full: f32,
    color: (u8, u8, u8),
}

#[derive(Clone, Copy)]
struct Rocket {
    x: f32,
    y: f32,
    vy: f32,
    top: f32,
    color: (u8, u8, u8),
}

#[derive(Clone, Copy)]
struct Flake {
    x: f32,
    y: f32,
    r: i32,
    speed: f32,
    phase: f32,
}

/// Fireworks and snow of one monitor.
pub struct Show {
    w: f32,
    h: f32,
    rng: Rng,
    rockets: Vec<Rocket>,
    sparks: Vec<Spark>,
    flakes: Vec<Flake>,
    wait: f32,
    time: f32,
}

const MAX_SPARKS: usize = 1400;

impl Show {
    pub fn new(w: u32, h: u32, seed: u64) -> Show {
        let mut s = Show {
            w: w.max(1) as f32,
            h: h.max(1) as f32,
            rng: Rng::seeded(seed),
            rockets: Vec::new(),
            sparks: Vec::new(),
            flakes: Vec::new(),
            wait: 0.3,
            time: 0.0,
        };
        let n = (w as usize * h as usize / 16_000).clamp(40, 220);
        for _ in 0..n {
            let f = Flake {
                x: s.random() * s.w,
                y: s.random() * s.h,
                r: 1 + s.rng.below(3) as i32,
                speed: 0.03 + s.random() * 0.05,
                phase: s.random() * 6.28,
            };
            s.flakes.push(f);
        }
        s
    }

    /// 0..1
    fn random(&mut self) -> f32 {
        self.rng.below(10_000) as f32 / 10_000.0
    }

    /// Moves everything `dt` seconds on.
    pub fn step(&mut self, dt: f32, big: bool) {
        self.time += dt;
        self.wait -= dt;
        // all speeds are parts of the screen height, so the show looks the same on every screen
        let g = self.h * 0.12;
        if self.wait <= 0.0 {
            self.wait = if big { 0.12 + self.random() * 0.2 } else { 0.6 + self.random() * 1.1 };
            let r = Rocket {
                x: self.w * (0.08 + self.random() * 0.84),
                y: self.h,
                vy: -self.h * (0.55 + self.random() * 0.2),
                top: self.h * (0.10 + self.random() * 0.35),
                color: COLORS[self.rng.below(COLORS.len())],
            };
            self.rockets.push(r);
        }
        let mut burst = Vec::new();
        for r in &mut self.rockets {
            r.y += r.vy * dt;
            if r.y <= r.top {
                burst.push(*r);
            }
        }
        self.rockets.retain(|r| r.y > r.top);
        for r in burst {
            let n = 70 + self.rng.below(60);
            let size = self.h * (0.12 + self.random() * 0.12);
            for _ in 0..n {
                let a = self.random() * 6.283;
                let v = size * (0.35 + 0.65 * self.random().sqrt());
                let life = 1.2 + self.random() * 1.0;
                self.sparks.push(Spark { x: r.x, y: r.y, vx: a.cos() * v, vy: a.sin() * v, life, full: life, color: r.color });
            }
        }
        let drag = (1.0 - 0.9 * dt).max(0.0);
        for p in &mut self.sparks {
            p.vx *= drag;
            p.vy = p.vy * drag + g * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.life -= dt;
        }
        let (w, h) = (self.w, self.h);
        self.sparks.retain(|p| p.life > 0.0 && p.x >= 0.0 && p.x < w && p.y < h);
        if self.sparks.len() > MAX_SPARKS {
            let extra = self.sparks.len() - MAX_SPARKS;
            self.sparks.drain(..extra);
        }
        for f in &mut self.flakes {
            f.y += f.speed * h * dt;
            f.x += (self.time + f.phase).sin() * h * 0.012 * dt;
            if f.y >= h {
                f.y -= h;
            }
            if f.x < 0.0 {
                f.x += w;
            } else if f.x >= w {
                f.x -= w;
            }
        }
    }

    /// Draws into a w × h buffer of premultiplied BGRA pixels (top row first) that was cleared before.
    /// Every touched rectangle is added to `drawn` (x, y, width, height), so only those need clearing.
    pub fn draw(&self, buf: &mut [u32], drawn: &mut Vec<(i32, i32, i32, i32)>) {
        let (w, h) = (self.w as i32, self.h as i32);
        let unit = (h / 540).max(1);
        for f in &self.flakes {
            dot(buf, w, h, f.x as i32, f.y as i32, f.r * unit, (235, 242, 255), 170, drawn);
        }
        for p in &self.sparks {
            let k = (p.life / p.full).clamp(0.0, 1.0);
            let a = (255.0 * (k * 1.6).min(1.0)) as u32;
            // a short tail behind the spark
            dot(buf, w, h, (p.x - p.vx * 0.06) as i32, (p.y - p.vy * 0.06) as i32, unit, p.color, a / 3, drawn);
            dot(buf, w, h, (p.x - p.vx * 0.03) as i32, (p.y - p.vy * 0.03) as i32, unit, p.color, a * 2 / 3, drawn);
            dot(buf, w, h, p.x as i32, p.y as i32, unit * 2, p.color, a, drawn);
        }
        for r in &self.rockets {
            for i in 0..6 {
                let y = r.y as i32 + i * 4 * unit;
                dot(buf, w, h, r.x as i32, y, unit * 2, r.color, 255 - i as u32 * 40, drawn);
            }
        }
    }
}

/// Puts `color` with opacity `a` (0..255) over one premultiplied pixel.
pub fn over(dst: u32, color: (u8, u8, u8), a: u32) -> u32 {
    let a = a.min(255);
    let inv = 255 - a;
    let ch = |shift: u32, src: u32| (src * a + ((dst >> shift) & 0xff) * inv) / 255;
    let alpha = a + ((dst >> 24) & 0xff) * inv / 255;
    ch(0, color.2 as u32) | ch(8, color.1 as u32) << 8 | ch(16, color.0 as u32) << 16 | alpha.min(255) << 24
}

/// A rectangle of pixels: x, y, width, height.
pub type Area = (i32, i32, i32, i32);

/// A small round dot.
#[allow(clippy::too_many_arguments)]
pub fn dot(buf: &mut [u32], w: i32, h: i32, cx: i32, cy: i32, r: i32, color: (u8, u8, u8), a: u32, drawn: &mut Vec<(i32, i32, i32, i32)>) {
    let r = r.max(1);
    let (x0, y0) = ((cx - r).max(0), (cy - r).max(0));
    let (x1, y1) = ((cx + r + 1).min(w), (cy + r + 1).min(h));
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let rr = r * r + r;
    for y in y0..y1 {
        for x in x0..x1 {
            let d = (x - cx) * (x - cx) + (y - cy) * (y - cy);
            if d <= rr {
                // softer towards the edge
                let edge = if d * 2 > rr { a / 2 } else { a };
                let i = (y * w + x) as usize;
                buf[i] = over(buf[i], color, edge);
            }
        }
    }
    drawn.push((x0, y0, x1 - x0, y1 - y0));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(year: i64, month: u32, day: u32, hour: u32, min: u32, sec: u32) -> Local {
        Local { year, month, day, hour, min, sec }
    }

    #[test]
    fn period() {
        assert!(!active(at(2026, 12, 30, 23, 59, 59)));
        assert!(active(at(2026, 12, 31, 0, 0, 0)));
        assert!(active(at(2027, 1, 2, 23, 59, 59)));
        assert!(!active(at(2027, 1, 3, 0, 0, 0)));
        assert!(!active(at(2027, 12, 31, 12, 0, 0)));
    }

    #[test]
    fn count_down_to_midnight() {
        assert_eq!(countdown(at(2026, 12, 31, 0, 0, 0)), Some(86_400));
        assert_eq!(countdown(at(2026, 12, 31, 23, 59, 59)), Some(1));
        assert_eq!(countdown(at(2027, 1, 1, 0, 0, 0)), None);
        assert_eq!(countdown_text(18_729), "05:12:09");
        assert_eq!(countdown_text(7), "7");
        assert!(big_salute(at(2027, 1, 1, 0, 0, 0)));
        assert!(just_now(at(2027, 1, 1, 0, 1, 0)));
        assert!(!just_now(at(2026, 12, 31, 23, 59, 59)));
        assert!(!just_now(at(2027, 1, 1, 0, 2, 0)));
        assert!(!big_salute(at(2027, 1, 1, 0, 10, 0)));
        assert!(!big_salute(at(2026, 12, 31, 23, 59, 59)));
    }

    #[test]
    fn test_mode_crosses_midnight() {
        assert_eq!(countdown(test_time(0)), Some(10));
        assert_eq!(countdown(test_time(10)), None);
        assert!(active(test_time(120)));
        assert_eq!(test_time(75).min, 1);
    }

    #[test]
    fn show_stays_on_the_screen() {
        let (w, h) = (320u32, 200u32);
        let mut s = Show::new(w, h, 7);
        let mut buf = vec![0u32; (w * h) as usize];
        let mut drawn = Vec::new();
        let mut sparks_seen = false;
        for i in 0..400 {
            s.step(0.05, i > 200);
            drawn.clear();
            s.draw(&mut buf, &mut drawn);
            sparks_seen |= !s.sparks.is_empty();
            assert!(s.sparks.len() <= MAX_SPARKS);
            for &(x, y, dw, dh) in &drawn {
                assert!(x >= 0 && y >= 0 && x + dw <= w as i32 && y + dh <= h as i32);
            }
        }
        assert!(sparks_seen);
    }

    #[test]
    fn show_runs_on_an_empty_desktop() {
        for shell in ["Progman", "WorkerW", "Shell_TrayWnd", "Windows.UI.Core.CoreWindow", "WallpapersNewYear"] {
            assert!(!full_screen_app(shell, true, false), "{shell}");
        }
        assert!(full_screen_app("UnityWndClass", true, false));
        assert!(!full_screen_app("Notepad", true, true)); // maximised
        assert!(!full_screen_app("Notepad", false, true));
    }

    #[test]
    fn blending() {
        assert_eq!(over(0, (255, 0, 0), 255), 0xffff0000);
        assert_eq!(over(0, (255, 255, 255), 0), 0);
        // half opaque over nothing: premultiplied
        assert_eq!(over(0, (255, 255, 255), 128), 0x80808080);
    }
}
