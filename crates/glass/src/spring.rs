//! Damped springs, described as in SwiftUI: `response` is the period in seconds, `damping` the ratio.

const STEP: f32 = 1.0 / 480.0;

#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
    pub to: f32,
    response: f32,
    damping: f32,
    eps: f32,
}

impl Spring {
    pub const fn new(x: f32, response: f32, damping: f32) -> Spring {
        Spring { x, v: 0.0, to: x, response, damping, eps: 0.0005 }
    }
    /// How close counts as arrived: springs in pixels need less precision than ratios.
    pub const fn eps(mut self, eps: f32) -> Spring {
        self.eps = eps;
        self
    }
    /// Goes on from where it is, slower or faster.
    pub fn pace(&mut self, response: f32) {
        self.response = response;
    }
    pub fn jump(&mut self, x: f32) {
        self.x = x;
        self.to = x;
        self.v = 0.0;
    }
    pub fn resting(&self) -> bool {
        self.x == self.to && self.v == 0.0
    }
    /// Moves on by `dt` seconds; true while it is still going. `calm` takes the bounce away.
    pub fn step(&mut self, dt: f32, calm: bool) -> bool {
        if self.resting() {
            return false;
        }
        let w = std::f32::consts::TAU / self.response;
        let z = if calm { 1.0 } else { self.damping };
        let mut left = dt;
        while left > 1e-6 {
            let h = left.min(STEP);
            self.v += (w * w * (self.to - self.x) - 2.0 * z * w * self.v) * h;
            self.x += self.v * h;
            left -= h;
        }
        if (self.to - self.x).abs() < self.eps && self.v.abs() < self.eps * 20.0 {
            self.x = self.to;
            self.v = 0.0;
        }
        true
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn it_arrives_rests_and_only_bounces_when_allowed() {
        for calm in [false, true] {
            let mut s = Spring::new(0.0, 0.34, 0.48);
            s.to = 1.0;
            let (mut top, mut n) = (0.0f32, 0);
            while s.step(1.0 / 250.0, calm) {
                top = top.max(s.x);
                n += 1;
                assert!(n < 2000, "never rests");
            }
            assert!(s.resting() && s.x == 1.0);
            assert_eq!(top > 1.05, !calm);
        }
    }

    #[test]
    fn the_path_does_not_depend_on_the_frame_rate() {
        let run = |fps: f32| {
            let mut s = Spring::new(0.0, 0.4, 0.7);
            s.to = 1.0;
            for _ in 0..(fps * 0.2) as usize {
                s.step(1.0 / fps, false);
            }
            s.x
        };
        assert!((run(60.0) - run(240.0)).abs() < 0.01);
    }
}
