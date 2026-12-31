//! `soleira-proof <name>`: runs one proof and prints what it measured.
/// Without this, `overlay` finds the numbers of RivaTuner over the drawing (13,489 points of 240,000 on 30/12/2026).
#[used]
#[unsafe(no_mangle)]
pub static RTSSHooksCompatibility: u32 = 0;

#[allow(non_snake_case)]
mod mirror;
mod bare;
mod birth;
mod cover;
mod region;
mod dock;
mod glaze;
mod ground;
mod overlay;
mod paper;
mod play;
mod picture;
mod selfie;
mod shot;
mod veil;
mod watch;
mod weight;

/// What each bar has against it now. Only reads.
fn scene() -> windows::core::Result<()> {
    use soleira_shell::bars;
    let list = bars::windows();
    let t = std::time::Instant::now();
    bars::windows();
    println!("asked in {} us, a panel on {:?}, one in the hand {}", t.elapsed().as_micros(), bars::panel(), bars::being_moved());
    for w in &list {
        println!("  {w:?}");
    }
    for b in bars::all() {
        let Some(m) = soleira_glass::monitor::all().into_iter().find(|m| m.handle == b.monitor) else { continue };
        println!("{m:?}: against {}, covered {}", bars::against(&list, &b.rect, bars::Side::of(&b.rect, &m.rect), b.monitor), bars::covered(b.hwnd));
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.first().map(String::as_str) {
        Some("mirror") => mirror::run(&args[1..]),
        Some("veil") => veil::run(&args[1..], false),
        Some("dock") => veil::run(&args[1..], true),
        Some("birth") => birth::run(&args[1..]),
        Some("weight") => weight::run(&args[1..]),
        Some("overlay") => overlay::run(&args[1..]),
        Some("bare") => bare::run(&args[1..]),
        Some("ground") => ground::run(&args[1..]),
        Some("glaze") => glaze::run(&args[1..]),
        Some("art") => art(&args[1..]),
        Some("scene") => scene(),
        Some("play") => play::run(&args[1..]),
        Some("paper") => paper::run(&args[1..]),
        Some("parts") => parts(),
        Some("apps") => apps(&args[1..]),
        Some("wall") => wall(&args[1..]),
        Some("same") => same(&args[1..]),
        Some("film") => shot::film(&args[1..]),
        Some("undo") => region::watch(&args[1..]),
        Some("selfie") => selfie::run(&args[1..]),
        Some("shot") => shot::run(&args[1..]),
        Some("picture") => picture::run(&args[1..]),
        _ => {
            eprintln!("proofs: mirror, picture, veil, dock, bare, birth, weight, overlay, parts, wall, selfie, shot, same, film");
            return;
        }
    };
    if let Err(e) = done {
        eprintln!("failed: {e}");
        std::process::exit(1);
    }
}

fn parts() -> windows::core::Result<()> {
    use soleira_shell::parts::*;
    unsafe {
        windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED).ok()?;
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    for m in soleira_glass::monitor::all() {
        let Some(bar) = veil::bar_of(&m) else { continue };
        let start = std::time::Instant::now();
        let list = buttons(bar)?;
        println!("{m:?}: {} parts in {:.0} ms\n  {:?}\n  apps {:?}", list.len(), start.elapsed().as_secs_f64() * 1000.0, Parts::read(bar, &m.rect, (48.0 * m.scale) as i32), apps(bar)?);
        for (c, r) in list {
            println!("  {c} [{} {} {} {}]", r.left, r.top, r.right, r.bottom);
        }
    }
    Ok(())
}

/// `apps [names]`: the programs with windows, whether they have the name of their button, and what is pinned.
fn apps(args: &[String]) -> windows::core::Result<()> {
    use soleira_shell::{apps, bars, icon, jump, parts};
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED).ok()? };
    let names = veil::has(args, "names");
    let mut c = apps::Census::new();
    let t = std::time::Instant::now();
    let all = c.look();
    let first = t.elapsed();
    let t = std::time::Instant::now();
    c.look();
    println!("resolver {}, {} windows in {:.1} ms, again in {:.1} ms", c.resolves(), all.len(), first.as_secs_f64() * 1000.0, t.elapsed().as_secs_f64() * 1000.0);
    let on: Vec<String> = bars::all().iter().flat_map(|b| parts::apps(b.hwnd).unwrap_or_default()).collect();
    let mut seen = std::collections::BTreeMap::<String, usize>::new();
    all.iter().for_each(|w| *seen.entry(w.id.clone()).or_default() += 1);
    for (id, n) in &seen {
        let w = all.iter().find(|w| w.id == *id).unwrap();
        let file = apps::file_of(apps::process_of(w.hwnd));
        let plain = apps::Census::plain(windows::Win32::Foundation::HWND(w.hwnd as _), apps::process_of(w.hwnd));
        let j = jump::of(id);
        println!("  button {} windows {n} plain {} icon {:?} name {} target {} recent {} tasks {} {}", on.contains(id), plain.as_ref() == Some(id), icon::of(id, file.as_deref(), Some(w.hwnd)).map(|i| i.side), apps::name(id, file.as_deref()).is_some(), apps::target(id, file.as_deref()).is_some(), j.recent.len(), j.tasks.len(), if names { id } else { "" });
        if names {
            println!("      {:?}", j.tasks.iter().map(|t| &t.name).collect::<Vec<_>>());
        }
    }
    println!("buttons with no window seen: {}", on.iter().filter(|b| !seen.contains_key(*b)).count());
    println!("pinned {} of {} buttons, trash {}", apps::pinned(&on).len(), on.len(), apps::trash() > 0);
    Ok(())
}

/// `wall <kind> [seconds=5] [moving] [monitor=0]`: a known background under the taskbar, and nothing else.
fn wall(args: &[String]) -> windows::core::Result<()> {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let _ = unsafe { windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let all = soleira_glass::monitor::all();
    let m = all.get(veil::option::<usize>(args, "monitor").unwrap_or(0)).ok_or_else(|| soleira_glass::gpu::fail("no monitor"))?;
    let r = windows::Win32::Foundation::RECT { top: m.rect.bottom - 320, ..m.rect };
    let _wall = cover::Cover::new(args.first().map_or("color", |s| s), r, veil::has(args, "moving"));
    let end = std::time::Instant::now() + std::time::Duration::from_secs_f64(veil::option(args, "seconds").unwrap_or(5.0));
    while std::time::Instant::now() < end {
        unsafe {
            MsgWaitForMultipleObjects(None, false, 50, QS_ALLINPUT);
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
        }
    }
    Ok(())
}

/// `same <a.png> <b.png> [skip=170]`: how many points of two photos of the bar are different, leaving the clock out.
fn same(args: &[String]) -> windows::core::Result<()> {
    let open = |i: usize| args.get(i).and_then(|p| image::open(p).ok()).map(|p| p.to_rgba8()).ok_or_else(|| soleira_glass::gpu::fail("no photo"));
    let (a, b) = (open(0)?, open(1)?);
    let skip: u32 = veil::option(args, "skip").unwrap_or(170);
    let far = |p: &image::Rgba<u8>, q: &image::Rgba<u8>| (0..3).any(|i| p[i].abs_diff(q[i]) > 2);
    let n = a.enumerate_pixels().filter(|(x, y, p)| x + skip < a.width() && b.get_pixel_checked(*x, *y).is_none_or(|q| far(p, q))).count();
    println!("{n}");
    Ok(())
}

/// Every drawing of our own, big and in the size of a dock, over dark and over light: `art file.png`.
fn art(args: &[String]) -> windows::core::Result<()> {
    use soleira_shell::art::{Kind, draw};
    let all: Vec<_> = Kind::ALL.into_iter().flat_map(|k| k.drawings().iter().flat_map(move |n| if k == Kind::Trash { vec![(k, *n, false), (k, *n, true)] } else { vec![(k, *n, false)] })).collect();
    let (cell, across) = (280u32, 6u32);
    let mut sheet = image::RgbaImage::new(cell * across, (all.len() as u32).div_ceil(across) * (cell + 80));
    for (i, (k, n, full)) in all.into_iter().enumerate() {
        let Some(icon) = draw(k, n, full) else { continue };
        let i = i as u32;
        let (x0, y0) = (i % across * cell, i / across * (cell + 80));
        let one = image::RgbaImage::from_raw(256, 256, icon.bits.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect()).unwrap();
        let small = image::imageops::resize(&one, 52, 52, image::imageops::FilterType::CatmullRom);
        for y in 0..cell + 80 {
            for x in 0..cell {
                let ground = if (x < cell / 2) ^ (y > cell) { [38.0, 42.0, 50.0] } else { [222.0, 214.0, 200.0] };
                let mut c = ground;
                for (img, l, t) in [(&one, 12, 12), (&small, cell / 4 - 26, cell + 14), (&small, cell * 3 / 4 - 26, cell + 14)] {
                    if x >= l && y >= t && x < l + img.width() && y < t + img.height() {
                        let p = img.get_pixel(x - l, y - t);
                        c = std::array::from_fn(|j| (p[j] as f32 + c[j] * (1.0 - p[3] as f32 / 255.0)).min(255.0));
                    }
                }
                sheet.put_pixel(x0 + x, y0 + y, image::Rgba([c[0] as u8, c[1] as u8, c[2] as u8, 255]));
            }
        }
    }
    sheet.save(args.first().map(String::as_str).unwrap_or("art.png")).map_err(|_| soleira_glass::gpu::fail("the photo was not saved"))
}
