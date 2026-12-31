//! Pictures and words for the compositor of Windows: icons with their shadow already in them, badges, names. They are made
//! once, by the processor, and from then on only moved: a graphics card that falls takes none of them away.
use soleira_shell::icon::Icon;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Foundation::Size;
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::UI::Composition::*;
use windows::Win32::Foundation::{HMODULE, POINT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Composition::{ICompositionDrawingSurfaceInterop, ICompositorInterop};
use windows::core::*;

/// Something that was drawn, in pixels.
#[derive(Clone, Debug)]
pub struct Tile {
    pub brush: CompositionSurfaceBrush,
    pub size: [f32; 2],
}

pub struct Ink {
    comp: Compositor,
    graphics: CompositionGraphicsDevice,
    write: IDWriteFactory,
}

pub fn paint_of(c: [f32; 3], a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a }
}

impl Ink {
    pub fn new(comp: &Compositor) -> Result<Ink> {
        unsafe {
            let mut device = None;
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, None)?;
            let device: ID3D11Device = device.ok_or_else(Error::empty)?;
            let d2d = D2D1CreateDevice(&device.cast::<IDXGIDevice>()?, None)?;
            let graphics = comp.cast::<ICompositorInterop>()?.CreateGraphicsDevice(&d2d)?;
            Ok(Ink { comp: comp.clone(), graphics, write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? })
        }
    }

    pub fn draw(&self, w: u32, h: u32, f: impl FnOnce(&ID2D1DeviceContext) -> Result<()>) -> Result<Tile> {
        let (w, h) = (w.max(1), h.max(1));
        let s = self.graphics.CreateDrawingSurface(Size { Width: w as f32, Height: h as f32 }, DirectXPixelFormat::B8G8R8A8UIntNormalized, DirectXAlphaMode::Premultiplied)?;
        let door: ICompositionDrawingSurfaceInterop = s.cast()?;
        unsafe {
            let mut at = POINT::default();
            let c: ID2D1DeviceContext = door.BeginDraw(None, &mut at)?;
            c.SetDpi(96.0, 96.0);
            c.SetTransform(&Matrix3x2 { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, m31: at.x as f32, m32: at.y as f32 });
            c.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            c.Clear(Some(&D2D1_COLOR_F::default()));
            let done = f(&c);
            door.EndDraw()?;
            done?;
        }
        let brush = self.comp.CreateSurfaceBrushWithSurface(&s)?;
        brush.SetStretch(CompositionStretch::Fill)?;
        Ok(Tile { brush, size: [w as f32, h as f32] })
    }

    /// A square of premultiplied BGRA, as it is.
    pub fn picture(&self, side: u32, bits: &[u8]) -> Result<Tile> {
        assert!(bits.len() >= (side * side * 4) as usize);
        self.draw(side, side, |c| unsafe {
            let how = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
            let b = c.cast::<ID2D1RenderTarget>()?.CreateBitmap(D2D_SIZE_U { width: side, height: side }, Some(bits.as_ptr() as _), side * 4, &how)?;
            c.cast::<ID2D1RenderTarget>()?.DrawBitmap(&b, None, 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None);
            Ok(())
        })
    }

    /// One line. What does not fit in `most` ends in three dots.
    pub fn words(&self, s: &str, size: f32, bold: bool, color: [f32; 3], most: f32) -> Result<Tile> {
        unsafe {
            let weight = if bold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
            let format = self.write.CreateTextFormat(w!("Segoe UI Variable Text"), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!(""))?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let dots = self.write.CreateEllipsisTrimmingSign(&format)?;
            format.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots)?;
            // one line is one line, whatever a title has inside
            let text: Vec<u16> = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().encode_utf16().take(400).collect();
            let layout = self.write.CreateTextLayout(&text, &format, most.max(8.0), size * 2.0)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut m)?;
            self.draw(m.width.ceil() as u32 + 2, m.height.ceil() as u32, |c| {
                let b = c.CreateSolidColorBrush(&paint_of(color, 1.0), None)?;
                c.DrawTextLayout(windows::Foundation::Numerics::Vector2 { x: 0.0, y: 0.0 }, &layout, &b, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
                Ok(())
            })
        }
    }

    /// The number of things a program wants to say, or only that it wants something.
    pub fn badge(&self, count: Option<u32>, h: f32) -> Result<Tile> {
        let Some(n) = count else {
            return self.pill(h * 0.62, h * 0.62, |_, _| Ok(()));
        };
        let s: Vec<u16> = if n > 99 { "99+".into() } else { n.to_string() }.encode_utf16().collect();
        unsafe {
            let format = self.write.CreateTextFormat(w!("Segoe UI Variable Small"), None, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, h * 0.66, w!(""))?;
            let layout = self.write.CreateTextLayout(&s, &format, 400.0, h)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut m)?;
            let w = (m.width + h * 0.56).max(h).ceil();
            self.pill(w, h, |c, b| {
                c.DrawTextLayout(windows::Foundation::Numerics::Vector2 { x: (w - m.width) / 2.0, y: (h - m.height) / 2.0 }, &layout, b, D2D1_DRAW_TEXT_OPTIONS_NONE);
                Ok(())
            })
        }
    }
    fn pill(&self, w: f32, h: f32, on: impl FnOnce(&ID2D1DeviceContext, &ID2D1SolidColorBrush) -> Result<()>) -> Result<Tile> {
        self.draw(w.ceil() as u32, h.ceil() as u32, |c| unsafe {
            let whole = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: 0.0, top: 0.0, right: w, bottom: h }, radiusX: h / 2.0, radiusY: h / 2.0 };
            c.FillRoundedRectangle(&whole, &c.CreateSolidColorBrush(&paint_of([0.86, 0.16, 0.22], 1.0), None)?);
            on(c, &c.CreateSolidColorBrush(&paint_of([1.0; 3], 1.0), None)?)
        })
    }
}

/// Room around an icon for the shadow that is baked with it.
pub fn margin(side: u32) -> u32 {
    (side as f32 * 0.32).ceil() as u32
}

/// A square made smaller or bigger with a soft kernel, so that thin lines of an icon neither break nor shine.
fn fit(bits: &[u8], from: usize, to: usize) -> Vec<f32> {
    let ratio = from as f32 / to as f32;
    let wide = ratio.max(1.0);
    // Mitchell and Netravali, 1/3 and 1/3
    let kernel = |x: f32| {
        let x = x.abs();
        if x < 1.0 { (7.0 * x * x * x - 12.0 * x * x + 16.0 / 3.0) / 6.0 } else if x < 2.0 { (-7.0 / 3.0 * x * x * x + 12.0 * x * x - 20.0 * x + 32.0 / 3.0) / 6.0 } else { 0.0 }
    };
    let taps: Vec<Vec<(usize, f32)>> = (0..to)
        .map(|i| {
            let c = (i as f32 + 0.5) * ratio - 0.5;
            let mut t: Vec<(usize, f32)> = ((c - 2.0 * wide).ceil() as i32..=(c + 2.0 * wide).floor() as i32).map(|j| (j.clamp(0, from as i32 - 1) as usize, kernel((j as f32 - c) / wide))).collect();
            let sum: f32 = t.iter().map(|x| x.1).sum();
            t.iter_mut().for_each(|x| x.1 /= sum);
            t
        })
        .collect();
    let mut across = vec![0.0f32; to * from * 4];
    for y in 0..from {
        for (x, t) in taps.iter().enumerate() {
            for (j, w) in t {
                for c in 0..4 {
                    across[(y * to + x) * 4 + c] += bits[(y * from + j) * 4 + c] as f32 / 255.0 * w;
                }
            }
        }
    }
    let mut out = vec![0.0f32; to * to * 4];
    for (y, t) in taps.iter().enumerate() {
        for (j, w) in t {
            for x in 0..to * 4 {
                out[y * to * 4 + x] += across[j * to * 4 + x] * w;
            }
        }
    }
    for p in out.chunks_exact_mut(4) {
        p[3] = p[3].clamp(0.0, 1.0);
        for c in 0..3 {
            p[c] = p[c].clamp(0.0, p[3]);
        }
    }
    out
}
/// An icon at `side` pixels and nothing else.
pub fn small(icon: &Icon, side: u32) -> Vec<u8> {
    fit(&icon.bits, icon.side as usize, side as usize).into_iter().map(|v| (v * 255.0).round() as u8).collect()
}
fn soften(a: &[f32], side: usize, sigma: f32) -> Vec<f32> {
    let r = (sigma * 3.0).ceil() as i32;
    let w: Vec<f32> = (-r..=r).map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp()).collect();
    let sum: f32 = w.iter().sum();
    let pass = |from: &[f32], step: usize, next: usize| {
        let mut out = vec![0.0; from.len()];
        for line in 0..side {
            for i in 0..side as i32 {
                out[line * next + i as usize * step] = (-r..=r).filter(|d| (0..side as i32).contains(&(i + d))).map(|d| from[line * next + (i + d) as usize * step] * w[(d + r) as usize]).sum::<f32>() / sum;
            }
        }
        out
    };
    pass(&pass(a, 1, side), side, 1)
}
/// An icon at `side` pixels that floats a little: a wide shade below it and a close one. The picture is
/// `side + 2 * margin(side)` wide.
pub fn bake(icon: &Icon, side: u32, light: bool) -> Vec<u8> {
    let (s, m) = (side as usize, margin(side) as usize);
    let all = s + 2 * m;
    let small = fit(&icon.bits, icon.side as usize, s);
    let cover = |down: f32| {
        let down = down.round() as usize;
        let mut a = vec![0.0f32; all * all];
        for y in 0..s {
            for x in 0..s {
                a[(y + m + down) * all + x + m] = small[(y * s + x) * 4 + 3];
            }
        }
        a
    };
    let w = side as f32;
    let (far, near) = (soften(&cover(w * 0.09), all, w * 0.092), soften(&cover(w * 0.02), all, (w * 0.025).max(0.6)));
    let k = if light { 0.55 } else { 1.0 };
    let mut out = vec![0u8; all * all * 4];
    for y in 0..all {
        for x in 0..all {
            let i = y * all + x;
            let (a, b) = (far[i] * 0.34 * k, near[i] * 0.26 * k);
            let shade = a + b - a * b;
            let p = if (m..m + s).contains(&x) && (m..m + s).contains(&y) { &small[((y - m) * s + x - m) * 4..][..4] } else { &[0.0; 4] };
            for c in 0..3 {
                out[i * 4 + c] = (p[c] * 255.0).round() as u8;
            }
            out[i * 4 + 3] = ((p[3] + shade * (1.0 - p[3])) * 255.0).round() as u8;
        }
    }
    out
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn a_plain_square_stays_plain_and_throws_a_shadow_below() {
        let icon = Icon { side: 90, bits: [30u8, 60, 120, 255].repeat(90 * 90), color: [1.0; 3] };
        for side in [40u32, 61, 130] {
            let b = bake(&icon, side, false);
            let (m, all) = (margin(side) as usize, (side + 2 * margin(side)) as usize);
            let at = |x: usize, y: usize| &b[(y * all + x) * 4..][..4];
            assert_eq!(b.len(), all * all * 4);
            assert_eq!(at(all / 2, all / 2), [30, 60, 120, 255]);
            let (above, below) = (at(all / 2, m - 3)[3], at(all / 2, m + side as usize + 2)[3]);
            assert!(below > above + 10 && below < 150, "{above} {below}");
            // and it ends before the end of the picture: no line where it would be cut
            assert!((0..all).all(|i| at(i, 0)[3] < 3 && at(i, all - 1)[3] < 3 && at(0, i)[3] < 3), "side {side}");
        }
    }
}
