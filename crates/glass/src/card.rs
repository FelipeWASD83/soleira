//! A graphics card made ready away from the main thread. The first time a driver meets the shaders of the glass it compiles them
//! when they are first used, and an integrated card was measured taking 4.5 seconds: the bars wear the frost meanwhile, and
//! nothing stops moving. Never make a card in the thread that moves things: `soleira-proof birth` shows what it costs.
use crate::gpu::{fail, Gpu};
use crate::material::{Behind, Look, Material, Piece};
use crate::monitor::Monitor;
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::IDXGIAdapter1;
use windows::core::Result;

pub struct Card {
    pub gpu: Gpu,
    /// keeps the compiled shaders alive while the card is in use
    _warm: Material,
}
impl std::fmt::Debug for Card {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.gpu.name)
    }
}
// A device is free to change threads as long as one at a time draws with it, and the thread that made it lets go of everything.
unsafe impl Send for Card {}

/// What a thread needs to make a card.
pub struct Order {
    adapter: Option<IDXGIAdapter1>,
    white: Option<f32>,
}
unsafe impl Send for Order {}
impl Order {
    pub fn of(m: &Monitor) -> Order {
        Order { adapter: m.adapter.clone(), white: m.hdr.then_some(m.white) }
    }
    /// Takes as long as the driver wants. Everything the glass uses was used once when it comes back.
    pub fn make(self) -> Result<Card> {
        let gpu = Gpu::new(self.adapter.as_ref())?;
        let mut warm = Material::new(&gpu)?;
        let (w, h) = (256, 96);
        let out = gpu.texture(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, 1)?;
        let strip = gpu.texture(w, h, if self.white.is_some() { DXGI_FORMAT_R16G16B16A16_FLOAT } else { DXGI_FORMAT_B8G8R8A8_UNORM }, 1)?;
        let behind = Behind { strip: &strip, from: [0.0, 0.0], linear: self.white };
        warm.draw(&gpu, &out.levels[0], (w, h), 1.0, &behind, &[Piece::new([20.0, 20.0, 236.0, 76.0], 16.0)], &Look::bar(42.0), None, &[], 1.0, true)?;
        unsafe {
            let mut done = None;
            gpu.device.CreateQuery(&D3D11_QUERY_DESC { Query: D3D11_QUERY_EVENT, MiscFlags: 0 }, Some(&mut done))?;
            let done = done.ok_or_else(|| fail("no query"))?;
            gpu.ctx.End(&done);
            gpu.ctx.Flush();
            // the answer is "not yet" (S_FALSE, which is no error) or a 1 in the place given
            let (start, mut yes) = (Instant::now(), 0i32);
            while yes == 0 && start.elapsed() < Duration::from_secs(20) {
                gpu.ctx.GetData(&done, Some(&mut yes as *mut _ as _), 4, 0)?;
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        warm.rest();
        Ok(Card { gpu, _warm: warm })
    }
}
