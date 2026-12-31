//! The icon of a program in glass: the plate and the figure of the icon it already has are told apart, and each one is drawn
//! again as a piece of glass, with its light, its edge and its shade. The picture comes from the computer of the person and
//! no logo of anybody is kept here.
use crate::icon::{Icon, fit, main_color};

pub const N: usize = 256;
type C = [f32; 3];

/// What an icon turned out to be made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    /// a figure over a plate of one color
    Plate,
    /// a figure with nothing behind
    Figure,
    /// a picture that fills its square
    Picture,
}

fn mix(a: C, b: C, k: f32) -> C {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}
fn step(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn luma(c: C) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}
fn vivid(c: C) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

/// The colors behind a figure that comes with none, above and below: chosen by eye for the programs most people have on the bar.
/// By a piece of the name Windows knows them by, or of their file.
const BEHIND: [(&str, u32, u32); 24] = [
    ("microsoft.windows.explorer", 0x8AD4FF, 0x1F7BE6),
    ("immersivecontrolpanel", 0x59616F, 0x20252E),
    ("msedge", 0xEFFCFF, 0xAEDDF2),
    ("chrome", 0xFFFFFF, 0xE4E9F1),
    ("firefox.exe", 0x5B34A8, 0x1C0F42),
    ("308046b0af4a39cb", 0x5B34A8, 0x1C0F42),
    ("visualstudiocode", 0x1D4468, 0x081624),
    ("code.exe", 0x1D4468, 0x081624),
    ("obs64", 0x4A4E58, 0x14161B),
    ("netflix", 0x3A0B0F, 0x0C0506),
    ("unityhub", 0x5E646F, 0x22252B),
    ("unity.exe", 0x5E646F, 0x22252B),
    ("windowsterminal", 0x7C8798, 0x2E3542),
    ("\\cmd.exe", 0x7C8798, 0x2E3542),
    ("gamingapp", 0x2A3B2A, 0x0B150B),
    ("epicgames", 0x4B4E55, 0x141519),
    ("slack", 0xFFFFFF, 0xE8E2EC),
    ("figma", 0x4A4A52, 0x17171B),
    ("notion", 0xFFFFFF, 0xE6E4DF),
    ("windowscamera", 0xE4ECFA, 0x9FB2D6),
    ("windowscalculator", 0x465268, 0x181E2A),
    ("screensketch", 0x515B6D, 0x1C212B),
    (":trash", 0xF4F7FB, 0xB9C6D8),
    (":more", 0x6B7280, 0x2A2F39),
];
/// The plate of a program we know.
pub fn behind(id: &str, file: Option<&str>) -> Option<[u32; 2]> {
    let (id, file) = (id.to_lowercase(), file.unwrap_or_default().to_lowercase());
    BEHIND.iter().find(|b| id.contains(b.0) || file.contains(b.0)).map(|b| [b.1, b.2])
}
fn rgb(v: u32) -> C {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8].map(|c| c as f32 / 255.0)
}

// ------------------------------------------------------------------------------------------------------------ fields

/// How far inside of a shape each point is, in pixels; 0 outside.
fn depth(a: &[f32]) -> Vec<f32> {
    const FAR: f32 = 1e9;
    // the lower envelope of parabolas (Felzenszwalb and Huttenlocher), by columns and then by rows
    let pass = |f: &mut [f32; N]| {
        let (mut v, mut z, mut k) = ([0usize; N], [0.0f32; N + 1], 0usize);
        (z[0], z[1]) = (-FAR, FAR);
        for q in 1..N {
            loop {
                let p = v[k];
                let s = ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2 * (q - p)) as f32;
                if s <= z[k] && k > 0 {
                    k -= 1;
                    continue;
                }
                if s > z[k] {
                    k += 1;
                }
                (v[k], z[k], z[k + 1]) = (q, s, FAR);
                break;
            }
        }
        let g = *f;
        let mut k = 0;
        for (q, out) in f.iter_mut().enumerate() {
            while z[k + 1] < q as f32 {
                k += 1;
            }
            *out = (q as f32 - v[k] as f32).powi(2) + g[v[k]];
        }
    };
    let mut d: Vec<f32> = a.iter().map(|a| if *a < 0.5 { 0.0 } else { 1e6 }).collect();
    let mut one = [0.0f32; N];
    for x in 0..N {
        (0..N).for_each(|y| one[y] = d[y * N + x]);
        pass(&mut one);
        (0..N).for_each(|y| d[y * N + x] = one[y]);
    }
    for row in d.chunks_exact_mut(N) {
        one.copy_from_slice(row);
        pass(&mut one);
        row.copy_from_slice(&one);
    }
    // the edge of the picture is an edge too
    d.iter().enumerate().map(|(i, d)| d.sqrt().min((i % N).min(N - 1 - i % N).min(i / N).min(N - 1 - i / N) as f32 + 1.0)).collect()
}
pub(crate) fn blur(a: &[f32], sigma: f32) -> Vec<f32> {
    let r = (sigma * 3.0).ceil() as i32;
    let w: Vec<f32> = (-r..=r).map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp()).collect();
    let sum: f32 = w.iter().sum();
    let pass = |from: &[f32], next: usize, line: usize| {
        let mut out = vec![0.0; N * N];
        for l in 0..N {
            for i in 0..N as i32 {
                let (lo, hi) = ((-r).max(-i), r.min(N as i32 - 1 - i));
                out[l * line + i as usize * next] = (lo..=hi).map(|d| from[l * line + (i + d) as usize * next] * w[(d + r) as usize]).sum::<f32>() / sum;
            }
        }
        out
    };
    pass(&pass(a, 1, N), N, 1)
}
/// Which way the edge of a shape looks, and how sure of it one can be.
struct Slopes(Vec<f32>);
impl Slopes {
    fn of(a: &[f32], sigma: f32) -> Slopes {
        Slopes(blur(a, sigma))
    }
    fn at(&self, i: usize) -> [f32; 2] {
        let (x, y) = (i % N, i / N);
        let g = |x: usize, y: usize| self.0[y * N + x];
        let (dx, dy) = (g(x.saturating_sub(1), y) - g((x + 1).min(N - 1), y), g(x, y.saturating_sub(1)) - g(x, (y + 1).min(N - 1)));
        let l = dx.hypot(dy);
        if l < 1e-4 { [0.0; 2] } else { [dx / l, dy / l] }
    }
}

/// The square with very round corners that every icon gets: straight sides, and corners that begin to turn slowly.
fn plate_at(x: f32, y: f32) -> f32 {
    const HALF: f32 = 0.45 * N as f32;
    const ROUND: f32 = 0.64 * HALF;
    const BEND: f32 = 2.6;
    let q = [x, y].map(|v| (v - N as f32 / 2.0).abs() - HALF + ROUND);
    let out = (q[0].max(0.0).powf(BEND) + q[1].max(0.0).powf(BEND)).powf(1.0 / BEND);
    (0.5 - (out + q[0].max(q[1]).min(0.0) - ROUND)).clamp(0.0, 1.0)
}

// ---------------------------------------------------------------------------------------------------- telling apart

/// A color that changes evenly along both sides.
#[derive(Clone, Copy, Debug)]
struct Wash([[f32; 3]; 3]);
impl Wash {
    fn at(&self, i: usize) -> C {
        let (x, y) = ((i % N) as f32 / N as f32 - 0.5, (i / N) as f32 / N as f32 - 0.5);
        std::array::from_fn(|c| (self.0[c][0] + self.0[c][1] * x + self.0[c][2] * y).clamp(0.0, 1.0))
    }
    /// Least squares over some points.
    fn over(points: &[usize], color: &[C]) -> Option<Wash> {
        let mut m = [[0.0f64; 3]; 3];
        let mut r = [[0.0f64; 3]; 3];
        for i in points {
            let p = [1.0, ((i % N) as f64) / N as f64 - 0.5, ((i / N) as f64) / N as f64 - 0.5];
            for a in 0..3 {
                (0..3).for_each(|b| m[a][b] += p[a] * p[b]);
                (0..3).for_each(|c| r[c][a] += p[a] * color[*i][c] as f64);
            }
        }
        let det = |m: &[[f64; 3]; 3]| m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
        let d = det(&m);
        (d.abs() > 1e-9).then(|| Wash(std::array::from_fn(|c| std::array::from_fn(|k| { let mut q = m; (0..3).for_each(|a| q[a][k] = r[c][a]); (det(&q) / d) as f32 }))))
    }
}
fn apart(a: C, b: C) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max)
}

struct Parts {
    made: Made,
    /// of the plate, from above to below
    plate: Wash,
    /// the figure: how much of it there is, and its color
    figure: Vec<f32>,
    color: Vec<C>,
    /// what the old plate had that is neither its color nor the figure
    rest: Vec<C>,
}
impl Parts {
    fn figure(alpha: &[f32], color: &[C], made: Made) -> Parts {
        Parts { made, plate: Wash([[1.0, 0.0, 0.0]; 3]), figure: alpha.to_vec(), color: color.to_vec(), rest: vec![] }
    }
}
fn take_apart(alpha: &[f32], color: &[C]) -> Parts {
    let deep = depth(alpha);
    let inside: Vec<usize> = (0..N * N).filter(|i| alpha[*i] > 0.5).collect();
    let (mut l, mut t, mut r, mut b) = (N, N, 0, 0);
    inside.iter().for_each(|i| (l, t, r, b) = (l.min(i % N), t.min(i / N), r.max(i % N), b.max(i / N)));
    let (w, h) = ((r + 1).saturating_sub(l) as f32, (b + 1).saturating_sub(t) as f32);
    let full = inside.len() as f32 / (w * h).max(1.0);
    let square = (w - h).abs() < 0.08 * w.max(h);
    let figure = |made| Parts::figure(alpha, color, made);
    // a plate is the same upside down and from the other side; a bag with a handle is not
    let same = inside.iter().filter(|i| alpha[(t + b - *i / N) * N + l + r - *i % N] > 0.5 && alpha[(t + b - *i / N) * N + *i % N] > 0.5).count() as f32 / inside.len().max(1) as f32;
    if !square || full < 0.74 || same < 0.985 || inside.is_empty() {
        return figure(Made::Figure);
    }
    // the band near the edge: where a plate shows its color and the figure does not reach
    let band: Vec<usize> = inside.iter().copied().filter(|i| (0.030 * w..0.095 * w).contains(&deep[*i])).collect();
    let mut points = band.clone();
    let mut wash = None;
    for near in [0.30, 0.16, 0.11] {
        let Some(m) = Wash::over(&points, color) else { break };
        wash = Some(m);
        let kept: Vec<usize> = band.iter().copied().filter(|i| apart(color[*i], m.at(*i)) < near).collect();
        if kept.len() < 60 {
            break;
        }
        points = kept;
    }
    let (Some(wash), true) = (wash, points.len() as f32 > 0.72 * band.len() as f32) else { return figure(if full > 0.90 { Made::Picture } else { Made::Figure }) };
    // what is not the color of the plate is the figure; near the edge there is only the finish of the old plate
    let rim = 0.045 * w;
    let mut much = vec![0.0f32; N * N];
    let mut own = color.to_vec();
    let mut rest = vec![[0.0; 3]; N * N];
    for i in inside {
        let back = wash.at(i);
        let far = step(rim * 0.6, rim * 1.5, deep[i]);
        let a = step(0.055, 0.24, apart(color[i], back)) * far;
        much[i] = a;
        rest[i] = std::array::from_fn(|c| (color[i][c] - back[c]) * far);
        if a > 0.02 && a < 1.0 {
            // the color of the edge of a figure has the one of the plate in it
            own[i] = std::array::from_fn(|c| ((color[i][c] - (1.0 - a) * back[c]) / a).clamp(0.0, 1.0));
        }
    }
    Parts { made: Made::Plate, plate: wash, figure: much, color: own, rest }
}

/// The figure moved and made bigger or smaller, so that its box has a certain size in the middle.
fn seat(p: &mut Parts, most: f32) {
    let (mut l, mut t, mut r, mut b) = (N, N, 0, 0);
    p.figure.iter().enumerate().filter(|x| *x.1 > 0.3).for_each(|(i, _)| (l, t, r, b) = (l.min(i % N), t.min(i / N), r.max(i % N + 1), b.max(i / N + 1)));
    if r <= l {
        return;
    }
    let k = (r - l).max(b - t) as f32 / (most * N as f32);
    let mid = [(l + r) as f32 / 2.0, (t + b) as f32 / 2.0];
    // sampled through a softer copy when it gets much smaller
    let soft = |v: &[f32]| if k > 1.15 { blur(v, 0.42 * k) } else { v.to_vec() };
    let a = soft(&p.figure);
    let c: Vec<Vec<f32>> = (0..3).map(|c| soft(&p.figure.iter().zip(&p.color).map(|(a, v)| a * v[c]).collect::<Vec<_>>())).collect();
    let read = |v: &[f32], x: f32, y: f32| {
        let (x, y) = (x - 0.5, y - 0.5);
        let (i, j) = (x.floor(), y.floor());
        let at = |i: f32, j: f32| if i < 0.0 || j < 0.0 || i >= N as f32 || j >= N as f32 { 0.0 } else { v[j as usize * N + i as usize] };
        let (u, w) = (x - i, y - j);
        (at(i, j) * (1.0 - u) + at(i + 1.0, j) * u) * (1.0 - w) + (at(i, j + 1.0) * (1.0 - u) + at(i + 1.0, j + 1.0) * u) * w
    };
    for i in 0..N * N {
        let (x, y) = (((i % N) as f32 + 0.5 - N as f32 / 2.0) * k + mid[0], ((i / N) as f32 + 0.5 - N as f32 / 2.0) * k + mid[1]);
        let much = read(&a, x, y);
        p.figure[i] = much;
        p.color[i] = std::array::from_fn(|n| if much > 0.004 { (read(&c[n], x, y) / much).clamp(0.0, 1.0) } else { 0.0 });
    }
}

// ----------------------------------------------------------------------------------------------------------- the glass

/// where the light comes from
const SUN: [f32; 2] = [-0.42, -0.907];

fn lit(n: [f32; 2]) -> f32 {
    n[0] * SUN[0] + n[1] * SUN[1]
}

/// An icon as it goes to the screen, by the name Windows knows its program by.
pub fn dressed(icon: Icon, id: &str, file: Option<&str>, glass: bool) -> Icon {
    if glass { glaze(&icon, behind(id, file)).0 } else { icon }
}
/// An icon in glass, and what it was made of. It goes on being of the color it was. `plate`: the colors behind, for a figure that has none.
pub fn glaze(icon: &Icon, plate: Option<[u32; 2]>) -> (Icon, Made) {
    make(icon, plate, false)
}
/// The same for a picture that is known to be only a figure, whatever it looks like.
pub fn over(icon: &Icon, plate: [u32; 2]) -> Icon {
    make(icon, Some(plate), true).0
}
fn make(icon: &Icon, plate: Option<[u32; 2]>, figure: bool) -> (Icon, Made) {
    let bits = fit(&icon.bits, icon.side.max(1) as usize, N);
    let alpha: Vec<f32> = bits.chunks_exact(4).map(|p| p[3]).collect();
    let color: Vec<C> = bits.chunks_exact(4).map(|p| if p[3] > 0.004 { [p[2] / p[3], p[1] / p[3], p[0] / p[3]].map(|v| v.clamp(0.0, 1.0)) } else { [0.0; 3] }).collect();
    let mut p = if figure { Parts::figure(&alpha, &color, Made::Figure) } else { take_apart(&alpha, &color) };
    let made = p.made;

    let mean = {
        let (mut s, mut w) = ([0.0f32; 3], 1e-4);
        p.figure.iter().zip(&p.color).for_each(|(a, c)| {
            (0..3).for_each(|i| s[i] += a * c[i]);
            w += a;
        });
        s.map(|v| v / w)
    };
    let (high, low) = match made {
        Made::Plate => {
            let c = |y: usize| p.plate.at(y * N + N / 2);
            // a flat color gets a sky: lighter above and deeper below
            let (a, b) = (c(N / 8), c(N * 7 / 8));
            (mix(a, [1.0; 3], 0.17 - 0.08 * luma(a)), { let deep = 1.0 - 0.7 * step(0.60, 0.90, luma(b)); mix(b, b.map(|v| v * v), 0.34 * deep).map(|v| v * (1.0 - 0.07 * deep)) })
        }
        Made::Picture => (mean, mean.map(|v| v * 0.7)),
        Made::Figure if plate.is_some() => plate.map(|p| (rgb(p[0]), rgb(p[1]))).unwrap_or_default(),
        // a figure that is all light needs something dark behind, and the others something light
        Made::Figure if luma(mean) > 0.74 && vivid(mean) < 0.22 => ([0.36, 0.38, 0.43], [0.12, 0.13, 0.16]),
        // and a colorful one gets the pale of its own color
        Made::Figure => {
            let k = main_color(&icon.bits);
            let much = step(0.10, 0.45, vivid(mean));
            (mix([1.0; 3], k, 0.05 * much), mix([0.87, 0.885, 0.915], k, 0.30 * much))
        }
    };
    if made == Made::Figure {
        seat(&mut p, 0.68);
    }
    if made == Made::Picture {
        seat(&mut p, 0.90);
    }

    let whole: Vec<f32> = (0..N * N).map(|i| plate_at((i % N) as f32 + 0.5, (i / N) as f32 + 0.5)).collect();
    let (deep, slope) = (depth(&whole), Slopes::of(&whole, 3.0));
    let picture = made == Made::Picture;
    let none = vec![0.0; N * N];
    let figure = if picture { &none } else { &p.figure };
    let (inner, turn) = (blur(&depth(figure), 0.8), Slopes::of(figure, 1.6));
    let (far, near) = (blur(figure, 9.0), blur(figure, 2.6));
    // a figure of one light color is milk glass, that lets some of the plate through
    let pale = step(0.62, 0.86, luma(mean)) * step(0.30, 0.10, vivid(mean));

    let mut out = vec![0u8; N * N * 4];
    for i in 0..N * N {
        let a = whole[i];
        if a <= 0.0 {
            continue;
        }
        let y = (i / N) as f32 / N as f32;
        let ty = ((y - 0.05) / 0.90).clamp(0.0, 1.0);
        let mut c = mix(high, low, step(-0.15, 1.15, ty));
        if picture {
            c = mix(c, p.color[i], p.figure[i]);
        }
        let bare = c;
        if let Some(r) = p.rest.get(i) {
            c = std::array::from_fn(|k| (c[k] + r[k] * (1.0 - figure[i])).clamp(0.0, 1.0));
        }
        let l = lit(slope.at(i));
        // the light that goes around inside the edge, and the shade on the other side
        let around = (-deep[i] / 15.0).exp();
        c = mix(c, [1.0; 3], around * 0.20 * step(-0.2, 1.0, l));
        c = c.map(|v| v * (1.0 - around * 0.16 * step(-0.1, 1.0, -l)));
        // what falls on the plate from the figure
        if !picture {
            let up = |v: &[f32], by: usize| if i >= by * N { v[i - by * N] } else { 0.0 };
            let shade = 1.0 - (1.0 - 0.42 * up(&far, 7)) * (1.0 - 0.26 * up(&near, 3));
            // a page that is lighter than its plate is not a hole for the shade to fill
            let page = p.rest.get(i).map_or(0.0, |r| step(0.01, 0.08, luma(*r)));
            c = mix(c, c.map(|v| v * v * 0.55), shade * (1.0 - 0.85 * page));
        }
        let f = figure[i];
        if f > 0.0 {
            let n = turn.at(i);
            let (e, l) = ((1.0 - inner[i] / 8.5).clamp(0.0, 1.0), lit(n));
            let mut g = p.color[i];
            g = mix(g, bare, pale * (0.015 + 0.15 * ty * ty));
            // the body is lighter where it looks up, and its edge holds the light
            g = mix(g, [1.0; 3], 0.10 * (1.0 - ty) * (1.0 - pale));
            let edge = e * e;
            g = mix(g, [1.0; 3], edge * (0.16 + 0.62 * l.max(0.0)) * (0.55 + 0.45 * pale));
            g = g.map(|v| v * (1.0 - edge * 0.20 * (-l).max(0.0) * (1.0 - 0.6 * pale)));
            let back = ((1.0 - inner[i] / 3.6).clamp(0.0, 1.0)).powi(2) * (-l).max(0.0).powi(2);
            g = mix(g, [1.0; 3], back * 0.42);
            c = mix(c, g, f);
        }
        // the edge of the plate: a thin line of light, strong where it looks at the sun and on the other side of it
        let line = (1.0 - (deep[i] - 0.5).max(0.0) / 5.0).clamp(0.0, 1.0).powf(1.6);
        let shine = 0.20 + 0.72 * l.max(0.0).powf(1.4) + 0.46 * (-l).max(0.0).powi(3);
        c = mix(c, [1.0; 3], (line * shine).min(1.0));
        (0..3).for_each(|k| out[i * 4 + 2 - k] = (c[k] * a * 255.0).round() as u8);
        out[i * 4 + 3] = (a * 255.0).round() as u8;
    }
    (Icon { side: N as i32, bits: out, color: icon.color }, made)
}

#[cfg(test)]
mod test {
    use super::*;

    fn picture(f: impl Fn(f32, f32) -> Option<C>) -> Icon {
        let bits = (0..N * N).flat_map(|i| f((i % N) as f32 - 127.5, (i / N) as f32 - 127.5).map_or([0; 4], |c| [c[2], c[1], c[0], 1.0].map(|v| (v * 255.0) as u8))).collect();
        Icon { side: N as i32, bits, color: [1.0; 3] }
    }
    fn at(i: &Icon, x: usize, y: usize) -> [u8; 4] {
        std::array::from_fn(|k| i.bits[(y * N + x) * 4 + k])
    }
    #[test]
    fn a_plate_is_told_from_a_figure() {
        let (red, white) = ([0.8, 0.2, 0.1], [1.0; 3]);
        let plate = |x: f32, y: f32| (x.abs().max(y.abs()) < 120.0).then_some(if x.hypot(y) < 60.0 { white } else { red });
        let (i, made) = glaze(&picture(plate), None);
        assert_eq!(made, Made::Plate);
        let (mid, side) = (at(&i, 128, 128), at(&i, 40, 128));
        assert!(mid.iter().all(|v| *v > 225), "the figure goes on being white: {mid:?}");
        assert!(side[2] > 150 && side[0] < 90, "and the plate red: {side:?}");
        // a bag with a handle, and a leaf, are figures
        let bag = |x: f32, y: f32| (x.abs() < 100.0 && y > -80.0 && y < 120.0 || x.abs() < 40.0 && y > -100.0 && y < 0.0).then_some(red);
        assert_eq!(glaze(&picture(bag), None).1, Made::Figure);
        assert_eq!(glaze(&picture(|x, y| (x.abs() + y.abs() < 120.0).then_some(red)), None).1, Made::Figure);
    }
    #[test]
    fn every_icon_ends_with_the_same_outline() {
        let one = glaze(&picture(|x, y| (x.hypot(y) < 90.0).then_some([0.1, 0.5, 0.9])), None).0;
        let two = over(&picture(|x, y| (x.abs().max(y.abs()) < 100.0).then_some([1.0; 3])), [0x5AB4FF, 0x1458CE]);
        assert!(one.bits.chunks_exact(4).zip(two.bits.chunks_exact(4)).all(|(a, b)| a[3] == b[3]));
        // straight in the middle of a side, and gone in the corner
        assert!(at(&one, 128, 14)[3] == 255 && at(&one, 20, 20)[3] == 0 && at(&one, 40, 40)[3] == 255);
    }
    #[test]
    fn nothing_and_one_point_do_not_break_it() {
        glaze(&picture(|_, _| None), None);
        glaze(&picture(|x, y| (x.abs() < 1.0 && y.abs() < 1.0).then_some([1.0; 3])), None);
        glaze(&Icon { side: 1, bits: vec![255; 4], color: [1.0; 3] }, None);
    }
}
