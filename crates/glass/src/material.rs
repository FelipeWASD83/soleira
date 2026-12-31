//! Turns what is behind and a description of the shapes into the finished glass.

use crate::gpu::{Gpu, Tex, fail};
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM;
use windows::core::Result;

pub const MOST: usize = 4;
const LEVELS: u32 = 7;

/// What one piece is made of, when it is not the same as the others. Lengths in units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Own {
    /// times the depth of the look
    pub refraction: f32,
    pub frost: f32,
    /// times the light on its rim
    pub shine: f32,
    /// 0 keeps text calm, 1 hides nothing
    pub clear: f32,
    /// color and how much
    pub tint: [f32; 4],
    /// how much that color takes the place of the common one
    pub alone: f32,
}
/// A rounded box of glass, in pixels of the drawing.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub center: [f32; 2],
    pub half: [f32; 2],
    pub radius: f32,
    pub glow: f32,
    pub touch: [f32; 2],
    pub own: Option<Own>,
}
impl Piece {
    pub fn new(rect: [f32; 4], radius: f32) -> Piece {
        let half = [(rect[2] - rect[0]) / 2.0, (rect[3] - rect[1]) / 2.0];
        let center = [rect[0] + half[0], rect[1] + half[1]];
        Piece { center, half, radius: radius.min(half[0]).min(half[1]), glow: 0.0, touch: center, own: None }
    }
    pub fn made_of(self, own: Own) -> Piece {
        Piece { own: Some(own), ..self }
    }
}

/// How the glass looks, in units (1 at 100% scale).
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub bevel: f32,
    pub depth: f32,
    /// blur radius in the middle of the glass over text and windows; a quiet wallpaper is blurred much less
    pub frost: f32,
    /// 0 keeps text calm, 1 hides nothing
    pub clear: f32,
    pub dispersion: f32,
    pub light: [f32; 2],
    /// how close two pieces start to flow into each other
    pub melt: f32,
    pub shadow: f32,
    pub shade: f32,
    pub tint: [f32; 4],
    /// the color at the other end, and where both ends are, in pixels of the drawing
    pub tint_to: [f32; 3],
    pub ends: [f32; 2],
    /// the ends are the top and the bottom
    pub upright: bool,
    /// 0 dark glass, 1 light glass
    pub pale: f32,
}
impl Look {
    /// For a bar of `height` units: strong rim, calm middle.
    pub fn bar(height: f32) -> Look {
        let bevel = (height * 0.36).min(26.0);
        Look { bevel, depth: bevel * 2.2 + 9.0, frost: 9.0, clear: 0.0, dispersion: 0.17, light: [-0.42, -0.91], melt: 22.0, shadow: 22.0, shade: 0.85, tint: [0.0; 4], tint_to: [0.0; 3], ends: [0.0, 1.0], upright: false, pale: 0.0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Lens {
    pub piece: Piece,
    pub bevel: f32,
    pub depth: f32,
    pub veil: f32,
    /// what the drop takes from the icon on it: colour and how much
    pub color: [f32; 4],
    pub presence: f32,
}

pub enum Mark<'a> {
    Shape { rect: [f32; 4], radius: f32, color: [f32; 4] },
    Shadow { rect: [f32; 4], radius: f32, color: [f32; 4], soft: f32 },
    Picture { rect: [f32; 4], picture: &'a Tex, alpha: f32 },
    /// the shadow a picture throws, with its own outline
    Cast { rect: [f32; 4], picture: &'a Tex, alpha: f32, soft: f32 },
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Frame {
    res: [f32; 4],
    look: [f32; 4],
    desk: [f32; 4],
    boxes: [[f32; 4]; MOST],
    shape: [[f32; 4]; MOST],
    glow: [[f32; 4]; MOST],
    own: [[f32; 4]; MOST],
    hue: [[f32; 4]; MOST],
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
    tint: [f32; 4],
    tint_to: [f32; 4],
    lens: [f32; 4],
    lens_a: [f32; 4],
    lens_b: [f32; 4],
    lens_c: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct One {
    rect: [f32; 4],
    color: [f32; 4],
    more: [f32; 4],
}

/// What the glass is drawn over.
pub struct Behind<'a> {
    pub strip: &'a Tex,
    /// where the drawing starts inside the strip
    pub from: [f32; 2],
    /// linear light (HDR) with this much white, or None when the strip already has sRGB values
    pub linear: Option<f32>,
}

pub struct Material {
    desk: ID3D11PixelShader,
    down: ID3D11PixelShader,
    glass: ID3D11PixelShader,
    mark_vs: ID3D11VertexShader,
    mark: ID3D11PixelShader,
    frame: ID3D11Buffer,
    step: ID3D11Buffer,
    one: ID3D11Buffer,
    over: ID3D11BlendState,
    scene: Option<Tex>,
}

macro_rules! code {
    ($n:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/", $n, ".cso"))
    };
}
/// corner exponent of the original: rounder than a circle joins
const CORNER: f32 = 2.45;

impl Material {
    pub fn new(gpu: &Gpu) -> Result<Material> {
        let (mut vs, mut over) = (None, None);
        let blend = D3D11_RENDER_TARGET_BLEND_DESC {
            BlendEnable: true.into(),
            SrcBlend: D3D11_BLEND_ONE,
            DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D11_BLEND_OP_ADD,
            SrcBlendAlpha: D3D11_BLEND_ONE,
            DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
            BlendOpAlpha: D3D11_BLEND_OP_ADD,
            RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
        };
        unsafe {
            gpu.device.CreateVertexShader(code!("vs_mark"), None, Some(&mut vs))?;
            gpu.device.CreateBlendState(&D3D11_BLEND_DESC { RenderTarget: [blend; 8], ..Default::default() }, Some(&mut over))?;
        }
        Ok(Material {
            desk: gpu.pixel_shader(code!("ps_desk"))?,
            down: gpu.pixel_shader(code!("ps_down"))?,
            glass: gpu.pixel_shader(code!("ps_glass"))?,
            mark_vs: vs.ok_or_else(|| fail("no vertex shader"))?,
            mark: gpu.pixel_shader(code!("ps_mark"))?,
            frame: gpu.constants::<Frame>()?,
            step: gpu.constants::<[f32; 4]>()?,
            one: gpu.constants::<One>()?,
            over: over.ok_or_else(|| fail("no blend"))?,
            scene: None,
        })
    }

    /// Lets the textures go: a style without glass on screen should not hold the card.
    pub fn rest(&mut self) {
        self.scene = None;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, gpu: &Gpu, out: &ID3D11RenderTargetView, size: (u32, u32), scale: f32, behind: &Behind, pieces: &[Piece], look: &Look, lens: Option<&Lens>, marks: &[Mark], presence: f32, renew: bool) -> Result<()> {
        assert!(!pieces.is_empty() && pieces.len() <= MOST);
        let fresh = self.scene.as_ref().is_none_or(|t| (t.width, t.height) != size);
        if fresh {
            self.scene = None;
            self.scene = Some(gpu.texture(size.0, size.1, DXGI_FORMAT_R8G8B8A8_UNORM, LEVELS)?);
        }
        let scene = self.scene.as_ref().unwrap();
        let k = scale;
        let l = (look.light[0].powi(2) + look.light[1].powi(2)).sqrt().max(1e-3);
        let mut f = Frame {
            res: [size.0 as f32, size.1 as f32, k, pieces.len() as f32],
            look: [1.0 / behind.linear.unwrap_or(1.0), if behind.linear.is_some() { 0.0 } else { 1.0 }, behind.from[0], behind.from[1]],
            desk: [behind.strip.width as f32, behind.strip.height as f32, presence, look.pale],
            boxes: [[0.0; 4]; MOST],
            shape: [[0.0; 4]; MOST],
            glow: [[0.0; 4]; MOST],
            own: [[0.0; 4]; MOST],
            hue: [[0.0; 4]; MOST],
            a: [look.bevel * k, look.depth * k, (look.frost * k).max(1.0).log2(), look.clear],
            b: [look.dispersion, look.light[0] / l, look.light[1] / l, look.melt * k],
            c: [look.shadow * k, look.shade, look.ends[0], look.ends[1]],
            tint: look.tint,
            tint_to: [look.tint_to[0], look.tint_to[1], look.tint_to[2], look.upright as u8 as f32],
            lens: [0.0, 0.0, 1.0, 1.0],
            lens_a: [1.0; 4],
            lens_b: [0.0; 4],
            lens_c: [0.0; 4],
        };
        for (i, p) in pieces.iter().enumerate() {
            f.boxes[i] = [p.center[0], p.center[1], p.half[0], p.half[1]];
            f.shape[i] = [p.radius, CORNER, p.glow, p.own.map_or(look.clear, |o| o.clear)];
            f.glow[i] = [p.touch[0], p.touch[1], 0.0, 0.0];
            let o = p.own.unwrap_or(Own { refraction: 1.0, frost: look.frost, shine: 1.0, clear: look.clear, tint: look.tint, alone: 0.0 });
            f.own[i] = [o.refraction, (o.frost * k).max(1.0).log2(), o.tint[3], o.shine];
            f.hue[i] = [o.tint[0], o.tint[1], o.tint[2], o.alone];
        }
        if let Some(l) = lens {
            f.lens = [l.piece.center[0], l.piece.center[1], l.piece.half[0], l.piece.half[1]];
            f.lens_a = [l.piece.radius, CORNER, l.bevel * k, l.depth * k];
            f.lens_b = [look.dispersion * 0.8, l.presence, l.veil, 0.0];
            f.lens_c = l.color;
        }
        gpu.write(&self.frame, &f)?;
        let buffers = [Some(self.frame.clone()), Some(self.step.clone())];
        if renew || fresh {
            gpu.pass(&scene.levels[0], size, &self.desk, &[Some(behind.strip.srv.clone())], &buffers);
            for i in 1..scene.levels.len() {
                let s = scene.size(i);
                gpu.write(&self.step, &[s.0 as f32, s.1 as f32, 0.0, 0.0])?;
                gpu.pass(&scene.levels[i], s, &self.down, &[Some(scene.each[i - 1].clone())], &buffers);
            }
        }
        gpu.pass(out, size, &self.glass, &[Some(scene.srv.clone())], &buffers);
        if marks.is_empty() {
            return Ok(());
        }
        let c = &gpu.ctx;
        unsafe {
            c.OMSetBlendState(&self.over, None, u32::MAX);
            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            c.VSSetShader(&self.mark_vs, None);
            c.PSSetShader(&self.mark, None);
            let all = [Some(self.frame.clone()), Some(self.step.clone()), Some(self.one.clone())];
            c.VSSetConstantBuffers(0, Some(&all));
            c.PSSetConstantBuffers(0, Some(&all));
        }
        for m in marks {
            let (rect, color, more, pic) = match m {
                Mark::Shape { rect, radius, color } => (rect, *color, [*radius, 0.0, 0.0, 0.0], None),
                Mark::Shadow { rect, radius, color, soft } => (rect, *color, [*radius, 2.0, *soft, 0.0], None),
                Mark::Picture { rect, picture, alpha } => (rect, [1.0, 1.0, 1.0, *alpha], [0.0, 1.0, 0.0, 0.0], Some(picture.srv.clone())),
                Mark::Cast { rect, picture, alpha, soft } => (rect, [0.0, 0.0, 0.0, *alpha], [0.0, 3.0, *soft, 0.0], Some(picture.srv.clone())),
            };
            gpu.write(&self.one, &One { rect: *rect, color, more })?;
            unsafe {
                if pic.is_some() {
                    c.PSSetShaderResources(0, Some(&[pic]));
                }
                c.Draw(4, 0);
            }
        }
        unsafe { c.OMSetBlendState(None, None, u32::MAX) };
        Ok(())
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn the_numbers_have_the_layout_the_shader_expects() {
        assert_eq!(size_of::<Frame>(), 16 * (3 + 5 * MOST + 9));
        assert_eq!(std::mem::offset_of!(Frame, a), 16 * (3 + 5 * MOST));
    }
}
