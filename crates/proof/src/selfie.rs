//! Does the glass see itself? A window of a known color stands where the glass stands, and the strip it would bend is
//! read back. `selfie [seconds]`: each way of asking to be left out, one after the other.
use soleira_glass::eye::Eye;
use soleira_glass::gpu::{Gpu, fail};
use soleira_glass::monitor;
use soleira_glass::surface::Surface;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// Of the strip, how much has the color of the window (pure magenta), from 0 to 1.
fn seen(gpu: &Gpu, eye: &Eye) -> Result<f32> {
    let (w, h, bytes) = gpu.read(&eye.strip.tex)?;
    let step = bytes.len() / (w * h) as usize;
    let mine = |p: &[u8]| match step {
        // half floats, linear: red and blue bright, green dark
        8 => {
            let v = |i: usize| u16::from_le_bytes([p[i], p[i + 1]]);
            v(0) >= 0x3800 && v(4) >= 0x3800 && v(2) < 0x3000
        }
        _ => p[2] > 200 && p[1] < 60 && p[0] > 200,
    };
    Ok(bytes.chunks_exact(step).filter(|p| mine(p)).count() as f32 / (w * h) as f32)
}

pub fn run(args: &[String]) -> Result<()> {
    let seconds: f32 = args.first().and_then(|a| a.parse().ok()).unwrap_or(0.7);
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        RoInitialize(RO_INIT_MULTITHREADED)?;
        let m = monitor::all().first().cloned().ok_or_else(|| fail("no monitor"))?;
        let gpu = Gpu::new(m.adapter.as_ref())?;
        let tray = FindWindowW(w!("Shell_TrayWnd"), None)?;
        let mut bar = RECT::default();
        GetWindowRect(tray, &mut bar)?;
        let area = RECT { top: bar.top - 60, ..bar };
        // when the list is given: hidden before the start, shown before the start, after the start, again and again
        for (name, when, both, hide) in [
            ("never", "", false, false),
            ("hidden, before the start (must refuse)", "h", false, false),
            ("shown, before the start", "s", false, false),
            ("after the start", "a", false, false),
            ("hidden and shown again, without asking", "sg", false, false),
            ("after the start, with the taskbar", "a", true, false),
            ("at each picture, with the taskbar", "ar", true, false),
            ("the old way", "", false, true),
        ] {
            let mut s = Surface::new(&gpu, area, false)?;
            let mut eye = Eye::open(&gpu, &m, area, 60.0)?;
            let list = if both { vec![s.hwnd, tray] } else { vec![s.hwnd] };
            let mut said = vec![];
            if hide {
                said.push(format!("{}", s.hide_from_captures(true)));
            }
            let mut ask = |eye: &Eye| said.push(match eye.leave_out(&list) { Ok(()) => "ok".into(), Err(e) => format!("{e}") });
            if when.contains('h') { ask(&eye); }
            let paint = |s: &mut Surface, blue: f32| -> Result<()> {
                let to = s.target(&gpu)?;
                gpu.clear(&to, [1.0, 0.0, blue, 1.0]);
                s.present().ok()
            };
            paint(&mut s, 1.0)?;
            s.behind(tray)?;
            s.show(true);
            s.behind(tray)?;
            std::thread::sleep(Duration::from_millis(80));
            if when.contains('s') { ask(&eye); }
            if when.contains('g') {
                s.show(false);
                std::thread::sleep(Duration::from_millis(80));
                s.show(true);
            }
            eye.start()?;
            if when.contains('a') { ask(&eye); }
            let from = Instant::now();
            let (mut n, mut worst, mut last) = (0, 0.0f32, 0.0);
            while from.elapsed().as_secs_f32() < seconds {
                std::thread::sleep(Duration::from_millis(40));
                n += 1;
                paint(&mut s, if n % 2 == 0 { 1.0 } else { 0.96 })?;
                if when.contains('r') { let _ = eye.leave_out(&list); }
                // everything counts here, the own drawing too
                eye.blink(&gpu, &[area], &RECT::default())?;
                last = seen(&gpu, &eye)?;
                if n > 3 { worst = worst.max(last); }
            }
            println!("{name}: sees itself in {:.0}% at worst, {:.0}% at the end; {} pictures; {}", worst * 100.0, last * 100.0, eye.came.get(), said.join(", "));
        }
    }
    Ok(())
}
