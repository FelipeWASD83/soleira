//! `birth [rounds=2] [raw]`: how long each step of making a glass takes on each monitor, one after the other as the program does.
//! Nothing shows: the frames go to a swap chain that no window has. The driver remembers the shaders of each program by the name
//! of its file: to see the first time again, run a copy with another name. `raw` leaves out what makes the card ready.
use soleira_glass::card::Order;
use soleira_glass::eye::Eye;
use soleira_glass::gpu::Gpu;
use soleira_glass::material::{Behind, Look, Material, Piece};
use soleira_glass::surface::Chain;
use std::time::Instant;
use windows::Win32::Foundation::RECT;

pub fn run(args: &[String]) -> windows::core::Result<()> {
    unsafe {
        windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED).ok()?;
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let mut t = Instant::now();
    let mut lap = |what: &str| {
        println!("  {:8.1} ms  {what}", t.elapsed().as_secs_f64() * 1000.0);
        t = Instant::now();
    };
    let all = soleira_glass::monitor::all();
    lap("the list of monitors");
    let (mut cards, mut ready): (Vec<Gpu>, Vec<_>) = (vec![], vec![]);
    let mut kept = vec![];
    for _ in 0..crate::veil::option(args, "rounds").unwrap_or(2) {
        for m in &all {
            println!("{m:?}");
            if !cards.iter().any(|g| g.luid == m.luid) {
                if crate::veil::has(args, "raw") {
                    cards.push(Gpu::new(m.adapter.as_ref())?);
                } else {
                    let c = Order::of(m).make()?;
                    cards.push(c.gpu.share());
                    ready.push(c);
                }
                lap("the card, away from the thread that moves things");
            }
            let gpu = cards.iter().find(|g| g.luid == m.luid).ok_or_else(|| soleira_glass::gpu::fail("no card"))?;
            let area = RECT { top: m.rect.bottom - 100, ..m.rect };
            let (w, h) = ((area.right - area.left) as u32, 100);
            let mut chain = Chain::new(gpu, w, h, false)?;
            lap("the chain");
            let mut material = Material::new(gpu)?;
            lap("the material");
            let mut eye = Eye::open(gpu, m, area, 60.0)?;
            lap("the eye opens");
            if let Some(bar) = crate::veil::bar_of(m) {
                eye.leave_out(&[bar])?;
            }
            lap("the bar is left out");
            eye.start()?;
            lap("the eye starts");
            for _ in 0..3 {
                unsafe { windows::Win32::System::Threading::WaitForSingleObject(eye.bell(), 100) };
                eye.blink(gpu, &[area], &area)?;
                lap("a look");
                let to = chain.target(gpu)?;
                let behind = Behind { strip: &eye.strip, from: [0.0, 0.0], linear: m.hdr.then_some(m.white) };
                let piece = Piece::new([20.0, 45.0, w as f32 - 20.0, 95.0], 16.0);
                material.draw(gpu, &to, (w, h), m.scale, &behind, &[piece], &Look::bar(42.0), None, &[], 1.0, true)?;
                lap("drawn");
                chain.present().ok()?;
                lap("given");
            }
            kept.push((chain, material, eye));
        }
    }
    let n = kept.len();
    drop(kept);
    lap(&format!("{n} glasses go away"));
    Ok(())
}
