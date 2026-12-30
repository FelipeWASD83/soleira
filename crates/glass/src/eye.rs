//! What is behind the glass, live: `Windows.Graphics.Capture` hands each picture of the monitor as a texture, and only the
//! strip behind the glass is copied, inside the graphics card. No picture ever leaves it.

use crate::gpu::{Gpu, Tex, fail};
use crate::monitor::Monitor;
use std::cell::Cell;
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Foundation::Collections::IIterable;
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Graphics::Capture::*;
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::UI::WindowId;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, RECT};
use windows::Win32::Graphics::Direct3D11::{D3D11_BOX, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::Threading::{CreateEventW, SetEvent};
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;
use windows::core::*;

/// In the metadata of build 26300, not in the SDK yet. It takes a list of windows to leave out of one capture; nobody
/// else's captures change.
#[allow(non_snake_case)]
mod filter {
    use super::*;
    #[interface("bb91f61b-218a-587d-8580-2701a74c0525")]
    pub unsafe trait IDisplayGraphicsCaptureSession: IUnknown {
        // the three of IInspectable, never called
        fn GetIids(&self) -> HRESULT;
        fn GetRuntimeClassName(&self) -> HRESULT;
        fn GetTrustLevel(&self) -> HRESULT;
        pub fn SetWindowExclusionList(&self, windows: *mut c_void, turn: *mut u64) -> HRESULT;
    }
}

struct Bell(HANDLE);
unsafe impl Send for Bell {}
unsafe impl Sync for Bell {}
impl Drop for Bell {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Windows also says that the desktop changed when it was only the glass being drawn, even with the glass left out of the
/// picture. Without telling the two apart, each drawing would ask for another one forever (measured: 54 a second over a
/// still background). From liquid-glass-rust.
#[derive(Default)]
struct Echo {
    /// a drawing whose echo did not come yet
    due: Option<Instant>,
    trailing: bool,
    /// an echo may hide a real change that came in the same instant: worth one more look when all is quiet
    doubt: Option<Instant>,
}
impl Echo {
    const LATE: Duration = Duration::from_millis(60);
    const QUIET: Duration = Duration::from_millis(70);

    fn drawn(&mut self, now: Instant) {
        // the last look does not ask for another
        self.trailing = self.doubt.take().is_some_and(|d| now - d >= Self::QUIET);
        self.due = Some(now);
    }
    /// Of the parts that changed, whether any was not the glass itself.
    fn real(&mut self, parts: &[RECT], own: &RECT, near: &[RECT], now: Instant) -> bool {
        let echo = parts.contains(own) && self.due.take().is_some_and(|d| now - d < Self::LATE);
        if echo && !self.trailing {
            self.doubt = Some(now);
        }
        parts.iter().any(|r| !(echo && r == own) && near.iter().any(|n| overlap(r, n)))
    }
    fn pending(&self, now: Instant) -> bool {
        self.doubt.is_some_and(|d| now - d >= Self::QUIET)
    }
}

pub struct Eye {
    monitor: Monitor,
    device: IDirect3DDevice,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    size: SizeInt32,
    /// the strip that is copied, in pixels of the desktop
    pub area: RECT,
    pub strip: Tex,
    bell: Arc<Bell>,
    gone: Arc<AtomicBool>,
    echo: Echo,
    /// pictures that came, and the ones that touched the strip
    pub came: Cell<u32>,
    pub mattered: Cell<u32>,
}

impl std::fmt::Debug for Eye {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "an eye on {}", self.monitor.name)
    }
}
// Making textures and captures is free of threads, and the thread that opened it lets go of everything.
unsafe impl Send for Eye {}

/// What a thread needs to open an eye: it takes tens of milliseconds, and waits for the Explorer if it is stuck. Never in the
/// thread that moves things.
pub struct Order {
    pub gpu: Gpu,
    pub monitor: Monitor,
    pub area: RECT,
    pub per_second: f32,
    /// windows to leave out, all of them showing
    pub without: Vec<HWND>,
}
unsafe impl Send for Order {}
impl Order {
    pub fn open(self) -> Result<Eye> {
        let eye = Eye::open(&self.gpu, &self.monitor, self.area, self.per_second)?;
        eye.leave_out(&self.without)?;
        eye.start()?;
        Ok(eye)
    }
}

fn overlap(a: &RECT, b: &RECT) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

impl Eye {
    /// `per_second` limits how often the background is renewed; Windows does not even compose the pictures in between.
    pub fn open(gpu: &Gpu, monitor: &Monitor, area: RECT, per_second: f32) -> Result<Eye> {
        let r = &monitor.rect;
        let area = RECT { left: area.left.max(r.left), top: area.top.max(r.top), right: area.right.min(r.right), bottom: area.bottom.min(r.bottom) };
        if area.right <= area.left || area.bottom <= area.top {
            return Err(fail("the strip is outside the monitor"));
        }
        let device: IDirect3DDevice = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&gpu.device.cast::<IDXGIDevice>()?)?.cast()? };
        let item: GraphicsCaptureItem = unsafe { factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForMonitor(monitor.handle)? };
        let size = item.Size()?;
        // each picture is given back as soon as the strip was copied, so one is enough: a whole monitor is 20 MB
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&device, Self::format(monitor), 1, size)?;
        let bell = Arc::new(Bell(unsafe { CreateEventW(None, false, false, None)? }));
        let ring = bell.clone();
        pool.FrameArrived(&TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(move |_, _| unsafe { SetEvent(ring.0) }))?;
        let gone = Arc::new(AtomicBool::new(false));
        let left = gone.clone();
        item.Closed(&TypedEventHandler::<GraphicsCaptureItem, IInspectable>::new(move |_, _| {
            left.store(true, Ordering::Relaxed);
            Ok(())
        }))?;
        let session = pool.CreateCaptureSession(&item)?;
        // each one exists from some version of Windows on, and without it everything still works
        let _ = session.SetIsCursorCaptureEnabled(false);
        let _ = session.SetIsBorderRequired(false);
        let _ = session.SetDirtyRegionMode(GraphicsCaptureDirtyRegionMode::ReportOnly);
        let _ = session.SetMinUpdateInterval(TimeSpan { duration: (1e7 / per_second.max(1.0)) as i64 });
        let format = if monitor.hdr { DXGI_FORMAT_R16G16B16A16_FLOAT } else { DXGI_FORMAT_B8G8R8A8_UNORM };
        let strip = gpu.texture((area.right - area.left) as u32, (area.bottom - area.top) as u32, format, 1)?;
        Ok(Eye { monitor: monitor.clone(), device, pool, session, size, area, strip, bell, gone, echo: Echo::default(), came: Cell::new(0), mattered: Cell::new(0) })
    }
    fn format(monitor: &Monitor) -> DirectXPixelFormat {
        if monitor.hdr { DirectXPixelFormat::R16G16B16A16Float } else { DirectXPixelFormat::B8G8R8A8UIntNormalized }
    }

    /// Leaves these windows out of what the glass sees. An error means that this Windows cannot do it. They must be
    /// showing: Windows says yes to a hidden window and then ignores it (measured by `soleira-proof selfie`), and the
    /// glass that sees itself burns into a flat color. Ask again each time one of them is shown.
    pub fn leave_out(&self, list: &[HWND]) -> Result<()> {
        if list.iter().any(|h| unsafe { !IsWindowVisible(*h).as_bool() }) {
            return Err(fail("a hidden window cannot be left out"));
        }
        let list: IIterable<WindowId> = list.iter().map(|h| WindowId { Value: h.0 as u64 }).collect::<Vec<_>>().into();
        let mut turn = 0;
        unsafe { self.session.cast::<filter::IDisplayGraphicsCaptureSession>()?.SetWindowExclusionList(list.as_raw(), &mut turn).ok() }
    }
    pub fn start(&self) -> Result<()> {
        self.session.StartCapture()
    }
    /// Rings when a picture is waiting.
    pub fn bell(&self) -> HANDLE {
        self.bell.0
    }
    pub fn gone(&self) -> bool {
        self.gone.load(Ordering::Relaxed)
    }

    /// To be told each time the glass is drawn.
    pub fn drawn(&mut self) {
        self.echo.drawn(Instant::now());
    }
    /// How long until [`Eye::in_doubt`] may be true, if ever: nobody has to ask before that.
    pub fn doubt_in(&self) -> Option<Duration> {
        self.echo.doubt.map(|d| Echo::QUIET.saturating_sub(d.elapsed()))
    }
    /// One last look is owed, now that all is quiet.
    pub fn in_doubt(&self) -> bool {
        self.echo.pending(Instant::now())
    }

    /// Takes what came. True when something changed inside one of `near`; `own` is the window of the glass. All in pixels
    /// of the desktop.
    pub fn blink(&mut self, gpu: &Gpu, near: &[RECT], own: &RECT) -> Result<bool> {
        let mut changed = false;
        let (x, y) = (self.monitor.rect.left, self.monitor.rect.top);
        while let Ok(f) = self.pool.TryGetNextFrame() {
            let first = self.came.replace(self.came.get() + 1) == 0;
            let size = f.ContentSize()?;
            if size != self.size {
                self.size = size;
                f.Close()?;
                self.pool.Recreate(&self.device, Self::format(&self.monitor), 1, size)?;
                return Ok(true);
            }
            let list = f.DirtyRegions().ok().map(|l| l.into_iter().map(|r| RECT { left: x + r.X, top: y + r.Y, right: x + r.X + r.Width, bottom: y + r.Y + r.Height }).collect::<Vec<_>>());
            // the picture is always kept when the strip was touched, near or not, echo or not: the next look needs it
            let inside = first || list.as_ref().is_none_or(|l| l.iter().any(|r| overlap(r, &self.area)));
            // an older Windows does not say what changed
            let touched = first | list.is_none_or(|l| self.echo.real(&l, own, near, Instant::now()));
            if inside {
                let tex: ID3D11Texture2D = unsafe { f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()? };
                let a = &self.area;
                let part = D3D11_BOX { left: (a.left - x) as u32, top: (a.top - y) as u32, front: 0, right: (a.right - x) as u32, bottom: (a.bottom - y) as u32, back: 1 };
                unsafe { gpu.ctx.CopySubresourceRegion(&self.strip.tex, 0, 0, 0, 0, &tex, 0, Some(&part)) };
            }
            if touched {
                self.mattered.set(self.mattered.get() + 1);
                changed = true;
            }
            f.Close()?;
        }
        Ok(changed)
    }
}
impl Drop for Eye {
    fn drop(&mut self) {
        // with the Explorer frozen this waits for it, and who draws may not wait
        let (session, pool) = (self.session.clone(), self.pool.clone());
        std::thread::spawn(move || {
            let _ = session.Close();
            let _ = pool.Close();
        });
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn the_glass_does_not_answer_its_own_echo() {
        let r = |a, b, c, d| RECT { left: a, top: b, right: c, bottom: d };
        let (own, other, far) = (r(0, 100, 500, 200), r(20, 120, 60, 140), r(0, 0, 500, 50));
        let mut e = Echo::default();
        let t = Instant::now();
        let ms = Duration::from_millis;
        e.drawn(t);
        assert!(!e.real(&[own], &own, &[own], t + ms(5)));
        // one last look, and it does not ask for another
        assert!(!e.pending(t + ms(30)) && e.pending(t + ms(80)));
        e.drawn(t + ms(80));
        assert!(!e.real(&[own], &own, &[own], t + ms(85)) && !e.pending(t + ms(500)));
        // real changes always pass, with the echo or alone
        e.drawn(t + ms(600));
        assert!(e.real(&[own, other], &own, &[own], t + ms(605)));
        assert!(e.real(&[own], &own, &[own], t + ms(700)));
        assert!(!e.real(&[far], &own, &[own], t + ms(705)));
    }
}
