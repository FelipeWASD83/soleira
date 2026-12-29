//! The dock as a shape and nothing else: which box each icon gets, where the glass goes. Shared by the pictures drawn in
//! memory and by the proof on the real desktop.

use soleira_glass::gpu::{Gpu, Tex, fail};
use soleira_glass::material::{Lens, Mark, Piece};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Shell::*;
use windows::core::*;

pub struct Icon {
    pub picture: Tex,
    pub open: bool,
}

/// The icon Windows shows for a file, with smaller levels so that every size is sharp.
pub fn icon_of(gpu: &Gpu, path: &str) -> Result<Tex> {
    const SIDE: i32 = 256;
    unsafe {
        let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        let bmp = item.GetImage(SIZE { cx: SIDE, cy: SIDE }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)?;
        let mut head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, ..Default::default() }, ..Default::default() };
        let dc = CreateCompatibleDC(None);
        GetDIBits(dc, bmp, 0, 0, None, &mut head, DIB_RGB_COLORS);
        let (w, h) = (head.bmiHeader.biWidth, head.bmiHeader.biHeight.abs());
        head.bmiHeader.biHeight = -h;
        head.bmiHeader.biBitCount = 32;
        head.bmiHeader.biCompression = BI_RGB.0;
        let mut bits = vec![0u8; (w * h * 4) as usize];
        let got = GetDIBits(dc, bmp, 0, h as u32, Some(bits.as_mut_ptr() as _), &mut head, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bmp.into());
        if got == 0 {
            return Err(fail("no icon"));
        }
        let t = gpu.texture(w as u32, h as u32, Common_BGRA, 0)?;
        gpu.ctx.UpdateSubresource(&t.tex, 0, None, bits.as_ptr() as _, w as u32 * 4, 0);
        gpu.shrink(&t);
        Ok(t)
    }
}
#[allow(non_upper_case_globals)]
const Common_BGRA: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT = windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

pub const SIDE: f32 = 46.0;
pub const GAP: f32 = 9.0;
pub const PAD: f32 = 10.0;
pub const LIFT: f32 = 12.0;
pub const HEIGHT: f32 = SIDE + 2.0 * PAD;
const REACH: f32 = 150.0;

pub struct Dock {
    pub panel: Piece,
    pub icons: Vec<[f32; 4]>,
    pub lens: Option<Lens>,
}

pub fn width(count: usize) -> f32 {
    count as f32 * (SIDE + GAP) - GAP + 2.0 * PAD
}

/// `center` and `bottom` in pixels of the drawing; `pointer` is how far the mouse is from the centre, in pixels, and how
/// awake the wave is. Places are the integral of the size, counted from the pointer, so what is under the mouse never
/// slides away from it, however slowly it moves.
pub fn layout(count: usize, center: f32, bottom: f32, k: f32, pointer: Option<(f32, f32)>, active: Option<f32>, most: f32) -> Dock {
    let (at, wave) = pointer.map_or((0.0, 0.0), |(x, w)| (x / k, w * (most - 1.0)));
    let size = |u: f32| {
        let d = (u - at).abs() / REACH;
        1.0 + if d < 1.0 { wave * 0.5 * (1.0 + (std::f32::consts::PI * d).cos()) } else { 0.0 }
    };
    let place = |u: f32| {
        let d = (u - at).clamp(-REACH, REACH);
        u + wave * 0.5 * (d + REACH / std::f32::consts::PI * (std::f32::consts::PI * d / REACH).sin())
    };
    let half = width(count) / 2.0;
    let box_of = |i: f32| {
        let u = -half + PAD + SIDE / 2.0 + i * (SIDE + GAP);
        let (x0, x1) = (place(u - SIDE / 2.0), place(u + SIDE / 2.0));
        let (c, s) = ((x0 + x1) / 2.0, SIDE * size(u).min((x1 - x0) / SIDE + 0.02));
        let y1 = bottom - PAD * k;
        [center + (c - s / 2.0) * k, y1 - s * k, s * k, s * k]
    };
    let panel = Piece::new([center + place(-half) * k, bottom - HEIGHT * k, center + place(half) * k, bottom], 22.0 * k);
    let lens = active.map(|i| {
        let b = box_of(i);
        let m = 5.5 * k;
        // the drop stays inside the panel even when the icon grows out of it
        let top = b[1].max(bottom - HEIGHT * k + PAD * k);
        let piece = Piece::new([b[0] - m, top - m, b[0] + b[2] + m, b[1] + b[3] + m], 15.0 * k);
        Lens { piece, bevel: 11.0, depth: 15.0, veil: 0.13, presence: 1.0 }
    });
    Dock { panel, icons: (0..count).map(|i| box_of(i as f32)).collect(), lens }
}

pub fn marks<'a>(dock: &Dock, icons: &'a [Icon], k: f32, bottom: f32, ink: [f32; 3]) -> Vec<Mark<'a>> {
    let mut out = Vec::new();
    for (b, i) in dock.icons.iter().zip(icons) {
        out.push(Mark::Picture { rect: *b, picture: &i.picture, alpha: 1.0 });
        if i.open {
            let (w, h) = (4.0 * k, 4.0 * k);
            out.push(Mark::Shape { rect: [b[0] + b[2] / 2.0 - w / 2.0, bottom - 6.6 * k, w, h], radius: h / 2.0, color: [ink[0], ink[1], ink[2], 0.85] });
        }
    }
    out
}

/// What is pinned to the taskbar, only read.
pub fn pinned(gpu: &Gpu) -> Vec<Icon> {
    let folder = std::env::var("APPDATA").unwrap_or_default() + r"\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar";
    let mut list: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "lnk")).collect();
    list.sort();
    list.iter().filter_map(|p| icon_of(gpu, &p.to_string_lossy()).ok()).enumerate().map(|(i, picture)| Icon { picture, open: i % 3 != 2 }).collect()
}
