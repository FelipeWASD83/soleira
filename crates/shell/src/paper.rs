//! The wallpaper as it is on the screen now, also when another program moves it, and also with windows over it. Only a few
//! points of each monitor come out of here; the picture itself ends where it began.
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub type Rgb = [f32; 3];

/// Points taken along each side.
const SIDE: i32 = 72;

/// Where Windows puts the wallpaper, under the icons: inside the desktop since the end of 2024, right behind it before.
fn canvas() -> Option<HWND> {
    unsafe {
        let desk = FindWindowW(w!("Progman"), None).ok()?;
        if let Ok(h) = FindWindowExW(Some(desk), None, w!("WorkerW"), None) {
            return Some(h);
        }
        let mut last = None;
        while let Ok(h) = FindWindowExW(None, last, w!("WorkerW"), None) {
            if FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None).is_ok() {
                return FindWindowExW(None, Some(h), w!("WorkerW"), None).ok().or(Some(desk));
            }
            last = Some(h);
        }
        Some(desk)
    }
}
/// Another program lives there: the wallpaper may move, and nobody tells.
fn lively(canvas: HWND) -> bool {
    let shell = crate::apps::process_of(canvas.0 as isize);
    let mut last = None;
    while let Ok(h) = unsafe { FindWindowExW(Some(canvas), last, None, None) } {
        if unsafe { IsWindowVisible(h) }.as_bool() && crate::apps::process_of(h.0 as isize) != shell {
            return true;
        }
        last = Some(h);
    }
    false
}

/// What each place of the screen has as wallpaper, and whether it is one that moves. May wait for the Explorer.
/// One that moves may come all black, or not come, when its program was not drawing at that moment.
/// The thread must have COM.
pub fn look(places: &[RECT]) -> (Vec<Vec<Rgb>>, bool) {
    let canvas = canvas();
    let moves = canvas.is_some_and(lively);
    let mut all = canvas.and_then(|h| print(h, places)).unwrap_or(vec![vec![]; places.len()]);
    for (points, place) in all.iter_mut().zip(places) {
        // black all over may be a black wallpaper, or one that does not let itself be read. Under one that moves the file that was
        // chosen in Windows is hidden, and has nothing to do with what is seen
        if !moves
            && points.iter().all(|p| *p == [0.0; 3])
            && let Some(p) = chosen(place)
        {
            *points = p;
        }
    }
    (all, moves)
}

fn print(h: HWND, places: &[RECT]) -> Option<Vec<Vec<Rgb>>> {
    let r = crate::bars::rect(h)?;
    let (w, t) = (r.right - r.left, r.bottom - r.top);
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -t, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let made = CreateDIBSection(Some(screen), &head, DIB_RGB_COLORS, &mut bits, None, 0);
        ReleaseDC(None, screen);
        let mut out = None;
        if let Ok(bmp) = made {
            let old = SelectObject(dc, bmp.into());
            // PW_RENDERFULLCONTENT: what is drawn by the graphics card comes too
            if PrintWindow(h, dc, PRINT_WINDOW_FLAGS(2)).as_bool() {
                let _ = GdiFlush();
                let px = std::slice::from_raw_parts(bits as *const u8, w as usize * t as usize * 4);
                let at = |x: i32, y: i32| {
                    let i = (y as usize * w as usize + x as usize) * 4;
                    [px[i + 2], px[i + 1], px[i]].map(|v| v as f32 / 255.0)
                };
                let of = |p: &RECT| {
                    let (l, u, e, d) = ((p.left - r.left).max(0), (p.top - r.top).max(0), (p.right - r.left).min(w), (p.bottom - r.top).min(t));
                    if e <= l || d <= u {
                        return vec![];
                    }
                    (0..SIDE * SIDE).map(|i| at(l + (e - l - 1) * (i % SIDE) / (SIDE - 1), u + (d - u - 1) * (i / SIDE) / (SIDE - 1))).collect()
                };
                out = Some(places.iter().map(of).collect());
            }
            SelectObject(dc, old);
            let _ = DeleteObject(bmp.into());
        }
        let _ = DeleteDC(dc);
        out
    }
}

/// The file that was chosen in Windows, or its plain color.
fn chosen(place: &RECT) -> Option<Vec<Rgb>> {
    unsafe {
        let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).ok()?;
        for i in 0..d.GetMonitorDevicePathCount().ok()? {
            let Ok(id) = d.GetMonitorDevicePathAt(i) else { continue };
            let (here, file) = (d.GetMonitorRECT(PCWSTR(id.0)), d.GetWallpaper(PCWSTR(id.0)));
            CoTaskMemFree(Some(id.0 as _));
            let file = file.ok().and_then(crate::apps::taken);
            if here.is_ok_and(|r| r == *place) {
                if let Some(f) = file {
                    return decoder(&f).ok().and_then(|d| points(&d).ok());
                }
                let c = d.GetBackgroundColor().ok()?.0;
                return Some(vec![[c & 255, c >> 8 & 255, c >> 16 & 255].map(|v| v as f32 / 255.0)]);
            }
        }
        None
    }
}

fn factory() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}
fn decoder(file: &str) -> Result<IWICBitmapDecoder> {
    unsafe { factory()?.CreateDecoderFromFilename(&HSTRING::from(file), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand) }
}
fn points(from: &IWICBitmapDecoder) -> Result<Vec<Rgb>> {
    unsafe {
        let f = factory()?;
        let small = f.CreateBitmapScaler()?;
        small.Initialize(&from.GetFrame(0)?, SIDE as u32, SIDE as u32, WICBitmapInterpolationModeFant)?;
        let plain = f.CreateFormatConverter()?;
        plain.Initialize(&small, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut px = vec![0u8; (SIDE * SIDE * 4) as usize];
        plain.CopyPixels(std::ptr::null(), SIDE as u32 * 4, &mut px)?;
        Ok(px.chunks_exact(4).filter(|p| p[3] > 127).map(|p| [p[2], p[1], p[0]].map(|v| v as f32 / 255.0)).collect())
    }
}
/// The points of a picture that is in memory. It may come from any program: whatever is not a picture is an error.
pub fn picture(bytes: &[u8]) -> Result<Vec<Rgb>> {
    unsafe {
        let s = factory()?.CreateStream()?;
        s.InitializeFromMemory(bytes)?;
        points(&factory()?.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?)
    }
}

/// Calls each time Windows writes something about the desktop: a wallpaper that was chosen, the next one of a slideshow.
pub fn watch(tell: impl Fn() -> bool + Send + 'static) {
    use windows::Win32::System::Registry::*;
    std::thread::spawn(move || unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!("Control Panel\\Desktop"), None, KEY_NOTIFY, &mut key).is_ok() {
            while RegNotifyChangeKeyValue(key, false, REG_NOTIFY_CHANGE_LAST_SET, None, false).is_ok() && tell() {}
            let _ = RegCloseKey(key);
        }
    });
}
