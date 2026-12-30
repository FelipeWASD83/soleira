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
mod overlay;
mod picture;
mod selfie;
mod shot;
mod veil;
mod watch;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.first().map(String::as_str) {
        Some("mirror") => mirror::run(&args[1..]),
        Some("veil") => veil::run(&args[1..], false),
        Some("dock") => veil::run(&args[1..], true),
        Some("birth") => birth::run(&args[1..]),
        Some("overlay") => overlay::run(&args[1..]),
        Some("bare") => bare::run(&args[1..]),
        Some("parts") => parts(),
        Some("wall") => wall(&args[1..]),
        Some("same") => same(&args[1..]),
        Some("film") => shot::film(&args[1..]),
        Some("undo") => region::watch(&args[1..]),
        Some("selfie") => selfie::run(&args[1..]),
        Some("shot") => shot::run(&args[1..]),
        Some("picture") => picture::run(&args[1..]),
        _ => {
            eprintln!("proofs: mirror, picture, veil, dock, bare, birth, overlay, parts, wall, selfie, shot, same, film");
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
