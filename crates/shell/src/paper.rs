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
    let some = |s: &Sheet, r: [i32; 4]| {
        let [l, u, e, d] = r;
        (0..SIDE * SIDE).map(|i| s.at(l + (e - l - 1) * (i % SIDE) / (SIDE - 1), u + (d - u - 1) * (i / SIDE) / (SIDE - 1)).map(|v| v as f32 / 255.0)).collect()
    };
    let mut all = canvas.and_then(|h| print(h, places, some)).unwrap_or(vec![vec![]; places.len()]);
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

/// A small picture, blue first and opaque.
#[derive(Clone, Debug, PartialEq)]
pub struct Small {
    pub w: u32,
    pub h: u32,
    pub bits: Vec<u8>,
}
/// The wallpaper of each place made small, `tall` pixels at most, only in memory. Nothing where it could not be read.
/// The second is whether it is one that moves. The thread must have COM.
pub fn pictures(places: &[RECT], tall: u32) -> (Vec<Option<Small>>, bool) {
    let canvas = canvas();
    let moves = canvas.is_some_and(lively);
    let size = |p: &RECT| {
        let (w, h) = ((p.right - p.left).max(1) as u32, (p.bottom - p.top).max(1) as u32);
        let k = (tall as f32 / h as f32).min(1.0);
        (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1))
    };
    let mean = |s: &Sheet, r: [i32; 4]| {
        let (w, h) = size(&RECT { left: r[0], top: r[1], right: r[2], bottom: r[3] });
        let mut bits = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                // the mean of what falls in each point, 3 by 3 at most
                let (mut sum, mut n) = ([0u32; 3], 0);
                let from = |i: i32, a: i32, b: i32, n: u32| a + (i as i64 * (b - a) as i64 / n as i64) as i32;
                let (x0, x1, y0, y1) = (from(x, r[0], r[2], w), from(x + 1, r[0], r[2], w), from(y, r[1], r[3], h), from(y + 1, r[1], r[3], h));
                for v in (y0..y1.max(y0 + 1)).step_by(((y1 - y0) / 3).max(1) as usize) {
                    for u in (x0..x1.max(x0 + 1)).step_by(((x1 - x0) / 3).max(1) as usize) {
                        let c = s.at(u, v);
                        (0..3).for_each(|i| sum[i] += c[i] as u32);
                        n += 1;
                    }
                }
                bits.extend([sum[2] / n, sum[1] / n, sum[0] / n, 255].map(|v| v as u8));
            }
        }
        Some(Small { w, h, bits })
    };
    let mut all = canvas.and_then(|h| print(h, places, mean)).unwrap_or(vec![None; places.len()]);
    for (small, place) in all.iter_mut().zip(places) {
        if small.as_ref().is_none_or(|s| s.bits.chunks_exact(4).all(|p| p[..3] == [0; 3])) {
            let (w, h) = size(place);
            // black all over: under one that moves nobody knows, and any other may be only its file
            *small = if moves { None } else { chosen_file(place).and_then(|c| c.map_or_else(|c| Some(Small { w, h, bits: [c[2], c[1], c[0], 255].repeat((w * h) as usize) }), |f| cover(&f, w, h).ok())) };
        }
    }
    (all, moves)
}

/// The picture of the whole desktop, while it is in memory.
struct Sheet<'a> {
    bits: &'a [u8],
    w: usize,
}
impl Sheet<'_> {
    fn at(&self, x: i32, y: i32) -> [u8; 3] {
        let i = (y as usize * self.w + x as usize) * 4;
        [self.bits[i + 2], self.bits[i + 1], self.bits[i]]
    }
}

fn print<T: Default>(h: HWND, places: &[RECT], take: impl Fn(&Sheet, [i32; 4]) -> T) -> Option<Vec<T>> {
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
                let sheet = Sheet { bits: std::slice::from_raw_parts(bits as *const u8, w as usize * t as usize * 4), w: w as usize };
                let of = |p: &RECT| {
                    let (l, u, e, d) = ((p.left - r.left).max(0), (p.top - r.top).max(0), (p.right - r.left).min(w), (p.bottom - r.top).min(t));
                    if e <= l || d <= u { T::default() } else { take(&sheet, [l, u, e, d]) }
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
    match chosen_file(place)? {
        Ok(f) => decoder(&f).ok().and_then(|d| points(&d).ok()),
        Err(c) => Some(vec![c.map(|v| v as f32 / 255.0)]),
    }
}
fn chosen_file(place: &RECT) -> Option<std::result::Result<String, [u8; 3]>> {
    unsafe {
        let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).ok()?;
        for i in 0..d.GetMonitorDevicePathCount().ok()? {
            let Ok(id) = d.GetMonitorDevicePathAt(i) else { continue };
            let (here, file) = (d.GetMonitorRECT(PCWSTR(id.0)), d.GetWallpaper(PCWSTR(id.0)));
            CoTaskMemFree(Some(id.0 as _));
            let file = file.ok().and_then(crate::apps::taken);
            if here.is_ok_and(|r| r == *place) {
                if let Some(f) = file {
                    return Some(Ok(f));
                }
                let c = d.GetBackgroundColor().ok()?.0;
                return Some(Err([c, c >> 8, c >> 16].map(|v| v as u8)));
            }
        }
        None
    }
}
/// A file filling a size, as Windows does by itself.
fn cover(file: &str, w: u32, h: u32) -> Result<Small> {
    unsafe {
        let (f, d) = (factory()?, decoder(file)?);
        let frame = d.GetFrame(0)?;
        let (mut fw, mut fh) = (0, 0);
        frame.GetSize(&mut fw, &mut fh)?;
        let k = (w as f32 / fw.max(1) as f32).max(h as f32 / fh.max(1) as f32);
        let (sw, sh) = (((fw as f32 * k).ceil() as u32).max(w), ((fh as f32 * k).ceil() as u32).max(h));
        let small = f.CreateBitmapScaler()?;
        small.Initialize(&frame, sw, sh, WICBitmapInterpolationModeFant)?;
        let plain = f.CreateFormatConverter()?;
        plain.Initialize(&small, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let part = WICRect { X: ((sw - w) / 2) as i32, Y: ((sh - h) / 2) as i32, Width: w as i32, Height: h as i32 };
        let mut bits = vec![0u8; (w * h * 4) as usize];
        plain.CopyPixels(&part, w * 4, &mut bits)?;
        bits.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        Ok(Small { w, h, bits })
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
