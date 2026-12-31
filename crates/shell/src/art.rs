//! Drawings of our own that can take the place of the icons of Windows on the dock: Start, the Explorer and the Recycle Bin.
//! Made of shapes and light, by the processor, once. Nothing here was copied from anybody.
use crate::icon::Icon;
use std::collections::HashMap;

const N: usize = 256;
type C = [f32; 3];

/// What a drawing may stand for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Start,
    Files,
    Trash,
}
impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Start, Kind::Files, Kind::Trash];
    pub fn name(self) -> &'static str {
        match self {
            Kind::Start => "start",
            Kind::Files => "files",
            Kind::Trash => "trash",
        }
    }
    /// The drawings of each one, in the order they are shown.
    pub fn drawings(self) -> &'static [&'static str] {
        match self {
            Kind::Start => &["house", "rocket", "planet", "compass", "star", "heart", "paw", "dots"],
            Kind::Files => &["glass", "folder", "drawers", "box", "books"],
            Kind::Trash => &["can", "campfire", "hole"],
        }
    }
}

/// Which drawing each one wears; the ones that are not here stay as Windows has them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Looks {
    pub of: HashMap<Kind, &'static str>,
    /// every icon is drawn again in glass
    pub glass: bool,
}
impl Looks {
    pub fn get(&self, k: Kind) -> Option<&'static str> {
        self.of.get(&k).copied()
    }
}
pub const EXPLORER: &str = "Microsoft.Windows.Explorer";

/// The name of a picture of the dock, that says too which drawing it is.
pub fn named(key: &str, looks: &Looks) -> String {
    let glass = if looks.glass { "/glass" } else { "" };
    let kind = match key {
        ":start" => Kind::Start,
        ":trash" | ":trash-full" => Kind::Trash,
        k if k.eq_ignore_ascii_case(EXPLORER) => Kind::Files,
        _ => return format!("{key}{glass}"),
    };
    looks.get(kind).map_or_else(|| format!("{key}{glass}"), |l| format!("{key}/{l}{glass}"))
}

fn rgb(v: u32) -> C {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8].map(|c| c as f32 / 255.0)
}

// ------------------------------------------------------------------------------------------------- shapes, as distances

fn ball(cx: f32, cy: f32, r: f32) -> impl Fn(f32, f32) -> f32 + Copy {
    move |x, y| (x - cx).hypot(y - cy) - r
}
fn block(x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> impl Fn(f32, f32) -> f32 + Copy {
    move |x, y| {
        let q = [(x - (x0 + x1) / 2.0).abs() - (x1 - x0) / 2.0 + r, (y - (y0 + y1) / 2.0).abs() - (y1 - y0) / 2.0 + r];
        q[0].max(0.0).hypot(q[1].max(0.0)) + q[0].max(q[1]).min(0.0) - r
    }
}
/// Close enough near the edge, which is what is seen.
fn egg(cx: f32, cy: f32, a: f32, b: f32) -> impl Fn(f32, f32) -> f32 + Copy {
    move |x, y| {
        let (u, v) = ((x - cx) / a, (y - cy) / b);
        let (k0, k1) = (u.hypot(v), (u / a).hypot(v / b));
        if k1 < 1e-6 { -a.min(b) } else { k0 * (k0 - 1.0) / k1 }
    }
}
/// A closed outline with round corners; the points are where the corners would be without them, less `r`.
fn outline(p: Vec<[f32; 2]>, r: f32) -> impl Fn(f32, f32) -> f32 {
    move |x, y| {
        let (mut d, mut s) = (f32::MAX, 1.0f32);
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + p.len() - 1) % p.len()]);
            let (e, w) = ([b[0] - a[0], b[1] - a[1]], [x - a[0], y - a[1]]);
            let t = ((w[0] * e[0] + w[1] * e[1]) / (e[0] * e[0] + e[1] * e[1])).clamp(0.0, 1.0);
            d = d.min((w[0] - e[0] * t).powi(2) + (w[1] - e[1] * t).powi(2));
            let c = [y >= a[1], y < b[1], e[0] * w[1] > e[1] * w[0]];
            if c.iter().all(|v| *v) || c.iter().all(|v| !*v) {
                s = -s;
            }
        }
        s * d.sqrt() - r
    }
}
fn line(a: [f32; 2], b: [f32; 2], r: f32) -> impl Fn(f32, f32) -> f32 + Copy {
    move |x, y| {
        let (e, w) = ([b[0] - a[0], b[1] - a[1]], [x - a[0], y - a[1]]);
        let t = ((w[0] * e[0] + w[1] * e[1]) / (e[0] * e[0] + e[1] * e[1])).clamp(0.0, 1.0);
        (w[0] - e[0] * t).hypot(w[1] - e[1] * t) - r
    }
}
/// The same thing turned around the middle, in degrees.
fn turned(f: impl Fn(f32, f32) -> f32, degrees: f32) -> impl Fn(f32, f32) -> f32 {
    let (s, c) = degrees.to_radians().sin_cos();
    move |x, y| {
        let (u, v) = (x - 128.0, y - 128.0);
        f(128.0 + u * c + v * s, 128.0 - u * s + v * c)
    }
}
fn both(a: impl Fn(f32, f32) -> f32, b: impl Fn(f32, f32) -> f32) -> impl Fn(f32, f32) -> f32 {
    move |x, y| a(x, y).min(b(x, y))
}
fn within(a: impl Fn(f32, f32) -> f32, b: impl Fn(f32, f32) -> f32) -> impl Fn(f32, f32) -> f32 {
    move |x, y| a(x, y).max(b(x, y))
}
fn without(a: impl Fn(f32, f32) -> f32, b: impl Fn(f32, f32) -> f32) -> impl Fn(f32, f32) -> f32 {
    move |x, y| a(x, y).max(-b(x, y))
}
/// A drop that burns: round below, one tip above, leaning.
fn flame(cx: f32, foot: f32, wide: f32, tall: f32, lean: f32) -> impl Fn(f32, f32) -> f32 + Copy {
    move |x, y| {
        let t = ((foot - y) / tall).clamp(0.0, 1.0);
        let half = wide * (1.0 - t).powf(0.8) * (0.55 + 1.35 * t).min(1.0);
        let mid = cx + lean * t * t;
        let side = (x - mid).abs() - half;
        let low = y - foot + (x - mid).powi(2) / (wide * 2.2);
        side.max(low).max(foot - tall - y) * 0.86
    }
}

// ----------------------------------------------------------------------------------------------------------- the paper

struct Paper(Vec<[f32; 4]>);
impl Paper {
    /// Paints a shape from one color above to another below. `deep`: how thick it looks, by the light on its edges.
    fn put(&mut self, f: impl Fn(f32, f32) -> f32, from: u32, to: u32, deep: f32) -> &mut Paper {
        self.lay(f, from, to, deep, 1.0)
    }
    fn lay(&mut self, f: impl Fn(f32, f32) -> f32, from: u32, to: u32, deep: f32, much: f32) -> &mut Paper {
        self.only(|_, _| -9.0, f, from, to, deep, much)
    }
    /// Only the part that is inside of another shape, with the light of the whole.
    #[allow(clippy::too_many_arguments)]
    fn only(&mut self, inside: impl Fn(f32, f32) -> f32, f: impl Fn(f32, f32) -> f32, from: u32, to: u32, deep: f32, much: f32) -> &mut Paper {
        let d: Vec<f32> = (0..N * N).map(|i| f((i % N) as f32 + 0.5, (i / N) as f32 + 0.5)).collect();
        let rows: Vec<usize> = (0..N * N).filter(|i| d[*i] < 0.0).map(|i| i / N).collect();
        let (Some(lo), Some(hi)) = (rows.first(), rows.last()) else { return self };
        let (from, to) = (rgb(from), rgb(to));
        for i in 0..N * N {
            let (x, y) = (i % N, i / N);
            let a = (0.5 - d[i]).clamp(0.0, 1.0) * much;
            let a = if a > 0.0 { a * (0.5 - inside(x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0) } else { 0.0 };
            if a <= 0.0 {
                continue;
            }
            let t = (y.saturating_sub(*lo) as f32 / (hi - lo).max(1) as f32).clamp(0.0, 1.0);
            let mut c: C = std::array::from_fn(|k| from[k] + (to[k] - from[k]) * t);
            if deep > 0.0 && (1..N - 1).contains(&y) && (1..N - 1).contains(&x) {
                // the light comes from above: the edge that looks up shines, the one that looks down falls in shade
                let up = -(d[i + N] - d[i - N]) / 2.0;
                let near = (1.0 + d[i] / deep).clamp(0.0, 1.0);
                let l = up.clamp(-1.0, 1.0) * near * near;
                c = c.map(|v| if l > 0.0 { v + (1.0 - v) * 0.55 * l } else { v * (1.0 + 0.34 * l) });
            }
            let p = &mut self.0[i];
            for k in 0..3 {
                p[k] = c[k] * a + p[k] * (1.0 - a);
            }
            p[3] = a + p[3] * (1.0 - a);
        }
        self
    }
    /// A soft shadow of a shape, only where something is painted already and inside of `on`.
    fn shade(&mut self, on: impl Fn(f32, f32) -> f32, f: impl Fn(f32, f32) -> f32, soft: f32, color: u32, much: f32) -> &mut Paper {
        let c = rgb(color);
        for i in 0..N * N {
            let (x, y) = ((i % N) as f32 + 0.5, (i / N) as f32 + 0.5);
            let t = (0.5 - f(x, y) / soft).clamp(0.0, 1.0);
            let p = &mut self.0[i];
            let a = t * t * (3.0 - 2.0 * t) * much * (0.5 - on(x, y)).clamp(0.0, 1.0);
            for k in 0..3 {
                p[k] = c[k] * a * p[3] + p[k] * (1.0 - a);
            }
        }
        self
    }
    /// A pane of frosted glass: what is behind it blurs, more the lower it is, and gives its light to the color of the glass, that goes
    /// through three colors from `top` to `foot`. The light comes from above and the left, runs along the edge and gathers at the foot.
    fn pane(&mut self, f: impl Fn(f32, f32) -> f32, colors: [u32; 3], top: f32, foot: f32) -> &mut Paper {
        let blurred = |from: &[[f32; 4]], r: isize| {
            let mut now = from.to_vec();
            // three boxes, one after the other, are close enough to a lens out of focus
            for turn in 0..6 {
                let step = if turn % 2 == 0 { 1 } else { N as isize };
                let was = now.clone();
                for (i, to) in now.iter_mut().enumerate() {
                    let at = if step == 1 { i % N } else { i / N } as isize;
                    let mut sum = [0.0f32; 4];
                    for o in -r..=r {
                        let q = was[(i as isize + ((at + o).clamp(0, N as isize - 1) - at) * step) as usize];
                        (0..4).for_each(|k| sum[k] += q[k]);
                    }
                    *to = sum.map(|v| v / (2 * r + 1) as f32);
                }
            }
            now
        };
        let (near, far) = (blurred(&self.0, 3), blurred(&self.0, 9));
        let colors = colors.map(rgb);
        let middle = N as f32 / 2.0;
        for i in 0..N * N {
            let (x, y) = ((i % N) as f32 + 0.5, (i / N) as f32 + 0.5);
            let d = f(x, y);
            let a = (0.5 - d).clamp(0.0, 1.0);
            if a <= 0.0 {
                continue;
            }
            let t = ((y - top) / (foot - top)).clamp(0.0, 1.0);
            let deep = (t * 2.2).min(1.0);
            let b: [f32; 4] = std::array::from_fn(|k| near[i][k] + (far[i][k] - near[i][k]) * deep);
            let tint: C = if t < 0.5 { std::array::from_fn(|k| colors[0][k] + (colors[1][k] - colors[0][k]) * t * 2.0) } else { std::array::from_fn(|k| colors[1][k] + (colors[2][k] - colors[1][k]) * (t * 2.0 - 1.0)) };
            // a plain mix of far colors is mud: only the light of what is behind goes through, and only where there is more of it
            let light = ((b[0] * 0.30 + b[1] * 0.59 + b[2] * 0.11 - 0.62) / 0.36).clamp(0.0, 1.0) * (1.0 - 0.55 * t);
            let mut c: C = tint.map(|v| v + (1.0 - v) * 0.44 * light);
            // the way out of the shape, and how much of it looks at the light
            let n = [f(x + 1.0, y) - f(x - 1.0, y), f(x, y + 1.0) - f(x, y - 1.0)].map(|v| v / 2.0);
            let toward = -(n[0] * 0.45 + n[1] * 0.89);
            let inner = (1.0 + d / 26.0).clamp(0.0, 1.0);
            let shade = inner * inner * 0.20 * (0.35 - 0.65 * toward).clamp(0.0, 1.0);
            c = [c[0] * (1.0 - shade * 0.5), c[1] * (1.0 - shade), c[2] * (1.0 - shade * 1.2)];
            // what the glass gathers near its foot, as a drop does
            let pool = (1.0 - ((x - middle) / 104.0).powi(2) - ((y - foot + 13.0) / 25.0).powi(2)).max(0.0).powf(1.4) * 0.50;
            c = [c[0] + (1.0 - c[0]) * pool, c[1] + (0.90 - c[1]).max(0.0) * pool, c[2] + (0.50 - c[2]).max(0.0) * pool];
            // a broad shine that comes down from the top and ends in a curve
            let end = top + (foot - top) * (0.34 + 0.10 * ((x - middle) / middle).powi(2));
            let shine = (1.0 - (y - top) / (end - top)).clamp(0.0, 1.0).powf(0.8) * ((-d - 3.0) / 5.0).clamp(0.0, 1.0) * 0.30;
            // the edge: a thin line, strong where it looks at the light and where the light leaves
            let thin = (1.0 - (d + 1.9).abs() / 1.7).clamp(0.0, 1.0);
            let soft = (1.0 + d / 9.0).clamp(0.0, 1.0).powi(2);
            let l = shine + thin * (0.14 + 0.82 * toward.max(0.0).powf(0.8) + 0.50 * (-toward).max(0.0).powi(2)) + soft * 0.28 * toward.max(0.0);
            c = c.map(|v| v + (1.0 - v) * l.clamp(0.0, 1.0));
            let p = &mut self.0[i];
            for k in 0..3 {
                p[k] = c[k] * a + p[k] * (1.0 - a);
            }
            p[3] = a + p[3] * (1.0 - a);
        }
        self
    }
    /// Light around something that shines.
    fn glow(&mut self, cx: f32, cy: f32, r: f32, color: u32, much: f32) -> &mut Paper {
        let c = rgb(color);
        for i in 0..N * N {
            let d = ((i % N) as f32 + 0.5 - cx).hypot((i / N) as f32 + 0.5 - cy) / r;
            let a = (1.0 - d).max(0.0).powi(2) * much;
            let p = &mut self.0[i];
            for k in 0..3 {
                p[k] = c[k] * a + p[k] * (1.0 - a);
            }
            p[3] = a + p[3] * (1.0 - a);
        }
        self
    }
    fn icon(&self) -> Icon {
        let bits = self.0.iter().flat_map(|p| [p[2], p[1], p[0], p[3]]).map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8).collect();
        // what people would call its color: the strong ones count more
        let (mut sum, mut all) = ([0.0f32; 3], 1e-3);
        for p in self.0.iter().filter(|p| p[3] > 0.9) {
            let w = p[..3].iter().cloned().fold(0.0, f32::max) - p[..3].iter().cloned().fold(1.0, f32::min);
            (0..3).for_each(|k| sum[k] += p[k] * w);
            all += w;
        }
        Icon { side: N as i32, bits, color: sum.map(|v| v / all) }
    }
}

/// One of the drawings. `full` only matters to the Recycle Bin.
pub fn draw(kind: Kind, name: &str, full: bool) -> Option<Icon> {
    if !kind.drawings().contains(&name) {
        return None;
    }
    let mut paper = Paper(vec![[0.0; 4]; N * N]);
    let p = &mut paper;
    match name {
        "house" => {
            p.put(block(172.0, 48.0, 200.0, 112.0, 5.0), 0xc9775c, 0xa9583f, 8.0);
            p.put(block(52.0, 104.0, 204.0, 226.0, 16.0), 0xfff4df, 0xf0d6b0, 12.0);
            p.lay(outline(vec![[128.0, 58.0], [214.0, 136.0], [42.0, 136.0]], 10.0), 0x7a5a46, 0x7a5a46, 0.0, 0.22);
            p.put(outline(vec![[128.0, 42.0], [218.0, 120.0], [38.0, 120.0]], 13.0), 0xf5795f, 0xd9483f, 16.0);
            p.put(block(108.0, 156.0, 152.0, 228.0, 12.0), 0x9a6040, 0x7c4a30, 7.0);
            p.put(ball(142.0, 196.0, 4.5), 0xffd873, 0xe5ad3c, 3.0);
            for x in [66.0, 164.0] {
                p.put(block(x, 154.0, x + 30.0, 186.0, 6.0), 0xffe58c, 0xffc14d, 0.0);
                p.put(block(x + 13.0, 154.0, x + 17.0, 186.0, 0.0), 0xfff4df, 0xf0d6b0, 0.0);
            }
        }
        "rocket" => {
            let t = 38.0;
            // upside down, below the body
            let fire = move |x: f32, y: f32| flame(128.0, 60.0, 22.0, 62.0, 0.0)(x, 256.0 - y);
            let heart = move |x: f32, y: f32| flame(128.0, 58.0, 12.0, 38.0, 0.0)(x, 256.0 - y);
            p.put(turned(fire, t), 0xff7a2f, 0xff9d3b, 0.0);
            p.put(turned(heart, t), 0xffe27a, 0xffd04f, 0.0);
            p.put(turned(outline(vec![[96.0, 132.0], [66.0, 176.0], [70.0, 200.0], [104.0, 184.0]], 6.0), t), 0xf0605a, 0xc93b44, 9.0);
            p.put(turned(outline(vec![[160.0, 132.0], [190.0, 176.0], [186.0, 200.0], [152.0, 184.0]], 6.0), t), 0xf0605a, 0xc93b44, 9.0);
            let body = || within(within(ball(40.0, 128.0, 138.0), ball(216.0, 128.0, 138.0)), block(0.0, -40.0, 256.0, 198.0, 8.0));
            p.put(turned(body(), t), 0xffffff, 0xc9d4e6, 15.0);
            p.only(turned(block(0.0, -40.0, 256.0, 66.0, 0.0), t), turned(body(), t), 0xf77a70, 0xd23f45, 15.0, 1.0);
            p.put(turned(ball(128.0, 108.0, 24.0), t), 0x5d6c8c, 0x7f8fae, 6.0);
            p.put(turned(ball(128.0, 108.0, 16.0), t), 0x9be3ff, 0x3f9fe8, 0.0);
        }
        "planet" => {
            let ring = |a: f32, b: f32| turned(without(egg(128.0, 128.0, a, b), egg(128.0, 128.0, a - 21.0, b - 13.0)), -22.0);
            p.put(ring(122.0, 38.0), 0xffd9a0, 0xe9a765, 5.0);
            p.put(ball(128.0, 128.0, 74.0), 0xa98bff, 0x5b3fd0, 26.0);
            for (y, h, c) in [(92.0, 9.0, 0xc7b2ff), (150.0, 12.0, 0x7d61ea), (176.0, 6.0, 0xb79eff)] {
                p.lay(within(turned(block(0.0, y, 256.0, y + h, 4.0), -22.0), ball(128.0, 128.0, 73.0)), c, c, 0.0, 0.55);
            }
            // the half of the ring that passes in front
            p.only(turned(block(-60.0, 128.0, 320.0, 300.0, 0.0), -22.0), ring(122.0, 38.0), 0xffd9a0, 0xe9a765, 5.0, 1.0);
        }
        "compass" => {
            p.put(ball(128.0, 128.0, 108.0), 0x4d6a94, 0x24395c, 14.0);
            p.put(ball(128.0, 128.0, 88.0), 0xf3efe4, 0xfffdf6, 0.0);
            for i in 0..12 {
                let long = if i % 3 == 0 { 15.0 } else { 7.0 };
                p.put(turned(line([128.0, 50.0], [128.0, 50.0 + long], if i % 3 == 0 { 3.4 } else { 2.2 }), i as f32 * 30.0), 0x7a8aa6, 0x7a8aa6, 0.0);
            }
            p.lay(turned(outline(vec![[128.0, 62.0], [147.0, 132.0], [128.0, 202.0], [109.0, 132.0]], 3.0), 36.0), 0x24395c, 0x24395c, 0.0, 0.14);
            p.put(turned(outline(vec![[128.0, 60.0], [146.0, 128.0], [110.0, 128.0]], 3.0), 36.0), 0xff7366, 0xdb3d42, 6.0);
            p.put(turned(outline(vec![[128.0, 196.0], [146.0, 128.0], [110.0, 128.0]], 3.0), 36.0), 0x8296b8, 0x4c628a, 6.0);
            p.put(ball(128.0, 128.0, 11.0), 0xffe08a, 0xd9a13c, 6.0);
        }
        "star" => {
            let tip = |i: i32| {
                let (s, c) = (i as f32 * 36.0f32).to_radians().sin_cos();
                let r = if i % 2 == 0 { 92.0 } else { 47.0 };
                [128.0 + s * r, 137.0 - c * r]
            };
            p.put(outline((0..10).map(tip).collect(), 17.0), 0xffe272, 0xf6a623, 22.0);
        }
        "heart" => {
            let half = |c: f32| ball(c, 98.0, 56.0);
            let shape = both(both(half(76.0), half(180.0)), outline(vec![[37.1, 138.3], [128.0, 226.0], [218.9, 138.3], [128.0, 72.0]], 0.0));
            p.put(shape, 0xff7d96, 0xdd2f5c, 24.0);
            p.lay(turned(egg(100.0, 62.0, 25.0, 13.0), -28.0), 0xffffff, 0xffffff, 0.0, 0.42);
        }
        "paw" => {
            for (x, y, a, b, t) in [(56.0, 118.0, 23.0, 31.0, -20.0), (100.0, 68.0, 25.0, 35.0, -6.0), (156.0, 68.0, 25.0, 35.0, 6.0), (200.0, 118.0, 23.0, 31.0, 20.0f32)] {
                let (s, c) = t.to_radians().sin_cos();
                p.put(move |u: f32, v: f32| egg(0.0, 0.0, a, b)((u - x) * c + (v - y) * s, (v - y) * c - (u - x) * s), 0xffb08a, 0xee7a5c, 15.0);
            }
            let pad = move |x: f32, y: f32| {
                let k = 26.0;
                let round = |a: f32, b: f32| -k * ((-a / k).exp() + (-b / k).exp()).ln();
                round(round(ball(92.0, 186.0, 30.0)(x, y), ball(164.0, 186.0, 30.0)(x, y)), ball(128.0, 152.0, 34.0)(x, y))
            };
            p.put(pad, 0xffb08a, 0xe86d52, 20.0);
        }
        "dots" => {
            let c = [[0x7be0ffu32, 0x6cbcff, 0x7c9bff], [0x54c8f5, 0x5f9ffa, 0x8a85fb], [0x46aeea, 0x6886f2, 0xa071f2]];
            for (j, row) in c.iter().enumerate() {
                for (i, c) in row.iter().enumerate() {
                    p.put(ball(56.0 + 72.0 * i as f32, 56.0 + 72.0 * j as f32, 27.0), *c, *c, 15.0);
                }
            }
        }
        "glass" => {
            // the back, whose tab comes down in a curve
            let back = |x: f32, y: f32| {
                let (a, b, k) = (block(22.0, 26.0, 112.0, 130.0, 23.0)(x, y), block(22.0, 50.0, 234.0, 212.0, 27.0)(x, y), 28.0 * ((x - 84.0) / 24.0).clamp(0.02, 1.0));
                let h = (k - (a - b).abs()).max(0.0) / k;
                a.min(b) - h * h * k * 0.25
            };
            p.put(back, 0xffa62e, 0xe8720a, 9.0);
            p.shade(back, block(16.0, 74.0, 240.0, 240.0, 20.0), 40.0, 0xa84300, 0.60);
            // two pages look out of it, each a little turned
            let blue = |o: f32| turned(block(104.0 - o, 44.0 - o, 212.0 + o, 200.0, 15.0), 6.0);
            let white = |o: f32| turned(block(46.0 - o, 52.0 - o, 160.0 + o, 200.0, 15.0), -4.0);
            p.shade(back, blue(3.0), 16.0, 0x8a3400, 0.50);
            p.put(blue(0.0), 0x74d2ff, 0x1f63f0, 7.0);
            p.shade(blue(0.0), white(4.0), 20.0, 0x0a2c86, 0.55);
            p.put(white(0.0), 0xffffff, 0xf1f4fa, 5.0);
            for (y, to) in [(70.0, 134.0), (84.0, 112.0)] {
                p.lay(turned(block(64.0, y, to, y + 6.5, 3.2), -4.0), 0xb4c2d8, 0xb4c2d8, 0.0, 1.0);
            }
            // and in front a pane of amber glass, through which their light still comes
            let front = block(12.0, 100.0, 244.0, 232.0, 36.0);
            p.shade(back, block(16.0, 93.0, 240.0, 232.0, 34.0), 16.0, 0x7a3200, 0.30);
            p.pane(front, [0xffd24a, 0xffb325, 0xff8a12], 100.0, 232.0);
        }
        "folder" => {
            p.put(both(block(24.0, 44.0, 122.0, 120.0, 16.0), block(24.0, 66.0, 232.0, 200.0, 16.0)), 0x3f86d8, 0x2c67b8, 10.0);
            p.put(block(44.0, 54.0, 212.0, 170.0, 9.0), 0xffffff, 0xe6ebf3, 0.0);
            p.put(block(60.0, 72.0, 168.0, 79.0, 3.5), 0xb9c6da, 0xb9c6da, 0.0);
            p.put(block(18.0, 94.0, 238.0, 220.0, 20.0), 0x7fc0ff, 0x3c87e6, 16.0);
            p.lay(block(164.0, 184.0, 214.0, 194.0, 5.0), 0xffffff, 0xffffff, 0.0, 0.75);
        }
        "drawers" => {
            p.put(both(block(56.0, 210.0, 84.0, 240.0, 5.0), block(172.0, 210.0, 200.0, 240.0, 5.0)), 0x3d5a58, 0x2b4442, 4.0);
            p.put(block(36.0, 18.0, 220.0, 226.0, 18.0), 0x6fa8a0, 0x447a74, 13.0);
            for y in [34.0, 97.0, 160.0] {
                p.put(block(52.0, y, 204.0, y + 53.0, 9.0), 0xa5d8cf, 0x7dbbb1, 8.0);
                p.put(block(104.0, y + 9.0, 152.0, y + 25.0, 4.0), 0xfffdf2, 0xf1ead2, 0.0);
                p.put(block(106.0, y + 33.0, 150.0, y + 41.0, 4.0), 0x3f6b66, 0x355c58, 3.0);
            }
        }
        "box" => {
            p.put(outline(vec![[50.0, 96.0], [206.0, 96.0], [200.0, 128.0], [56.0, 128.0]], 6.0), 0x85552f, 0x6d4425, 0.0);
            p.put(block(86.0, 44.0, 170.0, 150.0, 7.0), 0xffffff, 0xe4e9f2, 0.0);
            for (y, x) in [(62.0, 154.0), (78.0, 138.0)] {
                p.put(block(102.0, y, x, y + 7.0, 3.5), 0xb9c6da, 0xb9c6da, 0.0);
            }
            p.put(block(40.0, 108.0, 216.0, 224.0, 13.0), 0xe3ad72, 0xbd8048, 14.0);
            p.put(outline(vec![[46.0, 100.0], [122.0, 112.0], [102.0, 140.0], [22.0, 128.0]], 6.0), 0xf3c790, 0xdca167, 8.0);
            p.put(outline(vec![[210.0, 100.0], [134.0, 112.0], [154.0, 140.0], [234.0, 128.0]], 6.0), 0xf3c790, 0xdca167, 8.0);
            p.lay(block(116.0, 158.0, 140.0, 224.0, 3.0), 0xfbe3bd, 0xefcf9f, 0.0, 0.85);
        }
        "books" => {
            for (x, w, top, a, b) in [(30.0, 46.0, 46.0, 0xf07a68, 0xcf4a48), (80.0, 38.0, 70.0, 0xffd06b, 0xeaa336), (122.0, 44.0, 34.0, 0x69b7f0, 0x3a7fce)] {
                p.put(block(x, top, x + w, 216.0, 8.0), a, b, 10.0);
                for y in [top + 20.0, 182.0] {
                    p.lay(block(x + 8.0, y, x + w - 8.0, y + 7.0, 3.0), 0xffffff, 0xffffff, 0.0, 0.7);
                }
            }
            let (s, c) = (-14.0f32).to_radians().sin_cos();
            let lean = move |x: f32, y: f32| ((x - 222.0) * c + (y - 216.0) * s + 222.0, (y - 216.0) * c - (x - 222.0) * s + 216.0);
            let on = |f: fn(f32, f32) -> f32| move |x: f32, y: f32| { let q = lean(x, y); f(q.0, q.1) };
            p.put(on(|x, y| block(184.0, 66.0, 222.0, 216.0, 8.0)(x, y)), 0x78d3a4, 0x3fa878, 10.0);
            p.lay(on(|x, y| both(block(192.0, 86.0, 214.0, 93.0, 3.0), block(192.0, 182.0, 214.0, 189.0, 3.0))(x, y)), 0xffffff, 0xffffff, 0.0, 0.7);
            p.put(block(18.0, 210.0, 238.0, 230.0, 8.0), 0xb07a4d, 0x8a5a35, 8.0);
        }
        "can" => {
            if full {
                for (x, y, r, a, b) in [(92.0, 66.0, 32.0, 0xffffff, 0xd5dce8), (160.0, 60.0, 36.0, 0xfff3d2, 0xead49e), (126.0, 44.0, 28.0, 0xf7f9ff, 0xcdd6e6)] {
                    let crumpled = move |u: f32, v: f32| {
                        let t = (v - y).atan2(u - x);
                        (u - x).hypot(v - y) - r - 2.6 * (t * 5.0 + x).sin() - 1.6 * (t * 9.0).cos()
                    };
                    p.put(crumpled, a, b, 14.0);
                    p.lay(line([x - r * 0.4, y - r * 0.2], [x + r * 0.1, y + r * 0.2], 1.6), 0x9aa8bf, 0x9aa8bf, 0.0, 0.6);
                    p.lay(line([x + r * 0.1, y + r * 0.2], [x + r * 0.5, y - r * 0.3], 1.6), 0x9aa8bf, 0x9aa8bf, 0.0, 0.6);
                }
            }
            p.put(outline(vec![[56.0, 88.0], [200.0, 88.0], [184.0, 222.0], [72.0, 222.0]], 11.0), 0x9fb4c9, 0x647d98, 15.0);
            for (a, b) in [(92.0, 99.0), (128.0, 128.0), (164.0, 157.0)] {
                p.lay(line([a, 118.0], [b, 206.0], 5.0), 0x465d77, 0x465d77, 0.0, 0.55);
            }
            let lid = both(block(32.0, 64.0, 224.0, 90.0, 12.0), without(block(98.0, 40.0, 158.0, 80.0, 14.0), block(110.0, 52.0, 146.0, 90.0, 6.0)));
            let rim = block(34.0, 74.0, 222.0, 98.0, 12.0);
            if full { p.put(rim, 0xc4d3e2, 0x8ea5bd, 9.0) } else { p.put(lid, 0xc4d3e2, 0x8ea5bd, 9.0) };
        }
        "campfire" => {
            if full {
                p.glow(128.0, 132.0, 126.0, 0xff9b3d, 0.42);
                p.put(flame(84.0, 200.0, 32.0, 104.0, -14.0), 0xff6a2c, 0xf04a24, 0.0);
                p.put(flame(172.0, 200.0, 32.0, 118.0, 16.0), 0xff6a2c, 0xf04a24, 0.0);
                p.put(flame(128.0, 206.0, 56.0, 184.0, 8.0), 0xff8a34, 0xf5552a, 0.0);
                p.put(flame(128.0, 206.0, 38.0, 124.0, -6.0), 0xffc04a, 0xff9a35, 0.0);
                p.put(flame(128.0, 206.0, 20.0, 70.0, 3.0), 0xfff0a8, 0xffdc6b, 0.0);
            } else {
                for (x, y, r) in [(120.0, 134.0, 11.0), (137.0, 104.0, 14.0), (122.0, 68.0, 17.0)] {
                    p.lay(ball(x, y, r), 0xe6ebf2, 0xc3ccd8, 9.0, 0.62);
                }
                p.glow(128.0, 190.0, 60.0, 0xff8a3c, 0.5);
            }
            for (a, b) in [([52.0, 218.0], [196.0, 184.0]), ([204.0, 218.0], [60.0, 184.0])] {
                p.put(line(a, b, 15.0), 0xa8703f, 0x6f4425, 9.0);
                p.put(ball(b[0], b[1], 10.0), 0xf0cd95, 0xd9ab6c, 0.0);
                p.put(without(ball(b[0], b[1], 6.5), ball(b[0], b[1], 4.0)), 0xb07f49, 0xb07f49, 0.0);
            }
            for (x, y) in [(110.0, 196.0), (140.0, 205.0), (128.0, 190.0)] {
                p.put(ball(x, y, 4.0), 0xffc65c, 0xff7a35, 0.0);
            }
        }
        "hole" => {
            let (a, b) = if full { (0xffd98a, 0xff7a3a) } else { (0xc6b6ff, 0x7a62e0) };
            p.glow(128.0, 128.0, 128.0, b, if full { 0.75 } else { 0.5 });
            let ring = |a: f32, b: f32, w: f32| turned(without(egg(128.0, 128.0, a, b), egg(128.0, 128.0, a - w, b - w * 0.55)), -18.0);
            p.put(ring(120.0, 42.0, 24.0), a, b, 6.0);
            p.put(without(ball(128.0, 128.0, 76.0), ball(128.0, 128.0, 66.0)), a, b, 4.0);
            p.put(ball(128.0, 128.0, 67.0), 0x0b0a14, 0x171426, 0.0);
            p.only(turned(block(-60.0, 128.0, 320.0, 300.0, 0.0), -18.0), ring(120.0, 42.0, 24.0), a, b, 6.0, 1.0);
            if full {
                for (x, y, s, t) in [(196.0, 54.0, 17.0, 24.0f32), (54.0, 66.0, 12.0, -30.0)] {
                    let (q, c) = t.to_radians().sin_cos();
                    p.put(move |u: f32, v: f32| block(-s, -s * 1.25, s, s * 1.25, 4.0)((u - x) * c + (v - y) * q, (v - y) * c - (u - x) * q), 0xffffff, 0xdde4f0, 4.0);
                }
            }
        }
        _ => return None,
    }
    Some(paper.icon())
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn every_drawing_is_there_and_stays_inside_its_square() {
        for k in Kind::ALL {
            for n in k.drawings() {
                for full in [false, true] {
                    let i = draw(k, n, full).unwrap();
                    let a = |x: usize, y: usize| i.bits[(y * N + x) * 4 + 3];
                    let some = i.bits.iter().skip(3).step_by(4).filter(|v| **v > 200).count();
                    assert!(some > N * N / 9, "{n} is almost empty: {some}");
                    // something cut by the border would have a straight side on the dock
                    let cut = (0..N).filter(|p| a(*p, 0) > 60 || a(*p, N - 1) > 60 || a(0, *p) > 60 || a(N - 1, *p) > 60).count();
                    assert!(cut == 0, "{n} touches the border in {cut} points");
                }
            }
        }
        assert!(draw(Kind::Start, "can", false).is_none());
    }
}
