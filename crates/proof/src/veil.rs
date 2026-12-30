//! Glass right behind the taskbar of Windows (`veil`), or a dock with the tray of Windows next to it (`dock`), on the real
//! desktop. `veil` changes nothing of Windows: one window of ours appears and goes away. `dock region` also cuts the
//! taskbar down to its tray, with a second program ready to give it back whatever happens to this one.
//!
//! `[seconds=5] [islands] [picture=x.png] [fps=60] [nofilter] [monitor=0] [cover=flat|x.png] [region] [start] [ways] [unseen]`

use crate::{cover, dock, region};
use crate::watch;
use soleira_glass::eye::Eye;
use soleira_glass::gpu::{Gpu, Meter};
use soleira_glass::material::*;
use soleira_glass::monitor;
use soleira_glass::surface::Surface;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub fn option<T: std::str::FromStr>(args: &[String], name: &str) -> Option<T> {
    args.iter().find_map(|a| a.strip_prefix(name)?.strip_prefix('=')?.parse().ok())
}
pub fn has(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}
/// The taskbar of a monitor.
pub fn bar_of(m: &monitor::Monitor) -> Option<HWND> {
    use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
    unsafe {
        let on = |h: HWND| MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) == m.handle;
        if let Ok(h) = FindWindowW(w!("Shell_TrayWnd"), None)
            && on(h)
        {
            return Some(h);
        }
        let mut last = None;
        while let Ok(h) = FindWindowExW(None, last, w!("Shell_SecondaryTrayWnd"), None) {
            if on(h) {
                return Some(h);
            }
            last = Some(h);
        }
        None
    }
}

/// What the drop takes from the icon on it.
pub fn tinted(icons: &[dock::Icon], i: usize) -> [f32; 4] {
    icons.get(i).map_or([1.0, 1.0, 1.0, 0.0], |x| [x.color[0], x.color[1], x.color[2], 0.72])
}

static MOVED: AtomicU32 = AtomicU32::new(0);
static LAST: AtomicU32 = AtomicU32::new(0);
unsafe extern "system" fn order(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, time: u32) {
    if MOVED.fetch_add(1, Ordering::Relaxed) == 0 {
        LAST.store(time, Ordering::Relaxed);
    }
}

pub fn run(args: &[String], docked: bool) -> Result<()> {
    let seconds: f64 = option(args, "seconds").unwrap_or(5.0);
    let fps: f32 = option(args, "fps").unwrap_or(60.0);
    let picture: Option<String> = option(args, "picture");
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    let all = monitor::all();
    let m = all.get(option::<usize>(args, "monitor").unwrap_or(0)).cloned().ok_or_else(|| soleira_glass::gpu::fail("no monitor"))?;
    println!("{m:?}");
    let tray = bar_of(&m).ok_or_else(|| soleira_glass::gpu::fail("no taskbar"))?;
    let mut bar = RECT::default();
    unsafe { GetWindowRect(tray, &mut bar)? };
    let gpu = Gpu::new(m.adapter.as_ref())?;
    let mut material = Material::new(&gpu)?;
    let k = m.scale;
    let icons = if docked { dock::on_the_bar(&gpu, tray) } else { vec![] };

    // the drawing: the bar, and room for the shadow above it
    let above = if docked { 150.0 } else { 40.0 };
    let area = RECT { left: bar.left, top: bar.top - (above * k) as i32, right: bar.right, bottom: bar.bottom };
    // a window of ours under everything, so that what is behind the glass is known
    let _cover = option::<String>(args, "cover").map(|c| cover::Cover::new(&c, RECT { top: area.top - 200, ..area }, has(args, "moving")));
    let before = has(args, "region").then(|| region::cut(tray)).transpose()?;
    let mut surface = Surface::new(&gpu, area, false)?;
    let (w, h) = (surface.width as f32, surface.height as f32);

    let mut eye = Eye::open(&gpu, &m, area, fps)?;
    // on the screen before anything else, still empty: only a window that shows can be left out of the capture
    let to = surface.target(&gpu)?;
    gpu.clear(&to, [0.0; 4]);
    surface.present().ok()?;
    if !has(args, "unseen") {
        surface.behind(tray)?;
        surface.show(true);
        surface.behind(tray)?;
    }
    if has(args, "nofilter") {
        println!("hidden from captures: {}", surface.hide_from_captures(true));
    } else {
        println!("left out of our capture: {:?}", eye.leave_out(&[surface.hwnd, tray]));
    }
    eye.start()?;

    let (gap, bottom) = (5.0 * k, h);
    let tall = (bar.bottom - bar.top) as f32;
    let round = 19.0 * k;
    let mut look = Look::bar(if docked { dock::HEIGHT } else { tall / k - 6.0 });
    let t = crate::parts::tray(tray).unwrap_or_default();
    let corner = Piece::new([(t.left - area.left) as f32 - 9.0 * k, h - tall + 3.0 * k, w - gap, h - 3.0 * k], round);
    let mut lens = None;
    let mut marks = vec![];
    let pieces = if docked {
        let pointer = option::<f32>(args, "pointer").map(|x| (x * k, 1.0));
        let d = dock::layout(icons.len(), w / 2.0, bottom - dock::LIFT * k, k, pointer, Some(1.0), 1.55);
        marks = dock::marks(&d, &icons, k, bottom - dock::LIFT * k, [1.0; 3], Some(1));
        lens = d.lens.map(|l| Lens { color: tinted(&icons, 1), ..l });
        if t.right > t.left { vec![d.panel, corner] } else { vec![d.panel] }
    } else if has(args, "islands") {
        // as wide as the programs, wherever they are
        let r = crate::parts::programs(tray).unwrap_or(RECT { left: bar.left + 400, right: bar.right - 400, ..bar });
        vec![Piece::new([(r.left - area.left) as f32 - 9.0 * k, h - tall + 3.0 * k, (r.right - area.left) as f32 + 9.0 * k, h - 3.0 * k], round), corner]
    } else {
        vec![Piece::new([gap, h - tall + 3.0 * k, w - gap, h - 3.0 * k], round)]
    };
    look.pale = option(args, "pale").unwrap_or(0.0);

    // Windows tells when the order of the windows changes; nobody has to ask again and again
    let hook = |e| unsafe { SetWinEventHook(e, e, None, Some(order), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) };
    let hooks = [hook(EVENT_OBJECT_REORDER), hook(EVENT_SYSTEM_FOREGROUND)];
    let mut late = 0u32;
    let start = Instant::now();
    let used = watch::cpu();
    let mut meter = Meter::new(&gpu)?;
    let (mut drawn, mut owed, mut shown, mut out_of_place, mut busy) = (0u32, false, false, 0u32, !has(args, "unseen"));
    let mut worst = 0.0f64;
    let mut last_frame = Instant::now();
    let mut photo_due = picture.is_some();
    let mut start_menu = 0;
    while start.elapsed().as_secs_f64() < seconds {
        let handles = [eye.bell(), surface.ready()];
        let list = if busy { &handles[..] } else { &handles[..1] };
        unsafe {
            // the wait itself takes the ring away: asking again would find nothing
            if MsgWaitForMultipleObjects(Some(list), false, 250, QS_ALLINPUT).0 == WAIT_OBJECT_0.0 + 1 && busy {
                busy = false;
            }
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
            if busy && WaitForSingleObject(surface.ready(), 0) == WAIT_OBJECT_0 {
                busy = false;
            }
        }
        owed |= eye.blink(&gpu, &area, &area)? || eye.in_doubt();
        if shown && !has(args, "unseen") && MOVED.swap(0, Ordering::Relaxed) != 0 && !surface.is_behind(tray) {
            out_of_place += 1;
            let _ = surface.behind(tray);
            let at = LAST.load(Ordering::Relaxed);
            late = late.max(unsafe { windows::Win32::System::SystemInformation::GetTickCount() }.wrapping_sub(at));
        }
        if owed && !busy {
            owed = false;
            shown = true;
            let to = surface.target(&gpu)?;
            meter.begin(&gpu);
            let behind = Behind { strip: &eye.strip, from: [(area.left - eye.area.left) as f32, (area.top - eye.area.top) as f32], linear: m.hdr.then_some(m.white) };
            material.draw(&gpu, &to, (surface.width, surface.height), k, &behind, &pieces, &look, lens.as_ref(), &marks, 1.0, true)?;
            meter.end(&gpu);
            surface.present().ok()?;
            eye.drawn();
            busy = true;
            drawn += 1;
            if drawn > 3 {
                worst = worst.max(last_frame.elapsed().as_secs_f64() * 1000.0);
            }
            last_frame = Instant::now();
        }
        if has(args, "start") && start_menu < 2 && start.elapsed().as_secs_f64() > seconds * [0.3, 0.8][start_menu] {
            // opens and closes the Start menu without touching the keyboard
            start_menu += 1;
            let _ = unsafe { PostMessageW(Some(tray), WM_SYSCOMMAND, WPARAM(SC_TASKLIST as usize), LPARAM(0)) };
        }
        if photo_due && start.elapsed().as_secs_f64() > seconds * 0.6 {
            photo_due = false;
            let path = picture.clone().unwrap();
            // other programs, seeing the screen in each way there is: Windows.Graphics.Capture (Teams, OBS, the Snipping
            // Tool), desktop duplication (recorders, remote control) and the old GDI
            for way in if has(args, "ways") { &["wgc", "gdi", "dup"][..] } else { &["wgc"][..] } {
                let file = path.replace(".png", &format!("-{way}.png"));
                let _ = std::process::Command::new(std::env::current_exe().unwrap()).args(["shot", &file, &format!("way={way}"), &format!("monitor={}", option::<usize>(args, "monitor").unwrap_or(0))]).spawn();
            }
        }
    }
    for h in hooks {
        let _ = unsafe { UnhookWinEvent(h) };
    }
    if let Some(b) = before {
        println!("region given back: {}", region::give_back(tray, &b));
    }
    let t = start.elapsed().as_secs_f64();
    meter.times.sort_by(f32::total_cmp);
    let mid = meter.times.get(meter.times.len() / 2).copied().unwrap_or(0.0);
    println!("{drawn} frames in {t:.1} s ({:.1} per second), pictures {} of which {} mattered, card {mid:.3} ms per frame, longest wait {worst:.1} ms", drawn as f64 / t, eye.came.get(), eye.mattered.get());
    println!("processor {:.2}% of one core, {}, put back behind the bar {out_of_place} times, at most {late} ms late", (watch::cpu() - used) / t * 100.0, watch::memory());
    Ok(())
}
