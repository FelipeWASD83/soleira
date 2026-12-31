//! The window right behind one taskbar and everything the compositor of Windows shows in it. The frosted layers live here
//! and need no graphics card of ours; the glass, when there is one, is one more layer on top of them.
use crate::effect;
use crate::style::{Levels, MOST, TRAY};
use soleira_glass::surface::{self, Chain};
use std::time::Duration;
use windows::Foundation::Numerics::{Vector2, Vector3};
use windows::Foundation::TimeSpan;
use windows::Graphics::SizeInt32;
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::{ICompositorDesktopInterop, ICompositorInterop};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// What is on the screen in one instant, in pixels of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    pub pieces: [Option<[f32; 4]>; MOST],
    /// how much of each piece is not inside another one
    pub free: [f32; MOST],
    pub radius: [f32; MOST],
    pub levels: Levels,
    pub glass: f32,
    /// how much of the piece of the clock is only a place, with nothing drawn behind the text but a halo
    pub hollow: f32,
    /// how much of that halo
    pub halo: f32,
    /// box, corners and strength of the plate under the program in front, where there is no glass to make a drop
    pub plate: ([f32; 4], f32, f32),
    /// where the two colors are whole, along the bar
    pub ends: [f32; 2],
}

struct Plate {
    /// the shape of the piece, for each thing that needs it
    shapes: [CompositionRoundedRectangleGeometry; 3],
    shadow: SpriteVisual,
    body: ContainerVisual,
    frost: SpriteVisual,
    veil: SpriteVisual,
    tint: SpriteVisual,
    line: ShapeVisual,
    /// the support of the transparent style: a halo with no edge
    soft: SpriteVisual,
}

pub struct Pane {
    pub hwnd: HWND,
    pub area: RECT,
    scale: f32,
    comp: Compositor,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    plates: Vec<Plate>,
    stops: [CompositionColorGradientStop; 2],
    blend: CompositionLinearGradientBrush,
    upright: bool,
    glass: SpriteVisual,
    plate: (ShapeVisual, CompositionRoundedRectangleGeometry),
    /// what lies on the pieces: icons, words
    pub over: ContainerVisual,
    shown: Option<Picture>,
}

unsafe extern "system" fn quiet(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_ERASEBKGND => LRESULT(1),
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}

fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { x, y }
}
fn color(c: [f32; 3], a: f32) -> Color {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color { A: b(a), R: b(c[0]), G: b(c[1]), B: b(c[2]) }
}

impl Pane {
    /// Hidden. `upright`: the colors of a blend go down, not to the right. `most`: how many pieces it may have.
    pub fn new(comp: &Compositor, area: RECT, scale: f32, light: bool, upright: bool, most: usize) -> Result<Pane> {
        static ONCE: std::sync::Once = std::sync::Once::new();
        let me: HINSTANCE = unsafe { GetModuleHandleW(None)? }.into();
        let class = w!("SoleiraPane");
        ONCE.call_once(|| unsafe {
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(quiet), hInstance: me, lpszClassName: class, ..Default::default() });
        });
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        let hwnd = unsafe { CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class, w!("Soleira"), WS_POPUP, area.left, area.top, w, h, None, None, Some(me), None)? };
        let made = Pane::fill(comp, hwnd, area, scale, light, upright, most);
        if made.is_err() {
            let _ = unsafe { DestroyWindow(hwnd) };
        }
        made
    }

    fn fill(comp: &Compositor, hwnd: HWND, area: RECT, k: f32, light: bool, upright: bool, most: usize) -> Result<Pane> {
        let (w, h) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
        let on = TRUE;
        unsafe { DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4)? };
        let target = unsafe { comp.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd, true)? };
        let root = comp.CreateContainerVisual()?;
        root.SetSize(v2(w, h))?;
        target.SetRoot(&root)?;

        // Behind dark text everything goes to white, behind white text to black, and the more the farther it was. The
        // numbers keep the text above 4.5 to 1 over any background.
        let (wash, veil) = if light { (effect::wash(1.35, 0.46, [0.50, 0.505, 0.515]), effect::support(1.0, -1.1, 0.55)) } else { (effect::wash(1.4, 0.56, [0.040, 0.043, 0.052]), effect::support(0.0, 1.25, -0.5)) };
        let frost = effect::behind(comp, wash)?;
        let veil = effect::behind(comp, veil)?;
        let stop = |at: f32, c: Color| comp.CreateColorGradientStopWithOffsetAndColor(at, c);
        let blend = |stops: &[CompositionColorGradientStop], to: Vector2| -> Result<CompositionLinearGradientBrush> {
            let b = comp.CreateLinearGradientBrush()?;
            for s in stops {
                b.ColorStops()?.Append(s)?;
            }
            b.SetStartPoint(v2(0.0, 0.0))?;
            b.SetEndPoint(to)?;
            Ok(b)
        };
        let clear = color([0.0; 3], 0.0);
        let stops = [stop(0.0, clear)?, stop(1.0, clear)?];
        let tint = blend(&stops, if upright { v2(0.0, 1.0) } else { v2(1.0, 0.0) })?;
        let rim = if light { [color([1.0; 3], 0.95), color([0.0; 3], 0.10)] } else { [color([1.0; 3], 0.24), color([1.0; 3], 0.07)] };

        let hold = effect::behind(comp, if light { effect::support(1.0, -2.2, 1.7) } else { effect::support(0.0, 2.2, -0.5) })?;
        let halos = comp.CreateContainerVisual()?;
        let shadows = comp.CreateContainerVisual()?;
        let bodies = comp.CreateContainerVisual()?;
        let lines = comp.CreateContainerVisual()?;
        let mut plates = vec![];
        for _ in 0..most {
            let shape = || comp.CreateRoundedRectangleGeometry();
            let shapes = [shape()?, shape()?, shape()?];
            let full = |s: &SpriteVisual| s.SetSize(v2(w, h));

            // the shadow has the outline of the piece: a picture of the shape, that nobody sees, says where
            let outline = comp.CreateShapeVisual()?;
            outline.SetSize(v2(w, h))?;
            let fill = comp.CreateSpriteShapeWithGeometry(&shapes[0])?;
            fill.SetFillBrush(&comp.CreateColorBrushWithColor(color([0.0; 3], 1.0))?)?;
            outline.Shapes()?.Append(&fill)?;
            let seen = comp.CreateVisualSurface()?;
            seen.SetSourceVisual(&outline)?;
            seen.SetSourceSize(v2(w, h))?;
            let mask = comp.CreateSurfaceBrushWithSurface(&seen)?;
            mask.SetStretch(CompositionStretch::None)?;
            mask.SetHorizontalAlignmentRatio(0.0)?;
            mask.SetVerticalAlignmentRatio(0.0)?;
            let dark = comp.CreateDropShadow()?;
            dark.SetMask(&mask)?;
            dark.SetBlurRadius(13.0 * k)?;
            dark.SetOffset(Vector3 { x: 0.0, y: 2.5 * k, z: 0.0 })?;
            dark.SetColor(color([0.0; 3], if light { 0.30 } else { 0.55 }))?;
            let shadow = comp.CreateSpriteVisual()?;
            full(&shadow)?;
            shadow.SetShadow(&dark)?;
            shadows.Children()?.InsertAtTop(&shadow)?;

            // the halo is that same shape out of focus, and through it comes the support
            let blurred = comp.CreateDropShadow()?;
            blurred.SetMask(&mask)?;
            blurred.SetBlurRadius(24.0 * k)?;
            blurred.SetColor(color([0.0; 3], 1.0))?;
            let cloud = comp.CreateSpriteVisual()?;
            full(&cloud)?;
            cloud.SetShadow(&blurred)?;
            let stage = comp.CreateContainerVisual()?;
            stage.SetSize(v2(w, h))?;
            stage.Children()?.InsertAtTop(&cloud)?;
            let seen = comp.CreateVisualSurface()?;
            seen.SetSourceVisual(&stage)?;
            seen.SetSourceSize(v2(w, h))?;
            let through = comp.CreateSurfaceBrushWithSurface(&seen)?;
            through.SetStretch(CompositionStretch::None)?;
            through.SetHorizontalAlignmentRatio(0.0)?;
            through.SetVerticalAlignmentRatio(0.0)?;
            let hazy = comp.CreateMaskBrush()?;
            hazy.SetSource(&hold)?;
            hazy.SetMask(&through)?;
            let soft = comp.CreateSpriteVisual()?;
            full(&soft)?;
            soft.SetBrush(&hazy)?;
            halos.Children()?.InsertAtTop(&soft)?;

            let body = comp.CreateContainerVisual()?;
            body.SetSize(v2(w, h))?;
            body.SetClip(&comp.CreateGeometricClipWithGeometry(&shapes[1])?)?;
            let layer = |b: &CompositionBrush| -> Result<SpriteVisual> {
                let s = comp.CreateSpriteVisual()?;
                full(&s)?;
                s.SetBrush(b)?;
                body.Children()?.InsertAtTop(&s)?;
                Ok(s)
            };
            // the support goes under the color: over it, the color would change with what is behind
            let (frost, veil, tint) = (layer(&frost)?, layer(&veil)?, layer(&tint.cast()?)?);

            let line = comp.CreateShapeVisual()?;
            line.SetSize(v2(w, h))?;
            let edge = comp.CreateSpriteShapeWithGeometry(&shapes[2])?;
            edge.SetStrokeThickness(k.max(1.0).floor())?;
            edge.SetStrokeBrush(&blend(&[stop(0.0, rim[0])?, stop(1.0, rim[1])?], v2(0.0, 1.0))?)?;
            line.Shapes()?.Append(&edge)?;
            bodies.Children()?.InsertAtTop(&body)?;
            lines.Children()?.InsertAtTop(&line)?;
            plates.push(Plate { shapes, shadow, body, frost, veil, tint, line, soft });
        }
        let glass = comp.CreateSpriteVisual()?;
        glass.SetSize(v2(w, h))?;
        glass.SetIsVisible(false)?;
        let plate = comp.CreateShapeVisual()?;
        plate.SetSize(v2(w, h))?;
        plate.SetIsVisible(false)?;
        let place = comp.CreateRoundedRectangleGeometry()?;
        let fill = comp.CreateSpriteShapeWithGeometry(&place)?;
        fill.SetFillBrush(&comp.CreateColorBrushWithColor(if light { color([1.0; 3], 0.62) } else { color([1.0; 3], 0.13) })?)?;
        fill.SetStrokeThickness(k.max(1.0).floor())?;
        fill.SetStrokeBrush(&comp.CreateColorBrushWithColor(if light { color([0.0; 3], 0.07) } else { color([1.0; 3], 0.12) })?)?;
        plate.Shapes()?.Append(&fill)?;
        let over = comp.CreateContainerVisual()?;
        over.SetSize(v2(w, h))?;
        for v in [halos.cast::<Visual>()?, shadows.cast()?, bodies.cast()?, lines.cast()?, plate.cast()?, glass.cast()?, over.cast()?] {
            root.Children()?.InsertAtTop(&v)?;
        }
        Ok(Pane { hwnd, area, scale: k, comp: comp.clone(), _target: target, root, plates, stops, blend: tint, upright, glass, plate: (plate, place), over, shown: None })
    }

    /// Lays the frames of the glass over the frosted layers.
    pub fn take(&self, chain: &Chain) -> Result<()> {
        let s = unsafe { self.comp.cast::<ICompositorInterop>()?.CreateCompositionSurfaceForSwapChain(&chain.swap)? };
        let b = self.comp.CreateSurfaceBrushWithSurface(&s)?;
        b.SetStretch(CompositionStretch::None)?;
        b.SetHorizontalAlignmentRatio(0.0)?;
        b.SetVerticalAlignmentRatio(0.0)?;
        self.glass.SetBrush(&b)
    }
    /// Takes the glass away at once. What is under it must already be showing.
    pub fn leave(&self) -> Result<()> {
        self.glass.SetIsVisible(false)?;
        self.glass.SetBrush(None::<&CompositionBrush>)
    }

    pub fn paint(&mut self, p: &Picture) -> Result<()> {
        if self.shown.as_ref() == Some(p) {
            return Ok(());
        }
        let l = &p.levels;
        // the frost stays whole until the glass covers it all: two half layers would let the desktop through
        let under = p.glass < 0.999;
        for (i, (((plate, at), free), radius)) in self.plates.iter().zip(&p.pieces).zip(p.free).zip(p.radius).enumerate() {
            let hollow = if i == TRAY { p.hollow } else { 0.0 };
            let whole = 1.0 - hollow;
            let Some(r) = at else {
                plate.body.SetIsVisible(false)?;
                plate.line.SetIsVisible(false)?;
                plate.shadow.SetIsVisible(false)?;
                plate.soft.SetIsVisible(false)?;
                continue;
            };
            let half = self.scale.max(1.0).floor() / 2.0;
            for (i, s) in plate.shapes.iter().enumerate() {
                // the line is drawn on both sides of its path
                let e = if i == 2 { half } else { 0.0 };
                let size = [(r[2] - r[0] - 2.0 * e).max(0.0), (r[3] - r[1] - 2.0 * e).max(0.0)];
                let round = (radius - e).clamp(0.0, size[0].min(size[1]) / 2.0);
                s.SetOffset(v2(r[0] + e, r[1] + e))?;
                s.SetSize(v2(size[0], size[1]))?;
                s.SetCornerRadius(v2(round, round))?;
            }
            let layer = |v: &Visual, much: f32| -> Result<()> {
                v.SetIsVisible(under && much > 0.002)?;
                v.SetOpacity(much.clamp(0.0, 1.0))
            };
            plate.body.SetIsVisible(under)?;
            layer(&plate.frost.cast()?, l.frost * whole)?;
            // two of them over the same place would be too much, unless the frost of the piece hides what is under it
            let once = l.frost + (1.0 - l.frost) * free;
            layer(&plate.tint.cast()?, l.tint * once * whole)?;
            layer(&plate.veil.cast()?, l.veil * once * whole)?;
            layer(&plate.line.cast()?, l.line * free * whole)?;
            // this one shows under the glass too: there is no glass where it is
            let soft = l.soft.max(hollow * p.halo) * free * 0.69;
            plate.soft.SetIsVisible((under || hollow > 0.0) && soft > 0.002)?;
            plate.soft.SetOpacity(soft)?;
            // the glass brings a shadow of its own
            layer(&plate.shadow.cast()?, l.shadow * free * whole * (1.0 - p.glass))?;
        }
        let (at, round, much) = p.plate;
        let much = much * (1.0 - p.glass);
        self.plate.0.SetIsVisible(much > 0.004)?;
        if much > 0.004 {
            let e = self.scale.max(1.0).floor() / 2.0;
            self.plate.0.SetOpacity(much.min(1.0))?;
            self.plate.1.SetOffset(v2(at[0] + e, at[1] + e))?;
            self.plate.1.SetSize(v2((at[2] - at[0] - 2.0 * e).max(0.0), (at[3] - at[1] - 2.0 * e).max(0.0)))?;
            self.plate.1.SetCornerRadius(v2((round - e).max(0.0), (round - e).max(0.0)))?;
        }
        let size = if self.upright { self.size().Height } else { self.size().Width } as f32;
        let ends = p.ends.map(|v| if self.upright { v2(0.0, v / size) } else { v2(v / size, 0.0) });
        self.blend.SetStartPoint(ends[0])?;
        self.blend.SetEndPoint(ends[1])?;
        self.stops[0].SetColor(color(l.from, 1.0))?;
        self.stops[1].SetColor(color(l.to, 1.0))?;
        self.glass.SetIsVisible(p.glass > 0.001)?;
        self.glass.SetOpacity(p.glass.clamp(0.0, 1.0))?;
        self.shown = Some(*p);
        Ok(())
    }

    /// Takes the window to a place with the same size: the bar that hides itself slides away.
    pub fn slide(&mut self, area: RECT) -> bool {
        if (area.right - area.left, area.bottom - area.top) != (self.area.right - self.area.left, self.area.bottom - self.area.top) {
            return false;
        }
        if area != self.area {
            self.area = area;
            let _ = unsafe { SetWindowPos(self.hwnd, None, area.left, area.top, 0, 0, SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSIZE | SWP_NOZORDER) };
        }
        true
    }

    /// On the screen, right behind the bar.
    pub fn show(&self, bar: HWND) {
        let _ = surface::behind(self.hwnd, bar);
        let _ = unsafe { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE) };
        let _ = surface::behind(self.hwnd, bar);
    }
    /// On the screen, over everything.
    pub fn raise(&self) {
        let _ = unsafe { SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER) };
    }
    /// Goes out little by little, by itself.
    pub fn fade(&self, time: Duration) -> Result<()> {
        let less = self.comp.CreateScalarKeyFrameAnimation()?;
        less.InsertKeyFrame(1.0, 0.0)?;
        less.SetDuration(TimeSpan { duration: (time.as_nanos() / 100) as i64 })?;
        self.root.StartAnimation(h!("Opacity"), &less)
    }
    pub fn hide(&self) {
        let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
    }
    pub fn size(&self) -> SizeInt32 {
        SizeInt32 { Width: self.area.right - self.area.left, Height: self.area.bottom - self.area.top }
    }
}
impl Drop for Pane {
    fn drop(&mut self) {
        let _ = self.root.Children().and_then(|c| c.RemoveAll());
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}
