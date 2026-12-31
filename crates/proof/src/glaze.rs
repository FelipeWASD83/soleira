//! `glaze <to.png> [side=96] [only=word,word]`: the icons of the programs of this computer and the same ones in glass, side by side.
//! It says what each one was taken for. The picture has the programs of a person in it: it never goes to the repository.
use crate::veil::option;
use soleira_shell::{glaze, icon, programs};
use windows::Win32::System::Com::*;
use windows::core::*;

pub fn run(args: &[String]) -> Result<()> {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let side: usize = option(args, "side").unwrap_or(96);
    let only: Option<String> = option(args, "only");
    let list: Vec<_> = programs::all().into_iter().filter(|p| only.as_ref().is_none_or(|o| o.split(',').any(|w| p.name.to_lowercase().contains(&w.to_lowercase())))).collect();
    let mut done = vec![];
    let mut time = std::time::Duration::ZERO;
    for p in &list {
        let Some(i) = icon::of(&p.id, None, None) else { continue };
        let from = std::time::Instant::now();
        let (g, made) = glaze::glaze(&i, glaze::behind(&p.id, None));
        time += from.elapsed();
        println!("{:3} {made:?} {} [{}] {}", done.len(), p.name, p.id, i.side);
        done.push((i, g));
    }
    println!("{:.1} ms each", time.as_secs_f64() * 1000.0 / done.len().max(1) as f64);
    let (cell, across) = (side + 14, (1800 / (2 * side + 30)).max(1));
    let (w, h) = (across * (2 * cell + 2), done.len().div_ceil(across) * cell);
    let mut out = vec![0u8; w * h * 4];
    for (n, p) in out.chunks_exact_mut(4).enumerate() {
        let k = 46 + ((n / w * 40 / h.max(1)) as u8);
        p.copy_from_slice(&[k, k + 8, k + 22, 255]);
    }
    for (n, (a, b)) in done.iter().enumerate() {
        for (half, i) in [a, b].into_iter().enumerate() {
            let (x0, y0) = ((n % across) * (2 * cell + 2) + half * cell + 7, n / across * cell + 7);
            for (k, p) in icon::fit(&i.bits, i.side as usize, side).chunks_exact(4).enumerate() {
                let to = ((y0 + k / side) * w + x0 + k % side) * 4;
                (0..3).for_each(|c| out[to + c] = (p[2 - c] * 255.0 + out[to + c] as f32 * (1.0 - p[3])).round().min(255.0) as u8);
            }
        }
    }
    image::save_buffer(args.first().map_or("build/glaze.png", String::as_str), &out, w as u32, h as u32, image::ColorType::Rgba8).map_err(|e| Error::new(windows::Win32::Foundation::E_FAIL, e.to_string()))
}
