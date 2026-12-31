//! The icon of a program as pixels, with the same weight as its neighbours.
use crate::apps;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// A square, premultiplied BGRA.
#[derive(Clone, PartialEq)]
pub struct Icon {
    pub side: i32,
    pub bits: Vec<u8>,
    /// the color people would call it by
    pub color: [f32; 3],
}
impl std::fmt::Debug for Icon {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "icon of {}", self.side)
    }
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
/// Of a program that has only small icons Windows makes a big one with the small in the middle and a faint frame around.
fn lost(w: i32, h: i32, bits: &[u8]) -> bool {
    let (rim, small) = (w / 10, w * 5 / 16);
    let far = |v: i32, n: i32| (2 * v - n).abs() > small;
    w > 48 && w == h && bits.chunks_exact(4).enumerate().filter(|(_, p)| p[3] > 24).all(|(i, _)| {
        let (x, y) = (i as i32 % w, i as i32 / w);
        !(far(x, w) || far(y, h)) || x < rim || y < rim || x >= w - rim || y >= h - rim
    })
}
/// The mean of the pixels, each worth as much as it is colourful.
pub(crate) fn main_color(bits: &[u8]) -> [f32; 3] {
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

fn read(bmp: HBITMAP) -> Option<(i32, i32, Vec<u8>)> {
    unsafe {
        let mut head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, ..Default::default() }, ..Default::default() };
        let dc = CreateCompatibleDC(None);
        GetDIBits(dc, bmp, 0, 0, None, &mut head, DIB_RGB_COLORS);
        let (w, h) = (head.bmiHeader.biWidth, head.bmiHeader.biHeight.abs());
        head.bmiHeader.biHeight = -h;
        head.bmiHeader.biBitCount = 32;
        head.bmiHeader.biCompression = BI_RGB.0;
        let mut bits = vec![0u8; (w * h * 4).max(0) as usize];
        let got = GetDIBits(dc, bmp, 0, h as u32, Some(bits.as_mut_ptr() as _), &mut head, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        (got != 0 && w > 0 && h > 0).then_some((w, h, bits))
    }
}
fn finish(w: i32, h: i32, bits: &[u8]) -> Icon {
    let color = main_color(bits);
    let (side, bits) = same_weight(w, h, bits);
    Icon { side, bits, color }
}

/// The picture Windows has for something of the shell.
pub fn of_item(item: &IShellItem) -> Option<Icon> {
    unsafe {
        let from = item.cast::<IShellItemImageFactory>().ok()?;
        let picture = |n: i32| {
            let bmp = from.GetImage(SIZE { cx: n, cy: n }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
            let got = read(bmp);
            let _ = DeleteObject(bmp.into());
            got
        };
        let (mut w, mut h, mut bits) = picture(256)?;
        if lost(w, h, &bits)
            && let Some(p) = picture(48)
        {
            (w, h, bits) = p;
        }
        bits.chunks_exact(4).any(|p| p[3] > 24).then(|| finish(w, h, &bits))
    }
}
pub fn of_path(path: &str) -> Option<Icon> {
    of_item(&unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(path), None) }.ok()?)
}
/// A photo made square, with nothing cut from around it.
pub fn photo(path: &str, side: i32) -> Option<Icon> {
    unsafe {
        let from: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        let bmp = from.GetImage(SIZE { cx: side, cy: side }, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK).ok()?;
        let got = read(bmp);
        let _ = DeleteObject(bmp.into());
        let (w, h, mut bits) = got.filter(|p| p.0 == p.1)?;
        // a photo has no transparency, and some come without saying it
        bits.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        Some(Icon { side: w, bits, color: [1.0; 3] }).filter(|_| h > 0)
    }
}
/// The one a window carries, for programs the shell does not know.
fn of_window(h: isize) -> Option<Icon> {
    unsafe {
        let h = HWND(h as _);
        let mut got = 0usize;
        for kind in [ICON_BIG, ICON_SMALL2, ICON_SMALL] {
            SendMessageTimeoutW(h, WM_GETICON, WPARAM(kind as usize), LPARAM(0), SMTO_ABORTIFHUNG, 150, Some(&mut got));
            if got != 0 {
                break;
            }
        }
        if got == 0 {
            got = GetClassLongPtrW(h, GCLP_HICON);
        }
        let mut i = ICONINFO::default();
        if got == 0 || GetIconInfo(HICON(got as _), &mut i).is_err() {
            return None;
        }
        let picture = read(i.hbmColor);
        let _ = DeleteObject(i.hbmColor.into());
        let _ = DeleteObject(i.hbmMask.into());
        let (w, hh, mut bits) = picture?;
        if bits.chunks_exact(4).all(|p| p[3] == 0) {
            return None;
        }
        // these come with the color not yet multiplied
        for p in bits.chunks_exact_mut(4) {
            let a = p[3] as u32;
            (0..3).for_each(|c| p[c] = (p[c] as u32 * a / 255) as u8);
        }
        Some(finish(w, hh, &bits))
    }
}
pub fn of(id: &str, file: Option<&str>, window: Option<isize>) -> Option<Icon> {
    // a window of a program with no shortcut knows its icon better than the file does
    let known = apps::item(id, None).as_ref().and_then(of_item);
    known.or_else(|| file.and_then(of_path)).or_else(|| window.and_then(of_window))
}

/// A square made smaller or bigger with a soft kernel, so that thin lines of an icon neither break nor shine.
pub fn fit(bits: &[u8], from: usize, to: usize) -> Vec<f32> {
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

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn a_small_icon_lost_in_a_frame_is_told_from_a_big_one() {
        let draw = |half: i32, frame: bool| -> Vec<u8> {
            (0..256 * 256)
                .flat_map(|i: i32| {
                    let (x, y) = (i % 256, i / 256);
                    let ring = frame && (x.min(y) == 2 || x.max(y) == 253) && x.min(y) >= 2 && x.max(y) <= 253;
                    [0, 0, 0, if ring || (x - 128).abs() < half && (y - 128).abs() < half { 255 } else { 0 }]
                })
                .collect()
        };
        assert!(lost(256, 256, &draw(24, true)) && lost(256, 256, &draw(16, false)));
        assert!(!lost(256, 256, &draw(100, false)) && !lost(256, 256, &draw(60, true)));
    }
}
