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
    /// the colour people would call this icon by
    pub color: [f32; 3],
}

/// Icons come with any margin inside. Cuts it away and gives every one the same weight: a plate that fills its square
/// looks bigger than a figure, so it gets a little less room. Returns the side of the new picture.
fn same_weight(w: i32, h: i32, bits: &[u8]) -> (i32, Vec<u8>) {
    let at = |x: i32, y: i32| ((y * w + x) * 4) as usize;
    let (mut l, mut t, mut r, mut b, mut full) = (w, h, -1, -1, 0i64);
    for y in 0..h {
        for x in 0..w {
            if bits[at(x, y) + 3] > 24 {
                (l, t, r, b) = (l.min(x), t.min(y), r.max(x), b.max(y));
                full += 1;
            }
        }
    }
    if r < l {
        return (w, bits.to_vec());
    }
    let (bw, bh) = (r - l + 1, b - t + 1);
    let filled = full as f32 / (bw * bh) as f32;
    let room = if filled > 0.90 && (bw - bh).abs() * 8 < bw { 0.90 } else { 0.98 };
    let side = ((bw.max(bh) as f32 / room).round() as i32).max(1);
    let (dx, dy) = (l - (side - bw) / 2, t - (side - bh) / 2);
    let mut out = vec![0u8; (side * side * 4) as usize];
    for y in 0..side {
        for x in 0..side {
            let (sx, sy) = (x + dx, y + dy);
            if (l..=r).contains(&sx) && (t..=b).contains(&sy) {
                let to = ((y * side + x) * 4) as usize;
                out[to..to + 4].copy_from_slice(&bits[at(sx, sy)..at(sx, sy) + 4]);
            }
        }
    }
    (side, out)
}
/// The mean of the pixels, each worth as much as it is colourful.
fn main_color(bits: &[u8]) -> [f32; 3] {
    let (mut sum, mut weight) = ([0.0f32; 3], 1e-3);
    for p in bits.chunks_exact(4).step_by(7) {
        let k = [p[2] as f32 / 255.0, p[1] as f32 / 255.0, p[0] as f32 / 255.0];
        let high = k[0].max(k[1]).max(k[2]);
        let w = (high - k[0].min(k[1]).min(k[2])).powi(2) * p[3] as f32 / 255.0 + 0.0005;
        (0..3).for_each(|i| sum[i] += k[i] * w);
        weight += w;
    }
    let k = sum.map(|x| x / weight);
    let high = k[0].max(k[1]).max(k[2]).max(0.05);
    k.map(|x| x / high)
}

/// The icon Windows shows for a file or for `shell:AppsFolder\<program>`, with smaller levels so that every size is sharp.
pub fn icon_of(gpu: &Gpu, path: &str) -> Result<(Tex, [f32; 3])> {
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
        let color = main_color(&bits);
        let (side, bits) = same_weight(w, h, &bits);
        let t = gpu.texture(side as u32, side as u32, Common_BGRA, 0)?;
        gpu.ctx.UpdateSubresource(&t.tex, 0, None, bits.as_ptr() as _, side as u32 * 4, 0);
        gpu.shrink(&t);
        Ok((t, color))
    }
}
#[allow(non_upper_case_globals)]
const Common_BGRA: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT = windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

pub const SIDE: f32 = 44.0;
pub const GAP: f32 = 15.0;
pub const PAD: f32 = 15.0;
/// under the icons there is room for the mark of an open program, clear of the drop
const TOP: f32 = 12.0;
const UNDER: f32 = 16.0;
pub const LIFT: f32 = 10.0;
pub const HEIGHT: f32 = SIDE + TOP + UNDER;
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
        let y1 = bottom - UNDER * k;
        [center + (c - s / 2.0) * k, y1 - s * k, s * k, s * k]
    };
    let panel = Piece::new([center + place(-half) * k, bottom - HEIGHT * k, center + place(half) * k, bottom], 26.0 * k);
    let lens = active.map(|i| {
        let b = box_of(i);
        let m = 6.0 * k;
        // the drop stays inside the panel even when the icon grows out of it
        let top = b[1].max(bottom - HEIGHT * k + TOP * k);
        let piece = Piece::new([b[0] - m, top - m, b[0] + b[2] + m, b[1] + b[3] + m - 1.5 * k], 17.0 * k);
        Lens { piece, bevel: 11.0, depth: 15.0, veil: 0.15, color: [0.0; 4], presence: 1.0 }
    });
    Dock { panel, icons: (0..count).map(|i| box_of(i as f32)).collect(), lens }
}

pub fn marks<'a>(dock: &Dock, icons: &'a [Icon], k: f32, bottom: f32, ink: [f32; 3], active: Option<usize>) -> Vec<Mark<'a>> {
    let shade = if ink[0] > 0.5 { 1.0 } else { 0.55 };
    let mut out = Vec::new();
    // each icon floats a little over the glass: a wide shade below it and a close one
    for (b, i) in dock.icons.iter().zip(icons) {
        let w = b[2];
        out.push(Mark::Cast { rect: [b[0], b[1] + w * 0.09, w, b[3]], picture: &i.picture, alpha: 0.34 * shade, soft: w * 0.085 });
        out.push(Mark::Cast { rect: [b[0], b[1] + w * 0.02, w, b[3]], picture: &i.picture, alpha: 0.26 * shade, soft: w * 0.022 });
    }
    for (n, (b, i)) in dock.icons.iter().zip(icons).enumerate() {
        out.push(Mark::Picture { rect: *b, picture: &i.picture, alpha: 1.0 });
        if i.open {
            let (w, h) = (if active == Some(n) { 12.0 * k } else { 3.6 * k }, 3.6 * k);
            out.push(Mark::Shape { rect: [b[0] + b[2] / 2.0 - w / 2.0, bottom - 7.4 * k, w, h], radius: h / 2.0, color: [ink[0], ink[1], ink[2], 0.85] });
        }
    }
    out
}

/// The programs of a taskbar in its order, programs of the Store too. Which ones are open is made up: this is a drawing.
pub fn on_the_bar(gpu: &Gpu, bar: windows::Win32::Foundation::HWND) -> Vec<Icon> {
    let mut names = soleira_shell::parts::apps(bar).unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    names.retain(|n| seen.insert(n.clone()));
    let list: Vec<_> = names.iter().filter_map(|n| icon_of(gpu, &format!(r"shell:AppsFolder\{n}")).or_else(|_| icon_of(gpu, n)).ok()).enumerate().map(|(i, (picture, color))| Icon { picture, color, open: i != 2 }).collect();
    if list.is_empty() { pinned(gpu) } else { list }
}

/// What is pinned to the taskbar, only read.
pub fn pinned(gpu: &Gpu) -> Vec<Icon> {
    let folder = std::env::var("APPDATA").unwrap_or_default() + r"\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar";
    let mut list: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "lnk")).collect();
    list.sort();
    list.iter().filter_map(|p| icon_of(gpu, &p.to_string_lossy()).ok()).enumerate().map(|(i, (picture, color))| Icon { picture, color, open: i % 3 != 2 }).collect()
}
