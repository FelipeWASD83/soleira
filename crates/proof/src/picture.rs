//! Pictures of the glass in memory, over backgrounds made for it, on the integrated card. Nothing shows on the screen.

use crate::dock;
use image::{Rgba, RgbaImage};
use soleira_glass::gpu::Gpu;
use soleira_glass::material::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::System::Com::*;
use windows::core::*;

pub fn wall(name: &str, w: u32, h: u32) -> RgbaImage {
    RgbaImage::from_fn(w, h, |x, y| {
        let (u, v) = (x as f32 / h as f32, y as f32 / h as f32);
        let wave = |a: f32, b: f32, c: f32| 0.5 + 0.5 * (u * a + (v * b + u * 0.7).sin() * 1.6 + c).sin();
        let k = match name {
            "flat" => [0.16, 0.30, 0.52],
            "light" => [0.90 + 0.08 * wave(1.1, 2.0, 0.0), 0.88 + 0.09 * wave(0.9, 3.0, 1.0), 0.86 + 0.12 * wave(1.4, 2.0, 2.0)],
            "dark" => [0.03 + 0.05 * wave(1.0, 2.0, 0.0), 0.04 + 0.06 * wave(1.3, 1.0, 2.0), 0.08 + 0.12 * wave(0.8, 3.0, 1.0)],
            "text" => {
                let (line, col) = (y / 20, x / 9);
                let on = y % 20 > 5 && y % 20 < 16 && (col * 7 + line * 13 + col * col * 3 + line * col) % 5 < 3 && (x % 9) < 6 && (line * 31 + col / 9) % 7 != 0;
                if on { [0.10, 0.10, 0.12] } else { [0.97, 0.97, 0.96] }
            }
            _ => [wave(2.1, 5.0, 0.0), 0.8 * wave(3.0, 3.0, 2.0), 0.35 + 0.65 * wave(1.6, 6.0, 4.0)],
        };
        Rgba([(k[0] * 255.0) as u8, (k[1] * 255.0) as u8, (k[2] * 255.0) as u8, 255])
    })
}

/// `picture <folder> [background.png]`
pub fn run(args: &[String]) -> Result<()> {
    let folder = args.first().cloned().unwrap_or_else(|| "build/photos".into());
    let _ = std::fs::create_dir_all(&folder);
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let gpu = Gpu::away_from_the_big_card()?;
    println!("{}", gpu.name);
    let mut material = Material::new(&gpu)?;
    let bar = soleira_glass::monitor::all().first().and_then(crate::veil::bar_of);
    let icons = bar.map_or_else(|| dock::pinned(&gpu), |b| dock::on_the_bar(&gpu, b));
    println!("{} pinned icons", icons.len());
    let k = 1.25;
    let (w, h) = (1500u32, 260u32);
    let given = args.get(1).and_then(|p| image::open(p).ok()).map(|i| i.to_rgba8());
    let names: Vec<&str> = if given.is_some() { vec!["given"] } else { vec!["color", "dark", "light", "text", "smoke-light", "smoke-text", "smoke-color"] };
    for name in names {
        let back = match &given {
            Some(i) => image::imageops::crop_imm(i, (i.width().saturating_sub(w)) / 2, i.height().saturating_sub(h), w.min(i.width()), h.min(i.height())).to_image(),
            None => wall(name.trim_start_matches("smoke-"), w, h),
        };
        let (w, h) = back.dimensions();
        let bgra: Vec<u8> = back.pixels().flat_map(|p| [p[2], p[1], p[0], 255]).collect();
        let strip = gpu.picture(w, h, &bgra, false)?;
        let behind = Behind { strip: &strip, from: [0.0, 0.0], linear: None };
        let out = gpu.texture(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, 1)?;
        let pale = if matches!(name, "light" | "text") { 1.0 } else { 0.0 };
        let ink = if pale > 0.5 { [0.08; 3] } else { [1.0; 3] };
        let (cx, hf) = (w as f32 / 2.0, h as f32);
        for shape in ["dock", "wave", "float", "islands", "melting"] {
            let mut look = Look::bar(if matches!(shape, "dock" | "wave") { dock::HEIGHT } else { 48.0 });
            look.pale = pale;
            let bottom = hf - dock::LIFT * k;
            let bar = [hf - (48.0 + 6.0) * k, hf - 6.0 * k];
            let round = 19.0 * k;
            let mut marks = Vec::new();
            let mut lens = None;
            let pieces = match shape {
                "dock" | "wave" => {
                    let d = dock::layout(icons.len(), cx, bottom, k, (shape == "wave").then_some((-60.0, 1.0)), Some(1.0), 1.55);
                    marks = dock::marks(&d, &icons, k, bottom, ink, Some(1));
                    lens = d.lens.map(|l| Lens { color: crate::veil::tinted(&icons, 1), ..l });
                    vec![d.panel]
                }
                "float" => vec![Piece::new([8.0 * k, bar[0], w as f32 - 8.0 * k, bar[1]], round)],
                "islands" => vec![Piece::new([cx - 520.0, bar[0], cx + 200.0, bar[1]], round), Piece::new([cx + 330.0, bar[0], cx + 720.0, bar[1]], round)],
                _ => vec![Piece::new([cx - 520.0, bar[0], cx + 200.0, bar[1]], round), Piece::new([cx + 214.0, bar[0], cx + 720.0, bar[1]], round)],
            };
            if !matches!(shape, "dock" | "wave") {
                // the native icons, only to judge the glass under them
                for (i, icon) in icons.iter().enumerate() {
                    marks.push(Mark::Picture { rect: [cx - 440.0 + i as f32 * 60.0, bar[0] + 15.0 * k, 24.0 * k, 24.0 * k], picture: &icon.picture, alpha: 1.0 });
                }
            }
            material.draw(&gpu, &out.levels[0], (w, h), k, &behind, &pieces, &look, lens.as_ref(), &marks, 1.0, true)?;
            let (_, _, bits) = gpu.read(&out.tex)?;
            // lay it over the background, as the compositor of Windows does
            let img = RgbaImage::from_fn(w, h, |x, y| {
                let i = ((y * w + x) * 4) as usize;
                let b = back.get_pixel(x, y);
                let a = 255 - bits[i + 3] as u32;
                let mix = |s: u8, d: u8| (s as u32 + (d as u32 * a + 127) / 255).min(255) as u8;
                Rgba([mix(bits[i + 2], b[0]), mix(bits[i + 1], b[1]), mix(bits[i], b[2]), 255])
            });
            img.save(format!("{folder}/{name}-{shape}.png")).map_err(|_| soleira_glass::gpu::fail("save"))?;
        }
    }
    Ok(())
}
