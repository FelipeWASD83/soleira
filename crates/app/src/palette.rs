//! Two colors out of a picture: the ones a person would say it has, never the gray mean of everything. Only numbers here.
//! The work is done in OKLab, where the same distance looks the same in any color.

type Rgb = [f32; 3];

/// A color of the picture as it is there: lightness, and where it is between green and red, blue and yellow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lab(pub f32, pub f32, pub f32);

fn linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}
fn coded(v: f32) -> f32 {
    if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}
impl Lab {
    pub fn of(c: Rgb) -> Lab {
        let [r, g, b] = c.map(linear);
        let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
        let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
        let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
        Lab(0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s, 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s)
    }
    fn raw(self) -> Rgb {
        let l = (self.0 + 0.3963377774 * self.1 + 0.2158037573 * self.2).powi(3);
        let m = (self.0 - 0.1055613458 * self.1 - 0.0638541728 * self.2).powi(3);
        let s = (self.0 - 0.0894841775 * self.1 - 1.2914855480 * self.2).powi(3);
        [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s, -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s]
    }
    /// On a screen. What a screen cannot show loses color, not lightness.
    pub fn rgb(self) -> Rgb {
        let mut k = 1.0;
        loop {
            let c = Lab(self.0, self.1 * k, self.2 * k).raw();
            if k <= 0.0 || c.iter().all(|v| (-0.001..=1.001).contains(v)) {
                return c.map(|v| coded(v.clamp(0.0, 1.0)));
            }
            k -= 0.04;
        }
    }
    pub fn chroma(self) -> f32 {
        self.1.hypot(self.2)
    }
    /// In turns, 0 to 1.
    fn hue(self) -> f32 {
        (self.2.atan2(self.1) / std::f32::consts::TAU).rem_euclid(1.0)
    }
    fn with(self, light: f32, chroma: f32) -> Lab {
        let k = chroma / self.chroma().max(1e-5);
        Lab(light, self.1 * k, self.2 * k)
    }
    /// Yellow in the dark turns into olive, that nobody calls yellow any more: there it leans to amber.
    fn amber(self) -> Lab {
        let turn = |d: f32| d / 360.0;
        let h = self.hue();
        let to = if (turn(50.0)..turn(95.0)).contains(&h) {
            turn(50.0) + (h - turn(50.0)) * 0.3
        } else if (turn(95.0)..turn(135.0)).contains(&h) {
            turn(63.5) + (h - turn(95.0)) * 71.5 / 40.0
        } else {
            return self;
        };
        let (s, c) = (to * std::f32::consts::TAU).sin_cos();
        Lab(self.0, self.chroma() * c, self.chroma() * s)
    }
    fn far(self, o: Lab) -> f32 {
        ((self.0 - o.0).powi(2) + (self.1 - o.1).powi(2) + (self.2 - o.2).powi(2)).sqrt()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    first: Lab,
    second: Lab,
    /// the picture has no color worth the name
    gray: bool,
}

const HUES: usize = 36;
/// less than this is gray to the eye
const COLORFUL: f32 = 0.032;

impl Palette {
    #[cfg(test)]
    fn plain(c: Rgb) -> Palette {
        let c = Lab::of(c);
        Palette { first: c, second: c, gray: c.chroma() < COLORFUL }
    }
    /// Nothing but black: also what comes from a wallpaper that moves, when its program was not drawing.
    pub fn blank(&self) -> bool {
        self.gray && self.first.0 < 0.02
    }
    /// None when there is no picture.
    pub fn of(points: &[Rgb]) -> Option<Palette> {
        if points.is_empty() {
            return None;
        }
        let all: Vec<Lab> = points.iter().map(|c| Lab::of(*c)).collect();
        let mean = |list: &mut dyn Iterator<Item = (Lab, f32)>| {
            let (mut s, mut w) = ([0.0f32; 3], 1e-6f32);
            for (c, k) in list {
                s = [s[0] + c.0 * k, s[1] + c.1 * k, s[2] + c.2 * k];
                w += k;
            }
            Lab(s[0] / w, s[1] / w, s[2] / w)
        };
        // what is almost black or almost white has a hue too, but nobody sees it
        let much = |c: &Lab| if c.chroma() < COLORFUL { 0.0 } else { c.chroma() * ((c.0 - 0.10) / 0.18).clamp(0.0, 1.0) * ((1.0 - c.0) / 0.06).clamp(0.0, 1.0) };
        let lively = all.iter().filter(|c| much(c) > 0.0).count() as f32 / all.len() as f32;
        if lively < 0.025 {
            let m = mean(&mut all.iter().map(|c| (*c, 1.0)));
            return Some(Palette { first: m, second: m, gray: true });
        }
        let mut wheel = [0.0f32; HUES];
        for c in &all {
            wheel[((c.hue() * HUES as f32) as usize).min(HUES - 1)] += much(c);
        }
        let at = |i: usize| wheel[i % HUES];
        let soft: [f32; HUES] = std::array::from_fn(|i| at(i + HUES - 2) * 0.4 + at(i + HUES - 1) * 0.8 + at(i) + at(i + 1) * 0.8 + at(i + 2) * 0.4);
        let apart = |a: usize, b: usize| a.abs_diff(b).min(HUES - a.abs_diff(b));
        let one = (0..HUES).max_by(|a, b| soft[*a].total_cmp(&soft[*b])).unwrap();
        // the neighbour of the first is almost the first again: a color from farther away is worth more
        let other = |i: usize| soft[i] * (apart(i, one) as f32 / 11.0).min(1.0).powf(1.5);
        let two = (0..HUES).filter(|i| apart(*i, one) >= 4).max_by(|a, b| other(*a).total_cmp(&other(*b))).unwrap();
        let around = |h: usize| {
            let near = |c: &Lab| apart(((c.hue() * HUES as f32) as usize).min(HUES - 1), h) <= 2;
            mean(&mut all.iter().filter(|c| near(c)).map(|c| (*c, much(c))))
        };
        let first = around(one);
        // a second color has to be there for real; without one the first goes a little to a side
        let second = if soft[two] > soft[one] * 0.22 {
            around(two)
        } else {
            let (s, c) = (std::f32::consts::TAU * 0.045).sin_cos();
            Lab(first.0 - 0.06, first.1 * c - first.2 * s, first.1 * s + first.2 * c)
        };
        Some(Palette { first, second, gray: false })
    }

    /// The two colors as a bar can wear them: deep behind white text, pale behind dark text.
    pub fn pair(&self, light: bool) -> (Rgb, Rgb) {
        let fit = |c: Lab, by: f32| {
            let (lo, hi) = if light { (0.82, 0.90) } else { (0.27, 0.40) };
            // the picture chooses inside the limits: a night stays darker than a noon
            let l = lo + (hi - lo) * ((c.0 - 0.15) / 0.6).clamp(0.0, 1.0) + by;
            let chroma = match (self.gray, light) {
                (true, _) => c.chroma().min(0.012),
                (false, true) => (c.chroma() * 0.75).clamp(0.035, 0.085),
                (false, false) => c.chroma().clamp(0.05, 0.115),
            };
            if light { c } else { c.amber() }.with(l, chroma).rgb()
        };
        (fit(self.first, 0.0), fit(self.second, if light { 0.02 } else { -0.03 }))
    }
    /// Whether somebody would notice the change.
    pub fn differs(&self, o: &Palette) -> bool {
        let far = |light| {
            let ((a, b), (c, d)) = (self.pair(light), o.pair(light));
            Lab::of(a).far(Lab::of(c)).max(Lab::of(b).far(Lab::of(d)))
        };
        far(false).max(far(true)) > 0.022
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::style::{contrast, readable};

    #[test]
    fn only_black_is_blank() {
        let of = |c| Palette::of(&mix(&[(c, 100)])).unwrap().blank();
        assert!(of([0.0; 3]) && !of([0.05; 3]) && !of([1.0, 0.4, 0.1]));
        // a dark wallpaper with something on it is a wallpaper
        assert!(!Palette::of(&mix(&[([0.0; 3], 90), ([0.3; 3], 10)])).unwrap().blank());
    }
    fn mix(list: &[(Rgb, usize)]) -> Vec<Rgb> {
        list.iter().flat_map(|(c, n)| std::iter::repeat_n(*c, *n)).collect()
    }
    fn hue(c: Rgb) -> f32 {
        Lab::of(c).hue()
    }
    fn near(a: Rgb, b: Rgb) -> bool {
        let d = (hue(a) - hue(b)).abs();
        d.min(1.0 - d) < 0.06
    }

    #[test]
    fn it_goes_and_comes_back() {
        for c in [[0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [0.8, 0.2, 0.1], [0.1, 0.4, 0.9]] {
            assert!(Lab::of(c).rgb().iter().zip(c).all(|(a, b)| (a - b).abs() < 0.01), "{c:?}");
        }
    }

    #[test]
    fn the_color_of_the_picture_and_not_its_mean() {
        // a red car in a gray street, and its mean is a dirty gray
        let car = mix(&[([0.5, 0.5, 0.52], 880), ([0.85, 0.12, 0.10], 120)]);
        assert!(near(Palette::of(&car).unwrap().pair(false).0, [0.85, 0.12, 0.10]));
        // orange and blue cancel each other in a mean; here both are kept
        let dusk = mix(&[([0.95, 0.55, 0.15], 500), ([0.10, 0.25, 0.65], 450), ([0.02, 0.02, 0.03], 300)]);
        let (a, b) = Palette::of(&dusk).unwrap().pair(false);
        assert!(near(a, [0.95, 0.55, 0.15]) && near(b, [0.10, 0.25, 0.65]) || near(b, [0.95, 0.55, 0.15]) && near(a, [0.10, 0.25, 0.65]), "{a:?} {b:?}");
    }

    #[test]
    fn the_second_color_is_another_one() {
        // teal that turns into orange goes by olive, and there is more olive than teal
        let way: Vec<Rgb> = (0..1000).map(|i| { let k = i as f32 / 999.0; let (a, b) = ([0.055, 0.42, 0.36], [0.95, 0.64, 0.17]); std::array::from_fn(|n| a[n] + (b[n] - a[n]) * k) }).collect();
        let (a, b) = Palette::of(&way).unwrap().pair(false);
        let d = (hue(a) - hue(b)).abs();
        assert!(d.min(1.0 - d) > 0.16, "{a:?} {b:?}");
    }

    #[test]
    fn a_picture_without_color_does_not_get_one() {
        for v in [0.0, 0.03, 0.4, 1.0] {
            let p = Palette::of(&mix(&[([v; 3], 900), ([v * 0.8; 3], 100), ([0.6, 0.2, 0.2], 10)])).unwrap();
            assert!(p.gray);
            for light in [false, true] {
                assert!(Lab::of(p.pair(light).0).chroma() < 0.02);
            }
        }
        assert!(Palette::of(&[]).is_none());
    }

    #[test]
    fn text_is_readable_on_all_of_them_and_on_the_way_between() {
        let tones: Vec<Rgb> = (0..216).map(|i| [i % 6, i / 6 % 6, i / 36].map(|v| v as f32 / 5.0)).collect();
        for light in [false, true] {
            let text = if light { [0.1; 3] } else { [1.0; 3] };
            let worn: Vec<Rgb> = tones.iter().flat_map(|c| { let p = Palette::plain(*c).pair(light); [readable(p.0, light), readable(p.1, light)] }).collect();
            for (i, a) in worn.iter().enumerate() {
                for b in worn.iter().skip(i % 7).step_by(7) {
                    for k in 0..=8 {
                        let c: Rgb = std::array::from_fn(|n| a[n] + (b[n] - a[n]) * k as f32 / 8.0);
                        assert!(contrast(c, text) >= 4.5, "{light} {a:?} {b:?} {k}: {}", contrast(c, text));
                    }
                }
            }
        }
    }

    #[test]
    fn small_changes_are_not_changes() {
        let sea = |n: usize| Palette::of(&mix(&[([0.10, 0.35, 0.60], 500 + n), ([0.05, 0.20, 0.35], 480 - n), ([0.9, 0.9, 0.95], 20 + n / 4)])).unwrap();
        assert!(!sea(0).differs(&sea(30)));
        assert!(sea(0).differs(&Palette::plain([0.7, 0.3, 0.1])));
    }
}
