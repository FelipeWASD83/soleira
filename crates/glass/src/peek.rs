//! Is there something to read or to click in a place of the screen? The card looks at the picture and answers yes or no for each
//! little square: text, icons and pictures have edges both ways, while an empty floor, a soft blend and a line that only divides
//! have not. The picture stays in the card.
use crate::eye::Eye;
use crate::gpu::{Gpu, Tex};
use crate::monitor::Monitor;
use windows::Win32::Foundation::{HANDLE, HWND, RECT};
use windows::Win32::Graphics::Direct3D11::{ID3D11Buffer, ID3D11PixelShader};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM;
use windows::core::Result;

/// The side of a square, in units.
const SIDE: f32 = 12.0;
/// The two ends of a panel, or two lines that cross, are not something. A small icon is.
const FEW: usize = 4;

struct Judge {
    ps: ID3D11PixelShader,
    step: ID3D11Buffer,
}
impl Judge {
    fn new(gpu: &Gpu) -> Result<Judge> {
        Ok(Judge { ps: gpu.pixel_shader(include_bytes!(concat!(env!("OUT_DIR"), "/ps_busy.cso")))?, step: gpu.constants::<[f32; 4]>()? })
    }
    /// How many squares inside the boxes have something. `linear`: the white of a strip in linear light.
    fn count(&self, gpu: &Gpu, strip: &Tex, side: u32, linear: Option<f32>, boxes: &[RECT]) -> Result<usize> {
        let (w, h) = ((strip.width / side).max(1), (strip.height / side).max(1));
        let out = gpu.texture(w, h, DXGI_FORMAT_R8G8B8A8_UNORM, 1)?;
        gpu.write(&self.step, &[side as f32, linear.map_or(0.0, |v| 1.0 / v), 0.0, 0.0])?;
        gpu.pass(&out.levels[0], (w, h), &self.ps, &[Some(strip.srv.clone())], &[None, Some(self.step.clone())]);
        let (_, _, yes) = gpu.read(&out.tex)?;
        Ok((0..w * h)
            .filter(|i| {
                let (x, y) = ((i % w * side + side / 2) as i32, (i / w * side + side / 2) as i32);
                yes[*i as usize * 4] > 127 && boxes.iter().any(|b| x >= b.left && x < b.right && y >= b.top && y < b.bottom)
            })
            .count())
    }
}

pub struct Peek {
    gpu: Gpu,
    judge: Judge,
    eye: Eye,
    side: u32,
    linear: Option<f32>,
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
        Ok(Peek { judge, eye, side: (SIDE * monitor.scale).round() as u32, linear: monitor.hdr.then_some(monitor.white), without: without.to_vec(), last: vec![], gpu })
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
        Ok(Some(self.judge.count(&self.gpu, &self.eye.strip, self.side, self.linear, &inside)? >= FEW))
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
        let count = |f: &dyn Fn(usize, usize) -> u8, b: RECT| {
            let px: Vec<u8> = (0..w * h).flat_map(|i| { let v = f(i % w, i / w); [v, v, v, 255] }).collect();
            judge.count(&gpu, &gpu.picture(w as u32, h as u32, &px, false).unwrap(), 12, None, &[b]).unwrap()
        };
        assert_eq!(count(&|_, _| 30, all), 0);
        assert_eq!(count(&|x, _| (x / 3) as u8, all), 0);
        // a line across, a line down, and where they meet
        assert!(count(&|x, y| if x == 200 || y == 40 { 120 } else { 30 }, all) < FEW);
        // two panels side by side
        assert_eq!(count(&|x, _| if x < 240 { 30 } else { 60 }, all), 0);
        // a word of 60 by 12: strokes and the room between them
        let word = |x: usize, y: usize| if (100..160).contains(&x) && (40..52).contains(&y) && (x % 7 < 2 || y % 6 == 0 && x % 7 < 5) { 220 } else { 30 };
        assert!(count(&word, all) >= FEW);
        assert_eq!(count(&word, RECT { left: 240, ..all }), 0);
    }
}
