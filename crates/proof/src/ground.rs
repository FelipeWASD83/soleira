//! What the dock stands on, asked of Windows one thing at a time. Only for the Sandbox: it moves the work area.
//!
//! `ground reserve [more=40] [seconds=8] [die]`: keeps a strip over the taskbar, so that a maximized window ends above the dock.
//! `ground hide`: the taskbar that hides itself, cut down to its tray: who brings it back, and who keeps it there.
//! `ground thumb <title of a window> [seconds=8]`: the live picture of a window, inside a window that is only composition.
use crate::veil::{has, option};
use soleira_glass::gpu::{Gpu, fail};
use soleira_glass::monitor;
use soleira_glass::surface::Surface;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

fn pump(seconds: f64) {
    let from = Instant::now();
    while from.elapsed().as_secs_f64() < seconds {
        let mut m = MSG::default();
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            let _ = unsafe { DispatchMessageW(&m) };
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}
fn window() -> Result<HWND> {
    unsafe {
        let me: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(plain), hInstance: me, lpszClassName: w!("SoleiraGround"), ..Default::default() });
        CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("SoleiraGround"), w!("Soleira"), WS_POPUP, 0, 0, 0, 0, None, None, Some(me), None)
    }
}

pub fn run(args: &[String]) -> Result<()> {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)? };
    let seconds = option(args, "seconds").unwrap_or(8.0);
    let m = monitor::all().into_iter().next().ok_or_else(|| fail("no monitor"))?;
    let work = || monitor::all().first().map(|m| m.work).unwrap_or_default();
    if has(args, "reserve") {
        let more: i32 = option(args, "more").unwrap_or(40);
        println!("work before {:?}", work());
        let hwnd = window()?;
        let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: hwnd, uCallbackMessage: WM_APP + 9, uEdge: ABE_BOTTOM, rc: m.rect, ..Default::default() };
        unsafe {
            println!("new {}", SHAppBarMessage(ABM_NEW, &mut d));
            d.rc.top = d.rc.bottom - more;
            SHAppBarMessage(ABM_QUERYPOS, &mut d);
            d.rc.top = d.rc.bottom - more;
            SHAppBarMessage(ABM_SETPOS, &mut d);
        }
        println!("strip {:?}", d.rc);
        pump(0.6);
        println!("work with it {:?}", work());
        pump(seconds);
        if has(args, "die") {
            std::process::exit(9);
        }
        unsafe { SHAppBarMessage(ABM_REMOVE, &mut d) };
        pump(0.4);
        println!("work after {:?}", work());
        return Ok(());
    }
    if has(args, "work") {
        println!("work {:?}", work());
        return Ok(());
    }
    if has(args, "hide") {
        return hide(&m.rect, args);
    }
    let title = args.first().cloned().unwrap_or_default();
    let of = unsafe { FindWindowW(None, &HSTRING::from(title.as_str()))? };
    let gpu = Gpu::new(m.adapter.as_ref())?;
    let area = RECT { left: 300, top: 200, right: 900, bottom: 600 };
    let mut s = Surface::new(&gpu, area, false)?;
    let to = s.target(&gpu)?;
    gpu.clear(&to, [0.10, 0.02, 0.10, 0.5]);
    s.present().ok()?;
    s.show(true);
    unsafe {
        let thumb = DwmRegisterThumbnail(s.hwnd, of)?;
        println!("source {:?}", DwmQueryThumbnailSourceSize(thumb)?);
        DwmUpdateThumbnailProperties(thumb, &DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY, rcDestination: RECT { left: 40, top: 60, right: 560, bottom: 360 }, opacity: 255, fVisible: TRUE, ..Default::default() })?;
        pump(seconds);
        let _ = DwmUnregisterThumbnail(thumb);
    }
    Ok(())
}

fn hide(screen: &RECT, args: &[String]) -> Result<()> {
    use soleira_shell::{bars, cut};
    let bar = bars::main_bar().ok_or_else(|| fail("no bar"))?;
    let of = bars::rect(bar).unwrap_or_default();
    let (w, h, mid) = (of.right - of.left, of.bottom - of.top, (screen.left + screen.right) / 2);
    let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: bar, ..Default::default() };
    let before = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut d) };
    // where the dock would be: over the bar and past it
    let dock = window()?;
    let _ = unsafe { SetWindowPos(dock, Some(HWND_TOPMOST), mid - 400, screen.bottom - 100, 800, 90, SWP_NOACTIVATE | SWP_SHOWWINDOW) };
    let cut_it = || if has(args, "whole") { Ok(()) } else { cut::keep(bar, &[RECT { left: 0, top: 0, right: w, bottom: 2 }, RECT { left: w - 330, top: 0, right: w, bottom: h }]).map_err(fail) };
    if !has(args, "after") {
        cut_it()?;
    }
    let go = |what: &str, x: i32, y: i32, seconds: f64| {
        let _ = unsafe { SetCursorPos(x, y) };
        // a move of nothing: the window under the pointer is told about it
        unsafe { windows::Win32::UI::Input::KeyboardAndMouse::mouse_event(windows::Win32::UI::Input::KeyboardAndMouse::MOUSEEVENTF_MOVE, 1, 0, 0, 0) };
        let mut seen = vec![];
        for _ in 0..(seconds / 0.25) as usize {
            pump(0.25);
            seen.push(screen.bottom - bars::rect(bar).map_or(0, |r| r.top));
        }
        println!("{what}: {seen:?}");
    };
    let set = |s: usize| {
        let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: bar, lParam: LPARAM(s as isize), ..Default::default() };
        unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d) };
    };
    // a bar that has the keyboard does not hide
    unsafe {
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        let _ = SetCursorPos(mid, 200);
        mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
        mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
    }
    pump(0.3);
    set(before | 1);
    go("away from it", mid, 200, 2.0);
    if has(args, "after") {
        cut_it()?;
        go("cut now", mid, 200, 1.0);
    }
    println!("work {:?}", monitor::all().first().map(|m| m.work));
    go("on the edge, in the middle", mid, screen.bottom - 1, 1.5);
    go("on the dock, over the bar", mid, screen.bottom - 20, 3.0);
    go("on the dock, above the bar", mid, screen.bottom - 80, 3.0);
    go("away again", mid, 200, 2.0);
    go("on the edge, by the tray", screen.right - 100, screen.bottom - 1, 1.5);
    go("on the tray", screen.right - 100, screen.bottom - 20, 2.0);
    go("away at last", mid, 200, 2.0);
    set(before);
    pump(1.0);
    println!("given back {}, bar {:?}, state {}", cut::give_back(bar), bars::rect(bar), unsafe { SHAppBarMessage(ABM_GETSTATE, &mut d) });
    Ok(())
}
