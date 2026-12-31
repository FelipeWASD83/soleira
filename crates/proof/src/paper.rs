//! How the wallpaper can be seen while windows cover it, also when another program moves it: `paper [folder]`.
//! Only reads. Nothing is opened on the screen.
use crate::mirror::save;
use soleira_glass::gpu::{Gpu, fail};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Graphics::Capture::*;
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::System::Com::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::System::WinRT::Direct3D11::*;
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

fn memory() -> usize {
    let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
    let _ = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as _, size_of_val(&m) as u32) };
    m.PrivateUsage >> 20
}
fn class(h: HWND) -> String {
    let mut n = [0u16; 80];
    let l = unsafe { GetClassNameW(h, &mut n) } as usize;
    String::from_utf16_lossy(&n[..l])
}
fn tree(h: HWND, deep: usize, all: &mut Vec<HWND>) {
    let mut last = None;
    while let Ok(c) = unsafe { FindWindowExW(Some(h), last, None, None) } {
        let mut r = RECT::default();
        let _ = unsafe { GetWindowRect(c, &mut r) };
        let seen = unsafe { IsWindowVisible(c) }.as_bool();
        let who = soleira_shell::apps::file_of(soleira_shell::apps::process_of(c.0 as isize)).unwrap_or_default();
        println!("{}{} {} [{} {} {} {}] {}", "  ".repeat(deep), class(c), if seen { "seen" } else { "hidden" }, r.left, r.top, r.right, r.bottom, who.rsplit('\\').next().unwrap_or_default());
        if seen {
            all.push(c);
        }
        if deep < 4 {
            tree(c, deep + 1, all);
        }
        last = Some(c);
    }
}

fn capture(h: HWND, name: &str, every: f32, seconds: f32) -> Result<()> {
    let before = memory();
    let t = Instant::now();
    let gpu = Gpu::new(soleira_glass::monitor::all().first().and_then(|m| m.adapter.clone()).as_ref())?;
    let made = t.elapsed();
    let winrt: IDirect3DDevice = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&gpu.device.cast::<IDXGIDevice>()?)? }.cast()?;
    let item: GraphicsCaptureItem = unsafe { factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForWindow(h)? };
    let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&winrt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 1, item.Size()?)?;
    let rang = Arc::new(AtomicU32::new(0));
    let r = rang.clone();
    pool.FrameArrived(&TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(move |_, _| {
        r.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }))?;
    let session = pool.CreateCaptureSession(&item)?;
    let _ = session.SetIsBorderRequired(false);
    let _ = session.SetIsCursorCaptureEnabled(false);
    println!("  interval {every} s: {:?}", session.SetMinUpdateInterval(TimeSpan { duration: (every * 1e7) as i64 }));
    session.StartCapture()?;
    let t = Instant::now();
    let mut n = 0;
    while t.elapsed().as_secs_f32() < seconds {
        if let Ok(f) = pool.TryGetNextFrame() {
            n += 1;
            if n == 1 {
                let s = f.ContentSize()?;
                println!("  card in {} ms, first picture in {} ms, {}x{}, {} MB more", made.as_millis(), t.elapsed().as_millis(), s.Width, s.Height, memory() - before);
                let tex: ID3D11Texture2D = unsafe { f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()? };
                unsafe { save(&gpu.device, &gpu.ctx, &tex, name, 0)? };
            }
            f.Close()?;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    println!("  {n} pictures in {seconds} s");
    session.Close()?;
    pool.Close()
}

fn print(h: HWND, name: &str) -> Result<()> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r)? };
    let (w, tall) = (r.right - r.left, r.bottom - r.top);
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let mut head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -tall, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(screen), &mut head, DIB_RGB_COLORS, &mut bits, None, 0)?;
        let old = SelectObject(dc, bmp.into());
        let t = Instant::now();
        // PW_RENDERFULLCONTENT
        let ok = PrintWindow(h, dc, PRINT_WINDOW_FLAGS(2)).as_bool();
        let took = t.elapsed();
        let px = std::slice::from_raw_parts(bits as *const u8, (w * tall * 4) as usize);
        let lit = px.chunks_exact(4).step_by(97).filter(|p| p[0] as u32 + p[1] as u32 + p[2] as u32 > 0).count() * 97 * 100 / (w * tall) as usize;
        println!("  printed {ok} in {} ms, {lit}% not black", took.as_millis());
        image::RgbaImage::from_raw(w as u32, tall as u32, px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect()).unwrap().save(name).map_err(|_| fail("save"))?;
        SelectObject(dc, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
    }
    Ok(())
}

pub fn run(args: &[String]) -> Result<()> {
    let to = args.first().cloned().unwrap_or("build/paper".into());
    let _ = std::fs::create_dir_all(&to);
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        RoInitialize(RO_INIT_MULTITHREADED)?;
        let t = Instant::now();
        let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        println!("position {:?}, color {:06x}, slideshow {:?}", d.GetPosition(), d.GetBackgroundColor()?.0, d.GetStatus());
        for i in 0..d.GetMonitorDevicePathCount()? {
            let id = d.GetMonitorDevicePathAt(i)?;
            let file = d.GetWallpaper(PCWSTR(id.0));
            println!("{}: {:?} {:?}", id.to_string().unwrap_or_default(), d.GetMonitorRECT(PCWSTR(id.0)), file.map(|f| f.to_string().unwrap_or_default()));
        }
        println!("asked in {} ms", t.elapsed().as_millis());
    }
    let desk = unsafe { FindWindowW(w!("Progman"), None)? };
    println!("Progman, layered {}", unsafe { GetWindowLongPtrW(desk, GWL_EXSTYLE) } as u32 & WS_EX_NOREDIRECTIONBITMAP.0 != 0);
    let mut all = vec![];
    tree(desk, 1, &mut all);
    println!("capture of Progman");
    if let Err(e) = capture(desk, &format!("{to}/capture.png"), 3.0, 10.0) {
        println!("  {e}");
    }
    println!("print of Progman");
    if let Err(e) = print(desk, &format!("{to}/print.png")) {
        println!("  {e}");
    }
    for (i, h) in all.into_iter().filter(|h| !matches!(class(*h).as_str(), "SHELLDLL_DefView" | "SysListView32" | "SysHeader32")).enumerate() {
        println!("{i}: {}", class(h));
        if let Err(e) = print(h, &format!("{to}/print-{i}.png")) {
            println!("  {e}");
        }
        if let Err(e) = capture(h, &format!("{to}/capture-{i}.png"), 1.0, 0.5) {
            println!("  {e}");
        }
    }
    Ok(())
}
