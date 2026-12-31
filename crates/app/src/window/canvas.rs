//! Where the window is drawn: Direct2D over the same device that makes the glass, so a sample of glass is the glass itself.
use soleira_glass::gpu::{Gpu, Tex};
use std::cell::RefCell;
use std::collections::HashMap;
use windows::Foundation::Numerics::{Matrix3x2, Vector2};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::*;

pub type Rgb = [f32; 3];
/// left, top, width, height
pub type Box = [f32; 4];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Font {
    /// the letters of signs and doors, for names
    Title,
    Text,
    Strong,
    Icon,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum At {
    Left,
    Middle,
    Right,
}

#[derive(Clone)]
pub struct Canvas {
    pub gpu: Gpu,
    pub c: ID2D1DeviceContext,
    pub factory: ID2D1Factory,
    write: IDWriteFactory,
    brush: ID2D1SolidColorBrush,
    formats: std::rc::Rc<RefCell<HashMap<(Font, u32), IDWriteTextFormat>>>,
}

pub fn paint(c: Rgb, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a }
}
pub fn rect(b: Box) -> D2D_RECT_F {
    D2D_RECT_F { left: b[0], top: b[1], right: b[0] + b[2], bottom: b[1] + b[3] }
}
pub fn round(b: Box, r: f32) -> D2D1_ROUNDED_RECT {
    let r = r.min(b[2] / 2.0).min(b[3] / 2.0).max(0.0);
    D2D1_ROUNDED_RECT { rect: rect(b), radiusX: r, radiusY: r }
}
fn how(options: D2D1_BITMAP_OPTIONS, alpha: D2D1_ALPHA_MODE) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: alpha }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: options, ..Default::default() }
}

impl Canvas {
    pub fn new() -> Result<Canvas> {
        // the big card has the bar to draw, and maybe a game
        Canvas::on_card(Gpu::away_from_the_big_card()?)
    }
    pub fn on_card(gpu: Gpu) -> Result<Canvas> {
        unsafe {
            let device = D2D1CreateDevice(&gpu.device.cast::<IDXGIDevice>()?, None)?;
            let c = device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let factory = device.GetFactory()?;
            c.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = c.CreateSolidColorBrush(&paint([1.0; 3], 1.0), None)?;
            Ok(Canvas { gpu, c, factory, write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?, brush, formats: Default::default() })
        }
    }

    /// A chain of frames for a window.
    pub fn chain(&self, hwnd: HWND, w: u32, h: u32) -> Result<IDXGISwapChain1> {
        unsafe {
            let d = DXGI_SWAP_CHAIN_DESC1 {
                Width: w.max(1),
                Height: h.max(1),
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_NONE,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                ..Default::default()
            };
            soleira_glass::gpu::factory()?.CreateSwapChainForHwnd(&self.gpu.device, hwnd, &d, None, None)
        }
    }
    /// A chain of frames for the compositor, where nothing drawn is nothing in the way. Without the bell that the glass waits for,
    /// which the software card does not have.
    pub fn loose_chain(gpu: &Gpu, w: u32, h: u32) -> Result<IDXGISwapChain1> {
        let d = DXGI_SWAP_CHAIN_DESC1 {
            Width: w.max(1),
            Height: h.max(1),
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            ..Default::default()
        };
        unsafe { soleira_glass::gpu::factory()?.CreateSwapChainForComposition(&gpu.device, &d, None) }
    }
    pub fn target(&self, chain: &IDXGISwapChain1) -> Result<ID2D1Bitmap1> {
        unsafe { self.c.CreateBitmapFromDxgiSurface(&chain.GetBuffer::<IDXGISurface>(0)?, Some(&how(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_ALPHA_MODE_IGNORE))) }
    }
    /// Of a [`Canvas::loose_chain`].
    pub fn clear_target(&self, swap: &IDXGISwapChain1) -> Result<ID2D1Bitmap1> {
        unsafe { self.c.CreateBitmapFromDxgiSurface(&swap.GetBuffer::<IDXGISurface>(0)?, Some(&how(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_ALPHA_MODE_PREMULTIPLIED))) }
    }
    /// A picture to draw on and to draw with.
    pub fn sheet(&self, w: u32, h: u32) -> Result<ID2D1Bitmap1> {
        unsafe { self.c.CreateBitmap(D2D_SIZE_U { width: w.max(1), height: h.max(1) }, None, 0, &how(D2D1_BITMAP_OPTIONS_TARGET, D2D1_ALPHA_MODE_PREMULTIPLIED)) }
    }
    /// The same memory of a texture, for Direct2D.
    pub fn over(&self, t: &Tex) -> Result<ID2D1Bitmap1> {
        unsafe { self.c.CreateBitmapFromDxgiSurface(&t.tex.cast::<IDXGISurface>()?, Some(&how(D2D1_BITMAP_OPTIONS_TARGET, D2D1_ALPHA_MODE_PREMULTIPLIED))) }
    }
    /// Premultiplied, blue first.
    pub fn picture(&self, w: u32, h: u32, bits: &[u8]) -> Result<ID2D1Bitmap1> {
        assert!(bits.len() >= (w * h * 4) as usize);
        unsafe { self.c.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(bits.as_ptr() as _), w * 4, &how(D2D1_BITMAP_OPTIONS_NONE, D2D1_ALPHA_MODE_PREMULTIPLIED)) }
    }
    /// Draws on something, `k` pixels for each unit.
    pub fn on(&self, target: &ID2D1Bitmap1, k: f32, f: impl FnOnce(&Canvas) -> Result<()>) -> Result<()> {
        unsafe {
            self.c.SetTarget(target);
            self.c.SetDpi(96.0 * k, 96.0 * k);
            self.c.BeginDraw();
            self.c.SetTransform(&Matrix3x2::identity());
            self.c.Clear(Some(&D2D1_COLOR_F::default()));
            let done = f(self);
            let ended = self.c.EndDraw(None, None);
            self.c.SetTarget(None);
            done.and(ended)
        }
    }

    pub fn with(&self, c: Rgb, a: f32) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&paint(c, a)) };
        &self.brush
    }
    pub fn fill(&self, b: Box, r: f32, c: Rgb, a: f32) {
        unsafe { self.c.FillRoundedRectangle(&round(b, r), self.with(c, a)) };
    }
    /// A line inside the box, all around.
    pub fn line(&self, b: Box, r: f32, c: Rgb, a: f32, w: f32) {
        let e = w / 2.0;
        unsafe { self.c.DrawRoundedRectangle(&round([b[0] + e, b[1] + e, b[2] - w, b[3] - w], r - e), self.with(c, a), w, None) };
    }
    pub fn dot(&self, x: f32, y: f32, r: f32, c: Rgb, a: f32) {
        self.fill([x - r, y - r, 2.0 * r, 2.0 * r], r, c, a);
    }
    pub fn image(&self, i: &ID2D1Bitmap1, b: Box, a: f32) {
        unsafe { self.c.DrawBitmap(i, Some(&rect(b)), a, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) };
    }
    /// Colors along a line, from one point to another.
    pub fn blend(&self, stops: &[(f32, Rgb, f32)], a: [f32; 2], b: [f32; 2]) -> Result<ID2D1LinearGradientBrush> {
        unsafe {
            let stops: Vec<D2D1_GRADIENT_STOP> = stops.iter().map(|s| D2D1_GRADIENT_STOP { position: s.0, color: paint(s.1, s.2) }).collect();
            let all = self.c.CreateGradientStopCollection(&stops, D2D1_COLOR_SPACE_SRGB, D2D1_COLOR_SPACE_SRGB, D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_EXTEND_MODE_CLAMP, D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED)?;
            self.c.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { x: a[0], y: a[1] }, endPoint: Vector2 { x: b[0], y: b[1] } }, None, &all)
        }
    }
    /// Light that falls on something: strong in the middle, and nothing at the edge.
    pub fn glow(&self, x: f32, y: f32, rx: f32, ry: f32, c: Rgb, a: f32) {
        unsafe {
            let stops = [(0.0, a), (0.45, a * 0.42), (1.0, 0.0)].map(|s| D2D1_GRADIENT_STOP { position: s.0, color: paint(c, s.1) });
            let Ok(all) = self.c.CreateGradientStopCollection(&stops, D2D1_COLOR_SPACE_SRGB, D2D1_COLOR_SPACE_SRGB, D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_EXTEND_MODE_CLAMP, D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED) else { return };
            let how = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: Vector2 { x, y }, radiusX: rx, radiusY: ry, ..Default::default() };
            if let Ok(b) = self.c.CreateRadialGradientBrush(&how, None, &all) {
                self.c.FillRectangle(&rect([x - rx, y - ry, 2.0 * rx, 2.0 * ry]), &b);
            }
        }
    }
    /// Only inside a rounded box, until `free`.
    pub fn inside(&self, b: Box, r: f32) -> Result<()> {
        unsafe {
            let shape = self.factory.CreateRoundedRectangleGeometry(&round(b, r))?;
            let l = D2D1_LAYER_PARAMETERS1 {
                contentBounds: rect(b),
                geometricMask: std::mem::ManuallyDrop::new(Some(shape.cast()?)),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                ..Default::default()
            };
            self.c.PushLayer(&l, None);
            drop(std::mem::ManuallyDrop::into_inner(l.geometricMask));
        }
        Ok(())
    }
    pub fn free(&self) {
        unsafe { self.c.PopLayer() };
    }
    pub fn cut(&self, b: Box) {
        unsafe { self.c.PushAxisAlignedClip(&rect(b), D2D1_ANTIALIAS_MODE_ALIASED) };
    }
    pub fn uncut(&self) {
        unsafe { self.c.PopAxisAlignedClip() };
    }

    fn format(&self, f: Font, size: f32) -> Result<IDWriteTextFormat> {
        let key = (f, (size * 8.0) as u32);
        if let Some(x) = self.formats.borrow().get(&key) {
            return Ok(x.clone());
        }
        let (family, weight) = match f {
            Font::Title => (w!("Bahnschrift"), DWRITE_FONT_WEIGHT_SEMI_BOLD),
            Font::Text => (w!("Segoe UI Variable Text"), DWRITE_FONT_WEIGHT_NORMAL),
            Font::Strong => (w!("Segoe UI Variable Text"), DWRITE_FONT_WEIGHT_SEMI_BOLD),
            Font::Icon => (w!("Segoe Fluent Icons"), DWRITE_FONT_WEIGHT_NORMAL),
        };
        let x = unsafe { self.write.CreateTextFormat(family, None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!(""))? };
        self.formats.borrow_mut().insert(key, x.clone());
        Ok(x)
    }
    fn layout(&self, s: &str, f: Font, size: f32, w: f32, lines: bool) -> Result<IDWriteTextLayout> {
        unsafe {
            let format = self.format(f, size)?;
            let text: Vec<u16> = s.encode_utf16().take(1000).collect();
            let l = self.write.CreateTextLayout(&text, &format, w.max(1.0), 1000.0)?;
            if !lines {
                l.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                let dots = self.write.CreateEllipsisTrimmingSign(&format)?;
                l.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots)?;
            }
            Ok(l)
        }
    }
    /// How much room a text takes, without the space at its end.
    pub fn size(&self, s: &str, f: Font, size: f32) -> [f32; 2] {
        let mut m = DWRITE_TEXT_METRICS::default();
        if let Ok(l) = self.layout(s, f, size, 4000.0, false) {
            let _ = unsafe { l.GetMetrics(&mut m) };
        }
        [m.widthIncludingTrailingWhitespace, m.height]
    }
    /// One line, in the middle of the height of the box. What does not fit ends in dots.
    pub fn text(&self, s: &str, f: Font, size: f32, c: Rgb, b: Box, at: At) {
        self.write_in(s, f, size, c, 1.0, b, at);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn write_in(&self, s: &str, f: Font, size: f32, c: Rgb, a: f32, b: Box, at: At) {
        let Ok(l) = self.layout(s, f, size, b[2], false) else { return };
        unsafe {
            let _ = l.SetTextAlignment(match at {
                At::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                At::Middle => DWRITE_TEXT_ALIGNMENT_CENTER,
                At::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            });
            let mut m = DWRITE_TEXT_METRICS::default();
            let _ = l.GetMetrics(&mut m);
            self.c.cast::<ID2D1RenderTarget>().unwrap().DrawTextLayout(Vector2 { x: b[0], y: b[1] + (b[3] - m.height) / 2.0 }, &l, self.with(c, a), D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
    }
    /// Up to two lines in the middle of a box, from its top. What does not fit ends in dots.
    pub fn two_lines(&self, s: &str, size: f32, c: Rgb, a: f32, b: Box) {
        let Ok(l) = self.layout(s, Font::Text, size, b[2], true) else { return };
        unsafe {
            let _ = l.SetMaxHeight(b[3]);
            let _ = l.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
            if let Ok(f) = self.format(Font::Text, size)
                && let Ok(dots) = self.write.CreateEllipsisTrimmingSign(&f)
            {
                let _ = l.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots);
            }
            self.c.cast::<ID2D1RenderTarget>().unwrap().DrawTextLayout(Vector2 { x: b[0], y: b[1] }, &l, self.with(c, a), D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
    }
    /// As many lines as it takes, from the top. Returns how tall it was; with no color it only measures.
    pub fn lines(&self, s: &str, size: f32, c: Option<Rgb>, x: f32, y: f32, w: f32) -> f32 {
        let Ok(l) = self.layout(s, Font::Text, size, w, true) else { return 0.0 };
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe {
            let _ = l.GetMetrics(&mut m);
            if let Some(c) = c {
                self.c.cast::<ID2D1RenderTarget>().unwrap().DrawTextLayout(Vector2 { x, y }, &l, self.with(c, 1.0), D2D1_DRAW_TEXT_OPTIONS_NONE);
            }
        }
        m.height
    }
}
