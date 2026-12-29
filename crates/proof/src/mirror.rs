//! Can the glass see the desktop without the taskbar and without itself, and still show up in screenshots?
//!
//! `IDisplayGraphicsCaptureSession` (in the metadata of build 26300, not yet in the SDK) takes a list of windows to
//! leave out of one capture. Nobody else's captures change, which `WDA_EXCLUDEFROMCAPTURE` cannot do.

use std::ffi::c_void;
use std::time::{Duration, Instant};
use windows::Foundation::Collections::IIterable;
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Graphics::Capture::*;
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::UI::WindowId;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::WinRT::Direct3D11::*;
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

#[interface("bb91f61b-218a-587d-8580-2701a74c0525")]
unsafe trait IDisplayGraphicsCaptureSession: IUnknown {
    // the three of IInspectable, never called
    fn GetIids(&self) -> HRESULT;
    fn GetRuntimeClassName(&self) -> HRESULT;
    fn GetTrustLevel(&self) -> HRESULT;
    fn SetWindowExclusionList(&self, windows: *mut c_void, turn: *mut u64) -> HRESULT;
}

/// Leaves these windows out of this capture.
pub fn leave_out(session: &GraphicsCaptureSession, list: &[HWND]) -> Result<u64> {
    let list: IIterable<WindowId> = list.iter().map(|h| WindowId { Value: h.0 as u64 }).collect::<Vec<_>>().into();
    let mut turn = 0;
    unsafe { session.cast::<IDisplayGraphicsCaptureSession>()?.SetWindowExclusionList(list.as_raw(), &mut turn).ok()? };
    Ok(turn)
}

fn cpu() -> f64 {
    let (mut a, mut b, mut k, mut u) = Default::default();
    unsafe {
        let _ = windows::Win32::System::Threading::GetProcessTimes(windows::Win32::System::Threading::GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u);
    }
    let s = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e7;
    s(k) + s(u)
}

/// `mirror [seconds] [picture.png] [keep]`: "keep" leaves the taskbar in the picture, to compare.
pub fn run(args: &[String]) -> Result<()> {
    let seconds: f32 = args.first().and_then(|a| a.parse().ok()).unwrap_or(3.0);
    let picture = args.get(1).filter(|p| p.as_str() != "-");
    let keep = args.iter().any(|a| a == "keep");
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        RoInitialize(RO_INIT_MULTITHREADED)?;
        let (mut device, mut ctx) = (None, None);
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut ctx))?;
        let (device, ctx): (ID3D11Device, ID3D11DeviceContext) = (device.unwrap(), ctx.unwrap());
        let winrt: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&device.cast::<IDXGIDevice>()?)?.cast()?;

        let tray = FindWindowW(w!("Shell_TrayWnd"), None)?;
        let mut at = RECT::default();
        GetWindowRect(tray, &mut at)?;
        let monitor = MonitorFromWindow(tray, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut info);

        let item: GraphicsCaptureItem = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForMonitor(monitor)?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&winrt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, item.Size()?)?;
        pool.FrameArrived(&TypedEventHandler::new(|_, _| Ok(())))?;
        let session = pool.CreateCaptureSession(&item)?;
        let _ = session.SetIsBorderRequired(false);
        let _ = session.SetIsCursorCaptureEnabled(false);
        let _ = session.SetMinUpdateInterval(TimeSpan { duration: 10_000 });
        let _ = session.SetDirtyRegionMode(GraphicsCaptureDirtyRegionMode::ReportOnly);
        if !keep {
            println!("left out before starting: {:?}", leave_out(&session, &[tray]));
        }
        session.StartCapture()?;
        if !keep {
            println!("left out while running: {:?}", leave_out(&session, &[tray]));
        }

        let (start, used) = (Instant::now(), cpu());
        let (mut frames, mut touching, mut last): (u32, u32, Option<Direct3D11CaptureFrame>) = (0, 0, None);
        while start.elapsed().as_secs_f32() < seconds {
            while let Ok(f) = pool.TryGetNextFrame() {
                frames += 1;
                let top = at.top - info.rcMonitor.top - 60;
                if f.DirtyRegions().is_ok_and(|l| l.into_iter().any(|r| r.Y + r.Height > top)) {
                    touching += 1;
                }
                if let Some(old) = last.replace(f) {
                    old.Close()?;
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let t = start.elapsed().as_secs_f64();
        println!("{frames} pictures in {t:.1} s ({:.0} per second), {touching} near the taskbar, {:.2}% of one core", frames as f64 / t, (cpu() - used) / t * 100.0);
        if let (Some(p), Some(f)) = (picture, &last) {
            let tex: ID3D11Texture2D = f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
            save(&device, &ctx, &tex, p, at.top - info.rcMonitor.top - 60)?;
            println!("saved {p}");
        }
        session.Close()?;
        pool.Close()?;
    }
    Ok(())
}

/// Only for the proofs: the program itself never brings a picture out of the graphics card. Keeps what is below `top`.
pub unsafe fn save(device: &ID3D11Device, ctx: &ID3D11DeviceContext, tex: &ID3D11Texture2D, path: &str, top: i32) -> Result<()> {
    unsafe {
        let mut d = D3D11_TEXTURE2D_DESC::default();
        tex.GetDesc(&mut d);
        let (w, h) = (d.Width, d.Height);
        d.Usage = D3D11_USAGE_STAGING;
        d.BindFlags = 0;
        d.MiscFlags = 0;
        d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        let mut copy = None;
        device.CreateTexture2D(&d, None, Some(&mut copy))?;
        let copy = copy.unwrap();
        ctx.CopyResource(&copy, tex);
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        ctx.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
        let top = top.clamp(0, h as i32 - 1) as u32;
        let mut img = image::RgbaImage::new(w, h - top);
        for y in top..h {
            let row = std::slice::from_raw_parts((m.pData as *const u8).add((y * m.RowPitch) as usize), w as usize * 4);
            for x in 0..w as usize {
                let p = &row[x * 4..x * 4 + 4];
                img.put_pixel(x as u32, y - top, image::Rgba([p[2], p[1], p[0], 255]));
            }
        }
        ctx.Unmap(&copy, 0);
        img.save(path).map_err(|_| Error::from_hresult(E_FAIL))
    }
}
