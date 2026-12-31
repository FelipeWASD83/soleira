//! Is there something to read or to click in a place of the screen? The card looks at the picture and says of each little square
//! whether it has edges both ways, as text, icons and pictures have, and whether an edge goes through it. From that come the shapes:
//! a box, a button or a card is something, even an empty one, and an empty floor, a soft blend, clouds and a line that only divides are not.
//! The picture stays in the card.
use crate::eye::Eye;
use crate::gpu::{Gpu, Tex};
use crate::monitor::Monitor;
use windows::Win32::Foundation::{HANDLE, HWND, RECT};
use windows::Win32::Graphics::Direct3D11::{ID3D11Buffer, ID3D11PixelShader};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM;
use windows::core::Result;

/// The side of a square, in units.
const SIDE: f32 = 12.0;
/// Two lines that cross are not something. A small icon is.
const FEW: usize = 3;

/// What the card said of every square, and where the screen ends: left, top, right, bottom.
struct Floor {
    w: i32,
    h: i32,
    text: Vec<bool>,
    wall: Vec<bool>,
    ends: [bool; 4],
}
impl Floor {
    fn at(&self, list: &[bool], x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.w && y < self.h && list[(y * self.w + x) as usize]
    }
    /// It is at an end of the screen.
    fn ends(&self, x: i32, y: i32) -> bool {
        [x == 0, y == 0, x == self.w - 1, y == self.h - 1].iter().zip(self.ends).any(|(a, b)| *a && b)
    }
    /// All that is together with a square, among those that `open` lets through, also by the corners when `corners`.
    fn together(&self, from: (i32, i32), seen: &mut [bool], corners: bool, open: impl Fn(i32, i32) -> bool) -> Vec<(i32, i32)> {
        let mut list = vec![from];
        seen[(from.1 * self.w + from.0) as usize] = true;
        let mut i = 0;
        while i < list.len() {
            let (x, y) = list[i];
            i += 1;
            for (dx, dy) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (a, b))).filter(|d| corners || d.0 == 0 || d.1 == 0) {
                let (x, y) = (x + dx, y + dy);
                if x >= 0 && y >= 0 && x < self.w && y < self.h && !seen[(y * self.w + x) as usize] && open(x, y) {
                    seen[(y * self.w + x) as usize] = true;
                    list.push((x, y));
                }
            }
        }
        list
    }
    /// `b`: a box, in squares, its end outside.
    fn something(&self, b: [i32; 4]) -> bool {
        let under: Vec<(i32, i32)> = (b[1].max(0)..b[3].min(self.h)).flat_map(|y| (b[0].max(0)..b[2].min(self.w)).map(move |x| (x, y))).collect();
        if under.iter().filter(|p| self.at(&self.text, p.0, p.1)).count() >= FEW {
            return true;
        }
        // shapes: those that go to an end of the screen are panels and lines, those that stop before are things
        let all = (self.w * self.h) as usize;
        let mut panel = vec![false; all];
        let mut seen = vec![false; all];
        for y in 0..self.h {
            for x in 0..self.w {
                if seen[(y * self.w + x) as usize] || !self.at(&self.wall, x, y) {
                    continue;
                }
                let shape = self.together((x, y), &mut seen, true, |x, y| self.at(&self.wall, x, y));
                let far = |f: &dyn Fn(&(i32, i32)) -> i32| (shape.iter().map(f).min().unwrap(), shape.iter().map(f).max().unwrap());
                let ((l, r), (t, d)) = (far(&|p| p.0), far(&|p| p.1));
                let divides = d - t < 2 && (r - l) * 3 > self.w || r - l < 2 && t == 0 && d == self.h - 1;
                if divides || shape.iter().any(|p| self.ends(p.0, p.1)) {
                    shape.iter().for_each(|p| panel[(p.1 * self.w + p.0) as usize] = true);
                } else if shape.len() >= FEW && shape.iter().any(|p| p.0 >= b[0] && p.0 < b[2] && p.1 >= b[1] && p.1 < b[3]) {
                    return true;
                }
            }
        }
        // or it is inside a thing: the empty place there does not go to an end of the screen, and no panel is what stops it.
        // Round corners are faint, so a wall is as wide as its neighbours
        let close = |list: &[bool], x: i32, y: i32, n: i32| (-n..=n).any(|a| (-n..=n).any(|b| self.at(list, x + a, y + b)));
        let open = |x: i32, y: i32| !close(&self.wall, x, y, 1);
        let mut seen = vec![false; all];
        for p in under {
            if seen[(p.1 * self.w + p.0) as usize] || !open(p.0, p.1) {
                continue;
            }
            let place = self.together(p, &mut seen, false, open);
            if place.iter().any(|p| self.ends(p.0, p.1)) {
                continue;
            }
            let (mut things, mut panels) = (0, 0);
            for p in &place {
                things += (close(&self.wall, p.0, p.1, 2) && !close(&panel, p.0, p.1, 2)) as i32;
                panels += close(&panel, p.0, p.1, 2) as i32;
            }
            if things > panels {
                return true;
            }
        }
        false
    }
}

struct Judge {
    ps: ID3D11PixelShader,
    step: ID3D11Buffer,
}
impl Judge {
    fn new(gpu: &Gpu) -> Result<Judge> {
        Ok(Judge { ps: gpu.pixel_shader(include_bytes!(concat!(env!("OUT_DIR"), "/ps_busy.cso")))?, step: gpu.constants::<[f32; 4]>()? })
    }
    /// Whether one of the boxes has something. `linear`: the white of a strip in linear light. `ends`: see [`Floor`].
    fn something(&self, gpu: &Gpu, strip: &Tex, side: u32, linear: Option<f32>, ends: [bool; 4], boxes: &[RECT]) -> Result<bool> {
        let (w, h) = ((strip.width / side).max(1), (strip.height / side).max(1));
        let out = gpu.texture(w, h, DXGI_FORMAT_R8G8B8A8_UNORM, 1)?;
        gpu.write(&self.step, &[side as f32, linear.map_or(0.0, |v| 1.0 / v), 0.0, 0.0])?;
        gpu.pass(&out.levels[0], (w, h), &self.ps, &[Some(strip.srv.clone())], &[None, Some(self.step.clone())]);
        let (_, _, yes) = gpu.read(&out.tex)?;
        let of = |n: usize| yes.chunks_exact(4).map(|c| c[n] > 127).collect::<Vec<_>>();
        let floor = Floor { w: w as i32, h: h as i32, text: of(0), wall: of(1), ends };
        // a square is in the box when its middle is
        let s = |v: i32| (v + side as i32 / 2).div_euclid(side as i32);
        Ok(boxes.iter().any(|b| floor.something([s(b.left), s(b.top), s(b.right), s(b.bottom)])))
    }
}

pub struct Peek {
    gpu: Gpu,
    judge: Judge,
    eye: Eye,
    side: u32,
    linear: Option<f32>,
    ends: [bool; 4],
    without: Vec<isize>,
    last: Vec<RECT>,
}
impl Peek {
    /// It has a card of its own, to live in a thread of its own. `without`: windows that are not what is there, all showing.
    pub fn open(monitor: &Monitor, area: RECT, without: &[isize]) -> Result<Peek> {
        let gpu = Gpu::new(monitor.adapter.as_ref())?;
        let judge = Judge::new(&gpu)?;
        let eye = Eye::open(&gpu, monitor, area, 5.0)?;
        eye.leave_out(&without.iter().map(|h| HWND(*h as _)).collect::<Vec<_>>())?;
        eye.start()?;
        let m = &monitor.rect;
        let ends = [area.left <= m.left, area.top <= m.top, area.right >= m.right, area.bottom >= m.bottom];
        Ok(Peek { ends, judge, eye, side: (SIDE * monitor.scale).round() as u32, linear: monitor.hdr.then_some(monitor.white), without: without.to_vec(), last: vec![], gpu })
    }
    pub fn bell(&self) -> HANDLE {
        self.eye.bell()
    }
    pub fn gone(&self) -> bool {
        self.eye.gone()
    }
    /// Whether there is something in the boxes, in pixels of the desktop. None while nothing new came.
    pub fn see(&mut self, boxes: &[RECT], without: &[isize]) -> Result<Option<bool>> {
        if without != self.without {
            self.eye.leave_out(&without.iter().map(|h| HWND(*h as _)).collect::<Vec<_>>())?;
            self.without = without.to_vec();
        }
        let area = self.eye.area;
        let new = self.eye.blink(&self.gpu, &[area], &RECT::default())?;
        if self.eye.came.get() == 0 || !new && boxes == self.last {
            return Ok(None);
        }
        self.last = boxes.to_vec();
        let inside: Vec<RECT> = boxes.iter().map(|b| RECT { left: b.left - area.left, top: b.top - area.top, right: b.right - area.left, bottom: b.bottom - area.top }).collect();
        Ok(Some(self.judge.something(&self.gpu, &self.eye.strip, self.side, self.linear, self.ends, &inside)?))
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn text_is_something_and_a_floor_is_not() {
        let gpu = Gpu::new(None).unwrap();
        let judge = Judge::new(&gpu).unwrap();
        let (w, h) = (480usize, 96usize);
        let all = RECT { left: 0, top: 0, right: 480, bottom: 96 };
        let seen = |f: &dyn Fn(usize, usize) -> u8, b: RECT| {
            let px: Vec<u8> = (0..w * h).flat_map(|i| { let v = f(i % w, i / w); [v, v, v, 255] }).collect();
            judge.something(&gpu, &gpu.picture(w as u32, h as u32, &px, false).unwrap(), 12, None, [true, false, true, true], &[b]).unwrap()
        };
        assert!(!seen(&|_, _| 30, all) && !seen(&|x, _| (x / 3) as u8, all));
        // a line across, a line down, and where they meet; two panels side by side
        assert!(!seen(&|x, y| if x == 200 || y == 40 { 120 } else { 30 }, all) && !seen(&|x, _| if x < 240 { 30 } else { 60 }, all));
        // a word of 60 by 12: strokes and the room between them
        let word = |x: usize, y: usize| if (100..160).contains(&x) && (40..52).contains(&y) && (x % 7 < 2 || y % 6 == 0 && x % 7 < 5) { 220 } else { 30 };
        assert!(seen(&word, all) && !seen(&word, RECT { left: 240, ..all }));
        // clouds, dark and light, with the grain of a video: they climb over many pixels, and nothing in them is written
        for gain in [1.0, 2.5] {
            let cloud = |x: usize, y: usize| {
                let (u, v) = (x as f32, y as f32);
                let edge = 48.0 + 22.0 * (u / 37.0).sin() + 9.0 * (u / 13.0 + 1.0).sin() - v;
                let grain = ((x * 7919 + y * 104729 + x * y * 31) % 7) as f32 - 3.0;
                (gain * (28.0 + 36.0 / (1.0 + (edge / 3.0).exp())) + grain) as u8
            };
            assert!(!seen(&cloud, all));
        }
        // an empty box, a little lighter than the floor: its side under us, or all of it around
        let empty = |x: usize, y: usize| if (60..420).contains(&x) && (14..80).contains(&y) { 40 } else { 30 };
        assert!(seen(&empty, all) && seen(&empty, RECT { left: 200, top: 36, right: 280, bottom: 60 }));
    }

    /// Pages with a known answer, from tools/under-pages.py: `UNDER=folder cargo test -p soleira-glass pages -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn pages() {
        let gpu = Gpu::new(None).unwrap();
        let judge = Judge::new(&gpu).unwrap();
        let folder = std::path::PathBuf::from(std::env::var("UNDER").unwrap());
        let mut wrong = 0;
        for line in std::fs::read_to_string(folder.join("answers.txt")).unwrap().lines() {
            let v: Vec<&str> = line.split(' ').collect();
            let n = |i: usize| v[i].parse::<i32>().unwrap();
            let px = std::fs::read(folder.join(format!("{}.raw", v[0]))).unwrap();
            let yes = judge.something(&gpu, &gpu.picture(n(2) as u32, n(3) as u32, &px, false).unwrap(), 12, None, [true, false, true, true], &[RECT { left: n(4), top: n(5), right: n(6), bottom: n(7) }]).unwrap();
            let ok = yes == (v[1] == "1");
            wrong += !ok as i32;
            println!("{} {:14} something: {yes}", if ok { "ok   " } else { "WRONG" }, v[0]);
        }
        assert_eq!(wrong, 0);
    }
}
