//! The figure that walks through the New Year show: he waves, builds a snowman, does a backflip, runs after a tree and
//! flies over with a sleigh. Ported from our own FamilyPhoto site (winter.js); the pictures are in res/newyear_figures.png.
//! No Windows calls here (tested on Linux): the caller draws the text of the speech bubble.
//!
//! All lengths are in units `u` (one CSS pixel of the site), so he looks the same on every screen.

use crate::newyear::{dot, Area};
use crate::util::Rng;
use std::collections::VecDeque;

const SHEET: &[u8] = include_bytes!("../res/newyear_figures.png");
/// The sheet: cells of 270 × 200 units, two pixels per unit, eight in a row; the feet are at (135, 190) of a cell.
const CELL: (u32, u32) = (540, 400);
const FOOT: (f32, f32) = (270.0, 380.0);
const CELLS: usize = 47;

// cells of the sheet
const WALK: usize = 0; // 8 phases
const STAND: usize = 8;
const WAVE: usize = 9; // 3
const BEND: usize = 12;
const PUSH: usize = 13; // 2
const TUCK: usize = 15;
const BARE: usize = 16; // without the hat
const TREE_DIM: usize = 17;
const TREE_LIT: usize = 18; // 3
const BALL: usize = 21; // 3 sizes
const MAN: usize = 24;
const MAN_HAT: usize = 25;
const MAN_ANGRY: usize = 26;
const SLEIGH: usize = 27; // 2
const GIFT: usize = 29; // 3
const MAIDEN: usize = 32; // standing, arm out, arm out with the beard, standing with the beard
const MISTLE: usize = 36; // Santa with mistletoe: standing, 4 phases of walking
const SHAVED: usize = 41; // without the beard: standing, 4 phases of walking
const ICE: usize = 46;

/// One picture: premultiplied RGBA; (ox, oy) = where the feet are.
struct Sprite {
    px: Vec<[u8; 4]>,
    w: i32,
    h: i32,
    ox: f32,
    oy: f32,
}

/// Cuts the sheet into pictures of the right size for this screen.
fn load(u: f32) -> Option<Vec<Sprite>> {
    let sheet = image::load_from_memory(SHEET).ok()?.into_rgba8();
    let mut out = Vec::with_capacity(CELLS);
    for i in 0..CELLS as u32 {
        let (cx, cy) = (i % 8 * CELL.0, i / 8 * CELL.1);
        if cx + CELL.0 > sheet.width() || cy + CELL.1 > sheet.height() {
            return None;
        }
        // only the part that is not empty
        let (mut x0, mut y0, mut x1, mut y1) = (CELL.0, CELL.1, 0, 0);
        for y in 0..CELL.1 {
            for x in 0..CELL.0 {
                if sheet.get_pixel(cx + x, cy + y)[3] > 0 {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x + 1);
                    y1 = y1.max(y + 1);
                }
            }
        }
        if x0 >= x1 {
            return None;
        }
        let mut part = image::imageops::crop_imm(&sheet, cx + x0, cy + y0, x1 - x0, y1 - y0).to_image();
        for p in part.pixels_mut() {
            let a = p[3] as u32;
            for c in 0..3 {
                p[c] = (p[c] as u32 * a / 255) as u8;
            }
        }
        let k = u / 2.0;
        let (w, h) = (((x1 - x0) as f32 * k).round().max(1.0), ((y1 - y0) as f32 * k).round().max(1.0));
        let small = image::imageops::resize(&part, w as u32, h as u32, image::imageops::FilterType::Triangle);
        out.push(Sprite {
            px: small.pixels().map(|p| p.0).collect(),
            w: w as i32,
            h: h as i32,
            ox: (FOOT.0 - x0 as f32) * k,
            oy: (FOOT.1 - y0 as f32) * k,
        });
    }
    Some(out)
}

/// How a picture is put on the screen: feet at (x, y), turned by `rot` degrees round a point `pivot` pixels above the feet.
#[derive(Clone, Copy)]
struct Put {
    x: f32,
    y: f32,
    rot: f32,
    pivot: f32,
    sx: f32,
    sy: f32,
    alpha: f32,
}

impl Put {
    fn at(x: f32, y: f32) -> Put {
        Put { x, y, rot: 0.0, pivot: 0.0, sx: 1.0, sy: 1.0, alpha: 1.0 }
    }
}

fn blit(buf: &mut [u32], w: i32, h: i32, s: &Sprite, p: Put, drawn: &mut Vec<Area>) {
    if p.sx.abs() < 0.01 || p.sy.abs() < 0.01 {
        return;
    }
    let (sin, cos) = p.rot.to_radians().sin_cos();
    let (cx, cy) = (p.x, p.y - p.pivot);
    // the corners on the screen
    let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (qx, qy) in [(0.0, 0.0), (s.w as f32, 0.0), (0.0, s.h as f32), (s.w as f32, s.h as f32)] {
        let (vx, vy) = ((qx - s.ox) * p.sx, (qy - s.oy + p.pivot) * p.sy);
        let (x, y) = (cx + vx * cos - vy * sin, cy + vx * sin + vy * cos);
        l = l.min(x);
        r = r.max(x);
        t = t.min(y);
        b = b.max(y);
    }
    let (x0, y0) = ((l.floor() as i32 - 1).max(0), (t.floor() as i32 - 1).max(0));
    let (x1, y1) = ((r.ceil() as i32 + 1).min(w), (b.ceil() as i32 + 1).min(h));
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let get = |x: i32, y: i32, c: usize| -> f32 {
        if x < 0 || y < 0 || x >= s.w || y >= s.h { 0.0 } else { s.px[(y * s.w + x) as usize][c] as f32 }
    };
    for y in y0..y1 {
        for x in x0..x1 {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let qx = (dx * cos + dy * sin) / p.sx + s.ox - 0.5;
            let qy = (dy * cos - dx * sin) / p.sy + s.oy - p.pivot - 0.5;
            if qx <= -1.0 || qy <= -1.0 || qx >= s.w as f32 || qy >= s.h as f32 {
                continue;
            }
            let (ix, iy) = (qx.floor() as i32, qy.floor() as i32);
            let (fx, fy) = (qx - ix as f32, qy - iy as f32);
            let ch = |c: usize| {
                let top = get(ix, iy, c) * (1.0 - fx) + get(ix + 1, iy, c) * fx;
                let low = get(ix, iy + 1, c) * (1.0 - fx) + get(ix + 1, iy + 1, c) * fx;
                (top * (1.0 - fy) + low * fy) * p.alpha
            };
            let a = ch(3);
            if a < 0.5 {
                continue;
            }
            let i = (y * w + x) as usize;
            let d = buf[i];
            let mix = |c: f32, shift: u32| (c + ((d >> shift) & 0xff) as f32 * (1.0 - a / 255.0) + 0.5).min(255.0) as u32;
            buf[i] = mix(ch(2), 0) | mix(ch(1), 8) << 8 | mix(ch(0), 16) << 16 | mix(a, 24) << 24;
        }
    }
    drawn.push((x0, y0, x1 - x0, y1 - y0));
}

/// What is said, by whom.
#[derive(Clone, Copy, PartialEq)]
enum Who {
    Santa,
    Man,
    Sleigh,
    Maiden,
}

/// A speech bubble for the caller: the tip is at (x, y); `below`: the bubble hangs under the tip.
pub struct Bubble {
    pub text: &'static str,
    pub x: i32,
    pub y: i32,
    pub below: bool,
    /// the box stands this much to the left of the tip (so it does not hide the snowman's hat)
    pub left: i32,
}

const HI: &str = "Хо-хо… гм. Зі святами.";
const PHOTOS: &str = "Непогані фото. Мої кращі.";
const SNOWMAN: &str = "Сніговик! Красень, увесь у мене.";
const MINE: &str = "Хоча ні, шапка моя.";
const HEY: &str = "Гей! Шапку віддай!";
const WATCH: &str = "Дивись, як умію!";
const TA_DA: &str = "Та-дам!";
const OUCH: &str = "Ой… ніхто не бачив.";
const TREE_STOP: &str = "Стій! Ялинко, до ноги!";
const TREE_STAR: &str = "Отак. Тепер Новий рік.";
const TREE_GONE: &str = "…Ну й скачи.";
const NEW_YEAR: &str = "З Новим роком. Кхе-кхе.";
const MAIDEN_HI: &str = "Снігуронько! Дивись, омела!";
const COOL: &str = "Охолонь, дідусю.";
const BRR: &str = "Б-р-р… Це був флірт.";
const BEARD: &str = "Ха! Борода ж несправжня!";
const BEARD_BACK: &str = "Віддай! Без неї я просто дядько!";
const DEER: &str = "Олене, куди ти кермуєш?!";
const PRESENT: &str = "Це не тобі. Гаразд, тобі.";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Pose {
    Stand,
    Wave,
    Bend,
    Bare,
}

#[derive(Clone, Copy)]
enum Step {
    /// to x, running?
    Walk(f32, bool),
    Hold(Pose, f32),
    Say(&'static str, f32, Pose),
    /// the snowman speaks
    ManSay(&'static str, f32),
    /// degrees, seconds
    Flip(f32, f32),
    Fall(f32),
    /// rolls the big ball; the snowman will stand at x
    Roll(f32),
    /// puts a smaller ball on top (1, 2)
    Ball(usize),
    Look(usize),
    /// he runs off, the snowman hops after him
    ManChase,
    /// the tree falls from the sky, he runs after it until it stands
    TreeDrop,
    /// to the tree
    ToTree,
    TreeLight,
    /// it jumps over his head and away
    TreeOff,
    Fly,
    /// she walks in to x, he to his place
    MaidenIn(f32),
    MaidenSay(&'static str, f32),
    /// her arm goes out
    Cast(f32),
    /// what happens to him then
    Dress(Look),
    /// she throws a snowball
    Snowball,
    /// she goes (running?), nobody waits for her
    MaidenGo(bool),
    MaidenGone,
    /// the ice shakes and breaks
    Thaw,
}

/// How he looks now.
#[derive(Clone, Copy, PartialEq)]
enum Look {
    Normal,
    Mistletoe,
    Shaved,
    Frozen,
}

struct Maiden {
    x: f32,
    to: f32,
    speed: f32,
    back: bool,
    cast: bool,
    beard: bool,
}

#[derive(Clone, Copy)]
enum Trick {
    Hello,
    Snowman,
    Stunt,
    Tree,
    Sleigh,
    /// Snegurochka; 0 = ice, 1 = the beard, 2 = a snowball
    Maiden(usize),
}

/// Something that bounces: the tree or a present. (x, y) = its foot.
#[derive(Clone, Copy)]
struct Body {
    cell: usize,
    half: f32,
    tall: f32,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    rot: f32,
    spin: f32,
    squash: f32,
    /// seconds it has been standing still
    rest: f32,
}

struct Man {
    x: f32,
    y: f32,
    balls: usize,
    /// 0..1: the last ball is on its way
    fly: f32,
    /// the finished snowman (cell), 0 = still being built
    look: usize,
}

struct Bit {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    color: (u8, u8, u8),
}

pub struct Santa {
    w: f32,
    h: f32,
    floor: f32,
    u: f32,
    rng: Rng,
    art: Vec<Sprite>,
    steps: VecDeque<Step>,
    /// seconds in this step, and where he was at its start
    t: f32,
    from: f32,
    time: f32,
    /// seconds until the next trick
    wait: f32,
    bag: Vec<Trick>,
    greeted: bool,
    x: f32,
    back: bool,
    cell: usize,
    rot: f32,
    lift: f32,
    pivot: f32,
    say: Option<(Who, &'static str, f32)>,
    man: Option<Man>,
    maiden: Option<Maiden>,
    look: Look,
    snowball: Option<(f32, f32)>,
    first: bool,
    tree: Option<Body>,
    lit: bool,
    sleigh: Option<(f32, f32, f32)>,
    gifts: Vec<Body>,
    dropped: usize,
    bits: Vec<Bit>,
}

impl Santa {
    /// `floor`: the y where he walks (the top of the taskbar).
    pub fn new(w: u32, h: u32, floor: i32, seed: u64) -> Option<Santa> {
        let u = (h as f32 / 1080.0 * 1.15).max(0.4);
        let mut s = Santa {
            w: w as f32,
            h: h as f32,
            floor: floor as f32 - 3.0 * u,
            u,
            rng: Rng::seeded(seed),
            art: load(u)?,
            steps: VecDeque::new(),
            t: 0.0,
            from: 0.0,
            time: 0.0,
            wait: 2.5,
            bag: Vec::new(),
            greeted: false,
            x: 0.0,
            back: false,
            cell: STAND,
            rot: 0.0,
            lift: 0.0,
            pivot: 0.0,
            say: None,
            man: None,
            maiden: None,
            look: Look::Normal,
            snowball: None,
            first: true,
            tree: None,
            lit: false,
            sleigh: None,
            gifts: Vec::new(),
            dropped: 0,
            bits: Vec::new(),
        };
        s.x = s.left();
        Some(s)
    }

    fn left(&self) -> f32 {
        -110.0 * self.u
    }

    fn right(&self) -> f32 {
        self.w + 110.0 * self.u
    }

    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.rng.below(10_000) as f32 / 10_000.0
    }

    /// Moves everything `dt` seconds on. `new_year`: midnight was just now, so he comes to say so.
    pub fn step(&mut self, dt: f32, new_year: bool) {
        self.time += dt;
        if let Some((who, text, left)) = self.say {
            self.say = (left > dt).then_some((who, text, left - dt));
        }
        let g = 500.0 * self.u;
        for b in &mut self.bits {
            b.vy += g * dt;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            b.life -= dt;
        }
        self.bits.retain(|b| b.life > 0.0);

        let edge = self.right() + 1.0;
        if let Some(m) = &mut self.maiden {
            let d = m.to - m.x;
            let most = m.speed * self.u * dt;
            if d.abs() <= most {
                m.x = m.to;
            } else {
                m.back = d < 0.0;
                m.x += most * d.signum();
            }
            if m.to >= edge && m.x >= edge {
                self.maiden = None;
            }
        }

        let Some(step) = self.steps.front().copied() else {
            self.wait -= dt;
            if new_year && !self.greeted {
                self.greeted = true;
                self.start_greeting();
            } else if self.wait <= 0.0 {
                self.next_trick();
            }
            return;
        };
        self.t += dt;
        if self.play(step, dt) {
            self.steps.pop_front();
            self.begin();
            if self.steps.is_empty() {
                // off the stage
                self.x = self.left();
                self.man = None;
                self.maiden = None;
                self.look = Look::Normal;
                self.tree = None;
                self.sleigh = None;
                self.wait = self.between(6.0, 14.0);
            }
        }
    }

    fn begin(&mut self) {
        self.t = 0.0;
        self.from = self.x;
        self.stand(STAND);
    }

    fn stand(&mut self, cell: usize) {
        self.cell = cell;
        self.rot = 0.0;
        self.lift = 0.0;
        self.pivot = 14.0 * self.u;
    }

    fn next_trick(&mut self) {
        if self.bag.is_empty() {
            // every trick once, in a new order
            let mut all = vec![Trick::Hello, Trick::Snowman, Trick::Stunt, Trick::Tree, Trick::Sleigh];
            if !self.first {
                all.push(Trick::Maiden(self.rng.below(3)));
            }
            while !all.is_empty() {
                let i = self.rng.below(all.len());
                self.bag.push(all.swap_remove(i));
            }
            if self.first {
                // the show opens with her
                self.first = false;
                self.bag.push(Trick::Maiden(self.rng.below(3)));
            }
        }
        if let Some(t) = self.bag.pop() {
            self.start(t);
        }
    }

    fn start_greeting(&mut self) {
        let spot = self.w * 0.12;
        self.go(vec![
            Step::Walk(spot, false),
            Step::Say(NEW_YEAR, 3.5, Pose::Wave),
            Step::Flip(-360.0, 1.0),
            Step::Say(TA_DA, 2.0, Pose::Wave),
            Step::Walk(self.left(), false),
        ]);
    }

    fn start(&mut self, trick: Trick) {
        // he stops at the sides: the greeting and the countdown are in the middle
        let (w, u, left, right) = (self.w, self.u, self.left(), self.right());
        let steps = match trick {
            Trick::Hello => {
                let text = if self.rng.below(2) == 0 { HI } else { PHOTOS };
                vec![Step::Walk(w * 0.12, false), Step::Say(text, 2.6, Pose::Wave), Step::Walk(right, false)]
            }
            Trick::Stunt => {
                let mut s = vec![Step::Walk(w * 0.12, false), Step::Say(WATCH, 1.6, Pose::Stand)];
                if self.rng.below(10) < 6 {
                    s.extend([Step::Flip(-360.0, 1.0), Step::Say(TA_DA, 1.8, Pose::Wave)]);
                } else {
                    s.extend([Step::Flip(-200.0, 0.8), Step::Fall(1.8), Step::Say(OUCH, 2.0, Pose::Stand)]);
                }
                s.push(Step::Walk(right, false));
                s
            }
            Trick::Snowman => {
                let spot = w * 0.87;
                vec![
                    Step::Walk(spot - 300.0 * u, false),
                    Step::Roll(spot),
                    Step::Hold(Pose::Bend, 0.5),
                    Step::Ball(1),
                    Step::Hold(Pose::Bend, 0.5),
                    Step::Ball(2),
                    Step::Hold(Pose::Stand, 0.4),
                    Step::Look(MAN),
                    Step::Hold(Pose::Stand, 0.6),
                    Step::Look(MAN_HAT),
                    Step::Say(SNOWMAN, 2.6, Pose::Bare),
                    Step::Hold(Pose::Bare, 0.5),
                    Step::Look(MAN),
                    Step::Say(MINE, 1.7, Pose::Stand),
                    Step::Look(MAN_ANGRY),
                    Step::ManSay(HEY, 1.5),
                    Step::ManChase,
                ]
            }
            Trick::Tree => vec![
                Step::TreeDrop,
                Step::ToTree,
                Step::Hold(Pose::Bend, 0.6),
                Step::TreeLight,
                Step::Say(TREE_STAR, 2.6, Pose::Stand),
                Step::Hold(Pose::Stand, 0.6),
                Step::TreeOff,
                Step::Say(TREE_GONE, 1.8, Pose::Stand),
                Step::Walk(left, false),
            ],
            Trick::Sleigh => vec![Step::Fly],
            Trick::Maiden(end) => {
                let her = w * 0.8;
                let mut s = vec![
                    Step::MaidenIn(her),
                    Step::Dress(Look::Mistletoe),
                    Step::Say(MAIDEN_HI, 2.2, Pose::Stand),
                    Step::Walk(her - 66.0 * u, true),
                    Step::Cast(0.35),
                ];
                match end {
                    0 => s.extend([
                        Step::Dress(Look::Frozen),
                        Step::MaidenSay(COOL, 2.0),
                        Step::MaidenGo(false),
                        Step::Hold(Pose::Stand, 1.2),
                        Step::Thaw,
                        Step::Say(BRR, 2.2, Pose::Stand),
                        Step::Walk(left, false),
                    ]),
                    1 => s.extend([
                        Step::Dress(Look::Shaved),
                        Step::MaidenSay(BEARD, 2.2),
                        Step::MaidenGo(true),
                        Step::Say(BEARD_BACK, 2.4, Pose::Stand),
                        Step::Walk(right, true),
                    ]),
                    _ => s.extend([
                        Step::Dress(Look::Normal),
                        Step::Snowball,
                        Step::Fall(1.6),
                        Step::MaidenSay(COOL, 2.0),
                        Step::MaidenGo(false),
                        Step::Say(OUCH, 2.0, Pose::Stand),
                        Step::Walk(left, false),
                    ]),
                }
                s.push(Step::MaidenGone);
                s
            }
        };
        self.go(steps);
    }

    fn go(&mut self, steps: Vec<Step>) {
        self.steps = steps.into();
        self.begin();
    }

    /// Legs and arms while he moves to the left or right.
    fn stride(&mut self, run: bool) {
        let period = if run { 0.44 } else { 1.0 };
        let phase = (self.time / period).fract();
        self.cell = WALK + (phase * 8.0) as usize % 8;
        let sway = (phase * 6.283).sin();
        let side = if self.back { -1.0 } else { 1.0 };
        self.rot = if run { side * (10.0 + 2.0 * sway) } else { 4.0 * sway };
        self.lift = (if run { 9.0 } else { 5.0 }) * (0.5 + 0.5 * sway) * self.u;
        self.pivot = 14.0 * self.u;
    }

    /// Moves him towards `to`; true = there.
    fn walk(&mut self, to: f32, speed: f32, dt: f32) -> bool {
        let d = to - self.x;
        let most = speed * self.u * dt;
        if d.abs() <= most {
            self.x = to;
            return true;
        }
        self.back = d < 0.0;
        self.x += most * d.signum();
        self.stride(speed > 300.0);
        false
    }

    fn pose(&mut self, p: Pose) {
        let cell = match p {
            Pose::Stand => STAND,
            Pose::Bend => BEND,
            Pose::Bare => BARE,
            // up and down
            Pose::Wave => WAVE + [0, 1, 2, 1][(self.time / 0.12) as usize % 4],
        };
        self.stand(cell);
    }

    /// He falls on his back, lies, gets up. `k` = 0..1.
    fn fallen(&mut self, k: f32) {
        self.stand(STAND);
        let down = if k < 0.2 { k / 0.2 } else if k < 0.8 { 1.0 } else { ((1.0 - k) / 0.2).max(0.0) };
        self.rot = -90.0 * down * if self.back { -1.0 } else { 1.0 };
        self.lift = 18.0 * self.u * down;
    }

    /// One moment of a step; true = the step is over.
    fn play(&mut self, step: Step, dt: f32) -> bool {
        let u = self.u;
        match step {
            Step::Walk(to, run) => self.walk(to, if run { 560.0 } else { 240.0 }, dt),
            Step::Hold(p, secs) => {
                self.pose(p);
                self.t >= secs
            }
            Step::Say(text, secs, p) => {
                self.pose(p);
                self.say = Some((Who::Santa, text, 0.1));
                self.t >= secs
            }
            Step::ManSay(text, secs) => {
                self.pose(Pose::Stand);
                self.say = Some((Who::Man, text, 0.1));
                self.t >= secs
            }
            Step::Flip(deg, secs) => {
                let k = (self.t / secs).min(1.0);
                self.stand(TUCK);
                self.pivot = 60.0 * u;
                self.rot = deg * k;
                self.lift = 150.0 * u * 4.0 * k * (1.0 - k);
                k >= 1.0
            }
            Step::Fall(secs) => {
                let k = self.t / secs;
                self.fallen(k.max(0.15));
                k >= 1.0
            }
            Step::Roll(spot) => {
                let k = (self.t / 2.2).min(1.0);
                self.back = false;
                self.x = self.from + (spot - 105.0 * u - self.from) * k;
                self.stand(PUSH + (self.t / 0.25) as usize % 2);
                self.man = Some(Man { x: spot, y: self.floor, balls: 1, fly: k, look: 0 });
                k >= 1.0
            }
            Step::Ball(n) => {
                let k = (self.t / 0.6).min(1.0);
                self.pose(Pose::Stand);
                if let Some(m) = &mut self.man {
                    m.balls = n + 1;
                    m.fly = k;
                }
                k >= 1.0
            }
            Step::Look(cell) => {
                if let Some(m) = &mut self.man {
                    m.look = cell;
                }
                // his own hat is on the snowman
                self.stand(if cell == MAN_HAT { BARE } else { STAND });
                true
            }
            Step::ManChase => {
                let gone = self.walk(self.right() + 60.0 * u, 560.0, dt);
                let (t, floor, edge) = (self.t - 0.2, self.floor, self.w + 60.0 * u);
                let Some(m) = &mut self.man else { return gone };
                if t > 0.0 {
                    m.x += 150.0 * u * dt;
                    m.y = floor - 40.0 * u * (t / 0.6 * 3.1416).sin().abs();
                }
                gone && m.x > edge
            }
            Step::TreeDrop => self.tree_drop(dt),
            Step::ToTree => {
                let to = self.tree.map(|t| (t.x - 90.0 * u).max(30.0 * u)).unwrap_or(self.x);
                let there = self.walk(to, 240.0, dt);
                if there {
                    self.back = false;
                }
                there
            }
            Step::TreeLight => {
                self.lit = true;
                if let Some(t) = self.tree {
                    self.burst(t.x, t.y - 120.0 * u, 18, false);
                }
                true
            }
            Step::TreeOff => {
                let Some(mut t) = self.tree else { return true };
                if self.t <= dt * 1.5 {
                    // over his head
                    (t.vy, t.vx) = (-1250.0 * u, -380.0 * u);
                    t.spin -= 360.0;
                }
                if self.t < 1.75 {
                    self.bounce(&mut t, dt, 0, true);
                } else {
                    // and away
                    t.vx = t.vx.max(600.0 * u);
                    self.bounce(&mut t, dt, 1, true);
                }
                if self.t > 0.45 && self.t < 1.85 {
                    self.fallen((self.t - 0.45) / 1.4);
                } else {
                    self.stand(STAND);
                }
                let gone = t.x > self.w + 100.0 * u && self.t > 1.85;
                self.tree = (!gone).then_some(t);
                gone
            }
            Step::Fly => self.fly(dt),
            Step::MaidenIn(her) => {
                if self.t <= dt * 1.5 {
                    self.maiden = Some(Maiden { x: self.right(), to: her, speed: 240.0, back: true, cast: false, beard: false });
                }
                let there = self.walk(self.w * 0.12, 240.0, dt);
                if there {
                    self.stand(STAND);
                }
                there && self.maiden.as_ref().map_or(true, |m| m.x == her)
            }
            Step::MaidenSay(text, secs) => {
                self.pose(Pose::Stand);
                self.say = Some((Who::Maiden, text, 0.1));
                self.t >= secs
            }
            Step::Cast(secs) => {
                self.pose(Pose::Stand);
                if let Some(m) = &mut self.maiden {
                    m.cast = true;
                }
                self.t >= secs
            }
            Step::Dress(look) => {
                self.look = look;
                self.stand(STAND);
                if look == Look::Frozen {
                    self.burst(self.x, self.floor - 80.0 * u, 26, true);
                }
                if let Some(m) = &mut self.maiden {
                    m.beard = look == Look::Shaved;
                    // for the snowball the arm stays out
                    m.cast &= look != Look::Frozen;
                }
                true
            }
            Step::Snowball => {
                self.pose(Pose::Stand);
                let k = (self.t / 0.24).min(1.0);
                let from = self.maiden.as_ref().map_or(self.x, |m| m.x) - 36.0 * u;
                self.snowball = Some((from + (self.x + 8.0 * u - from) * k, self.floor - (72.0 + 16.0 * k) * u));
                if k >= 1.0 {
                    self.snowball = None;
                    self.burst(self.x, self.floor - 88.0 * u, 20, true);
                    if let Some(m) = &mut self.maiden {
                        m.cast = false;
                    }
                }
                k >= 1.0
            }
            Step::MaidenGo(run) => {
                let to = self.right() + 2.0;
                if let Some(m) = &mut self.maiden {
                    m.to = to;
                    m.speed = if run { 560.0 } else { 240.0 };
                    m.cast = false;
                }
                true
            }
            Step::MaidenGone => {
                self.stand(STAND);
                self.maiden.is_none()
            }
            Step::Thaw => {
                self.stand(STAND);
                self.rot = (self.t * 40.0).sin() * 2.5;
                let over = self.t >= 1.0;
                if over {
                    self.look = Look::Normal;
                    self.burst(self.x, self.floor - 70.0 * u, 30, true);
                }
                over
            }
        }
    }

    fn tree_drop(&mut self, dt: f32) -> bool {
        let u = self.u;
        let mut t = match self.tree {
            Some(t) => t,
            None => {
                self.lit = false;
                let (x, vx) = (self.between(0.3, 0.7) * self.w, self.between(-400.0, 400.0) * u);
                Body { cell: TREE_DIM, half: 45.0 * u, tall: 126.0 * u, x, y: -10.0 * u, vx, vy: 0.0, rot: 0.0, spin: 0.0, squash: 0.0, rest: 0.0 }
            }
        };
        self.bounce(&mut t, dt, if self.t < 7.0 { 2 } else { 0 }, false);
        if self.t > 0.9 && self.t < 3.2 {
            self.say = Some((Who::Santa, TREE_STOP, 0.1));
        }
        // he runs after it
        let to = (t.x - 90.0 * u).clamp(30.0 * u, self.w - 60.0 * u);
        if self.walk(to, 470.0, dt) {
            self.stand(STAND);
        }
        let done = t.rest > 0.2 || self.t > 25.0;
        if done {
            (t.y, t.rot, t.spin, t.squash) = (self.floor, 0.0, 0.0, 0.0);
        }
        self.tree = Some(t);
        done
    }

    /// The sleigh crosses the sky and drops three presents; each bounces and bursts into confetti.
    fn fly(&mut self, dt: f32) -> bool {
        let (u, w, h) = (self.u, self.w, self.h);
        if self.t <= dt * 1.5 {
            self.dropped = 0;
            self.gifts.clear();
        }
        let k = self.t / 9.0;
        if k < 1.0 {
            let a = k * 8.0 * 1.3;
            let (x, y) = (-140.0 * u + (w + 280.0 * u) * k, h * 0.12 + a.sin() * h * 0.05 + 99.0 * u);
            self.sleigh = Some((x, y, a.cos() * 5.0));
            if self.dropped < 3 && k >= [0.3, 0.5, 0.7][self.dropped] {
                let (vx, vy) = (self.between(80.0, 240.0) * u, self.between(-200.0, 0.0) * u);
                self.gifts.push(Body { cell: GIFT + self.dropped, half: 15.0 * u, tall: 30.0 * u, x: x - 80.0 * u, y, vx, vy,
                                       rot: 0.0, spin: 0.0, squash: 0.0, rest: 0.0 });
                self.dropped += 1;
            }
            let text = if (0.18..0.40).contains(&k) { Some(DEER) } else if (0.5..0.72).contains(&k) { Some(PRESENT) } else { None };
            if let Some(text) = text {
                self.say = Some((Who::Sleigh, text, 0.1));
            }
        } else {
            self.sleigh = None;
        }
        let mut gifts = std::mem::take(&mut self.gifts);
        for g in &mut gifts {
            self.bounce(g, dt, 0, false);
            if g.rest > 0.5 {
                self.burst(g.x, g.y - 20.0 * u, 26, false);
            }
        }
        gifts.retain(|g| g.rest <= 0.5);
        self.gifts = gifts;
        k >= 1.0 && (self.gifts.is_empty() || self.t > 25.0)
    }

    fn burst(&mut self, x: f32, y: f32, n: usize, snow: bool) {
        const C: [(u8, u8, u8); 5] = [(255, 213, 74), (255, 122, 89), (127, 211, 255), (255, 95, 162), (140, 255, 138)];
        for i in 0..n {
            let a = i as f32 / n as f32 * 6.283;
            let v = self.between(90.0, 230.0) * self.u;
            let life = self.between(0.7, 1.3);
            self.bits.push(Bit { x, y, vx: a.cos() * v, vy: a.sin() * v - 120.0 * self.u, life, color: if snow { (225, 240, 255) } else { C[i % C.len()] } });
        }
    }

    /// Gravity, walls and a squash at each landing. `wild`: 0 = settles, 1 = jumps on to the right, 2 = jumps to all sides.
    fn bounce(&mut self, b: &mut Body, dt: f32, wild: u8, exit: bool) {
        let (u, floor, w) = (self.u, self.floor, self.w);
        b.vy += 1900.0 * u * dt;
        b.x += b.vx * dt;
        b.y += b.vy * dt;
        if b.y >= floor {
            if b.vy > 260.0 * u {
                b.squash = 1.0;
            }
            b.y = floor;
            if wild > 0 {
                b.vy = -self.between(950.0, 1500.0) * u;
                let side = if wild == 1 || self.rng.below(2) == 0 { 1.0 } else { -1.0 };
                b.vx = side * self.between(260.0, 720.0) * u;
                if self.rng.below(100) < 45 {
                    b.spin += 360.0 * side;
                }
            } else {
                b.vy = if b.vy.abs() < 140.0 * u { 0.0 } else { -b.vy * 0.42 };
            }
        }
        if b.y < b.tall && b.vy < 0.0 {
            b.vy *= -0.6;
        }
        if !exit {
            if b.x < b.half {
                b.x = b.half;
                b.vx = b.vx.abs();
            } else if b.x > w - b.half {
                b.x = w - b.half;
                b.vx = -b.vx.abs();
            }
        }
        let on_floor = b.y >= floor - 0.5 && b.vy == 0.0;
        if on_floor && wild == 0 {
            b.vx *= 0.004f32.powf(dt);
        }
        b.rot += (b.spin - b.rot) * (dt * 4.0).min(1.0);
        b.squash = (b.squash - dt * 5.0).max(0.0);
        if on_floor && b.vx.abs() < 12.0 * u && (b.spin - b.rot).abs() < 1.5 {
            b.rest += dt;
        } else {
            b.rest = 0.0;
        }
    }

    /// Draws into a w × h buffer of premultiplied BGRA pixels; the touched rectangles are added to `drawn`.
    pub fn draw(&self, buf: &mut [u32], drawn: &mut Vec<Area>) {
        let (w, h, u) = (self.w as i32, self.h as i32, self.u);
        if let Some((x, y, rot)) = self.sleigh {
            let cell = SLEIGH + (self.time / 0.15) as usize % 2;
            blit(buf, w, h, &self.art[cell], Put { rot, pivot: 50.0 * u, ..Put::at(x, y) }, drawn);
        }
        if let Some(t) = &self.tree {
            let cell = if self.lit { TREE_LIT + (self.time / 0.3) as usize % 3 } else { TREE_DIM };
            self.draw_body(buf, t, cell, drawn);
        }
        if let Some(m) = &self.man {
            self.draw_man(buf, m, drawn);
        }
        for g in &self.gifts {
            self.draw_body(buf, g, g.cell, drawn);
        }
        if let Some(m) = &self.maiden {
            let cell = MAIDEN + match (m.cast, m.beard) { (false, false) => 0, (true, false) => 1, (true, true) => 2, (false, true) => 3 };
            let mut p = Put { pivot: 14.0 * u, sx: if m.back { -1.0 } else { 1.0 }, ..Put::at(m.x, self.floor) };
            if m.x != m.to {
                let run = m.speed > 300.0;
                let sway = (self.time / if run { 0.44 } else { 1.0 } * 6.283).sin();
                p.rot = if run { p.sx * (10.0 + 2.0 * sway) } else { 4.0 * sway };
                p.y -= (if run { 9.0 } else { 5.0 }) * (0.5 + 0.5 * sway) * u;
            }
            blit(buf, w, h, &self.art[cell], p, drawn);
        }
        if let Some((x, y)) = self.snowball {
            dot(buf, w, h, x as i32, y as i32, (7.0 * u) as i32, (255, 255, 255), 255, drawn);
        }
        if !self.steps.is_empty() && self.x > self.left() && self.x < self.right() {
            let side = if self.back { -1.0 } else { 1.0 };
            let p = Put { rot: self.rot, pivot: self.pivot, sx: side, ..Put::at(self.x, self.floor - self.lift) };
            blit(buf, w, h, &self.art[self.dressed()], p, drawn);
        }
        for b in &self.bits {
            let a = (b.life * 400.0).min(255.0) as u32;
            dot(buf, w, h, b.x as i32, b.y as i32, (3.0 * u) as i32, b.color, a, drawn);
        }
    }

    /// The picture of him as he looks now.
    fn dressed(&self) -> usize {
        let base = match self.look {
            Look::Normal => return self.cell,
            Look::Frozen => return ICE,
            Look::Mistletoe => MISTLE,
            Look::Shaved => SHAVED,
        };
        match self.cell {
            c if c < WALK + 8 => base + 1 + (c - WALK) / 2,
            STAND => base,
            c => c,
        }
    }

    fn draw_body(&self, buf: &mut [u32], b: &Body, cell: usize, drawn: &mut Vec<Area>) {
        let tilt = if b.y < self.floor - 0.5 { (b.vx / self.u * 0.03).clamp(-20.0, 20.0) } else { 0.0 };
        let p = Put {
            rot: b.rot + tilt,
            // turning in the air round the middle, standing on the foot
            pivot: b.tall * 0.3,
            sx: 1.0 + 0.22 * b.squash,
            sy: 1.0 - 0.3 * b.squash,
            ..Put::at(b.x, b.y)
        };
        blit(buf, self.w as i32, self.h as i32, &self.art[cell], p, drawn);
    }

    fn draw_man(&self, buf: &mut [u32], m: &Man, drawn: &mut Vec<Area>) {
        let (w, h, u) = (self.w as i32, self.h as i32, self.u);
        if m.look != 0 {
            blit(buf, w, h, &self.art[m.look], Put::at(m.x, m.y), drawn);
            return;
        }
        for n in 0..m.balls {
            let k = if n + 1 == m.balls { m.fly } else { 1.0 };
            let up = [0.0, 56.0, 100.0][n] * u;
            let p = if n == 0 {
                // it grows while it rolls
                let s = 0.25 + 0.75 * k;
                Put { rot: -400.0 * (1.0 - k), pivot: 33.0 * u, sx: s, sy: s,
                      ..Put::at(m.x - 200.0 * u * (1.0 - k), m.y + 33.0 * u * (1.0 - s)) }
            } else {
                let s = 0.6 + 0.4 * k;
                Put { sx: s, sy: s, ..Put::at(m.x - 60.0 * u * (1.0 - k), m.y - up - 70.0 * u * (1.0 - k)) }
            };
            blit(buf, w, h, &self.art[BALL + n], p, drawn);
        }
    }

    /// What is being said now.
    pub fn bubble(&self) -> Option<Bubble> {
        let (who, text, _) = self.say?;
        let u = self.u;
        let (x, y, below) = match who {
            Who::Santa => (self.x, self.floor - self.lift - 132.0 * u, false),
            Who::Man => {
                let m = self.man.as_ref()?;
                (m.x, m.y - 142.0 * u, false)
            }
            Who::Maiden => {
                let m = self.maiden.as_ref()?;
                (m.x, self.floor - 138.0 * u, false)
            }
            Who::Sleigh => {
                let (x, y, _) = self.sleigh?;
                (x - 70.0 * u, y + 8.0 * u, true)
            }
        };
        let left = if who == Who::Santa && (self.man.is_some() || self.look != Look::Normal && self.x > self.w * 0.5) { 60.0 * u } else { 0.0 };
        Some(Bubble { text, x: x as i32, y: y as i32, below, left: left as i32 })
    }

    /// Size of the letters in a bubble.
    pub fn letters(&self) -> i32 {
        (17.0 * self.u) as i32
    }
}

/// The bubble itself: a white box with round corners, a dark edge and a tip. Returns where the text goes (x, y of its corner).
pub fn draw_bubble(buf: &mut [u32], w: i32, h: i32, b: &Bubble, text: (i32, i32), drawn: &mut Vec<Area>) -> (i32, i32) {
    let (tw, th) = text;
    let edge = (th / 12).max(2);
    let pad = th / 3 + edge;
    let (bw, bh, tip) = (tw + pad * 2, th + pad, th / 3);
    let x = (b.x - b.left - bw / 2).clamp(edge, (w - bw - edge).max(edge));
    let y = (if b.below { b.y + tip } else { b.y - tip - bh }).clamp(tip, (h - bh - tip).max(tip));
    let r = bh / 3;
    // is the point in the box made smaller by `m` on each side?
    let inside = |px: i32, py: i32, m: i32| {
        let (l, t, rr, bb, r) = (x + m, y + m, x + bw - 1 - m, y + bh - 1 - m, (r - m).max(1));
        if px < l || px > rr || py < t || py > bb {
            return false;
        }
        let dx = (l + r - px).max(px - (rr - r)).max(0);
        let dy = (t + r - py).max(py - (bb - r)).max(0);
        dx * dx + dy * dy <= r * r + r
    };
    let tx = b.x.clamp(x + r + tip, (x + bw - r - tip).max(x + r + tip));
    let in_tip = |px: i32, py: i32, m: i32| {
        // how far from the box, towards the speaker
        let d = if b.below { y + m - py } else { py - (y + bh - 1 - m) };
        d >= 0 && d <= tip - m && (px - tx).abs() <= tip - m - d
    };
    let (x0, y0) = (x.max(0), (y - tip).max(0));
    let (x1, y1) = ((x + bw).min(w), (y + bh + tip).min(h));
    if x0 >= x1 || y0 >= y1 {
        return (x + pad, y + pad / 2);
    }
    for py in y0..y1 {
        for px in x0..x1 {
            let color = if inside(px, py, edge) || in_tip(px, py, edge) {
                0xffff_ffff
            } else if inside(px, py, 0) || in_tip(px, py, 0) {
                0xff1d_2733
            } else {
                continue;
            };
            buf[(py * w + px) as usize] = color;
        }
    }
    drawn.push((x0, y0, x1 - x0, y1 - y0));
    (x + pad, y + pad / 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: u32 = 960;
    const H: u32 = 540;

    fn santa(seed: u64) -> Santa {
        Santa::new(W, H, H as i32 - 24, seed).expect("sheet")
    }

    fn check(drawn: &[Area]) {
        for &(x, y, w, h) in drawn {
            assert!(x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= W as i32 && y + h <= H as i32);
        }
    }

    #[test]
    fn every_trick_ends() {
        let mut s = santa(3);
        let mut buf = vec![0u32; (W * H) as usize];
        let mut drawn = Vec::new();
        for trick in [Trick::Hello, Trick::Snowman, Trick::Stunt, Trick::Stunt, Trick::Stunt, Trick::Tree, Trick::Tree, Trick::Sleigh,
                      Trick::Maiden(0), Trick::Maiden(1), Trick::Maiden(2)] {
            s.start(trick);
            let (mut secs, mut seen, mut said) = (0.0, false, false);
            while !s.steps.is_empty() {
                s.step(0.04, false);
                secs += 0.04;
                assert!(secs < 70.0, "a trick does not end");
                drawn.clear();
                s.draw(&mut buf, &mut drawn);
                seen |= !drawn.is_empty();
                if let Some(b) = s.bubble() {
                    said = true;
                    draw_bubble(&mut buf, W as i32, H as i32, &b, (200, 20), &mut drawn);
                }
                check(&drawn);
            }
            assert!(seen && said);
            assert!(s.man.is_none() && s.tree.is_none() && s.sleigh.is_none() && s.gifts.is_empty());
            assert!(s.maiden.is_none() && s.snowball.is_none() && s.look == Look::Normal);
        }
    }

    #[test]
    fn says_happy_new_year_once_after_midnight() {
        let mut s = santa(5);
        let mut times = 0;
        let mut was = false;
        for i in 0..2000 {
            s.step(0.04, i > 100);
            let now = s.bubble().is_some_and(|b| b.text == NEW_YEAR);
            times += (now && !was) as i32;
            was = now;
        }
        assert_eq!(times, 1);
    }

    #[test]
    fn a_picture_is_drawn_where_it_should() {
        let s = santa(1);
        let mut buf = vec![0u32; (W * H) as usize];
        let mut drawn = Vec::new();
        blit(&mut buf, W as i32, H as i32, &s.art[STAND], Put::at(300.0, 500.0), &mut drawn);
        // his red coat in the middle, nothing far away, nothing below the feet
        let p = buf[(500 - (56.0 * s.u) as usize) * W as usize + 300 - (20.0 * s.u) as usize];
        assert!(p >> 24 == 255 && (p >> 16) & 0xff > 150 && p & 0xff < 90, "{p:08x}");
        assert_eq!(buf[(505 * W + 300) as usize], 0);
        assert_eq!(buf[(400 * W + 500) as usize], 0);
        check(&drawn);
    }
}
