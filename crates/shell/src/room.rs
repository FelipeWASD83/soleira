//! The part of a monitor that windows may fill, and the taskbar slid out of the way, both from outside.
//!
//! The Explorer keeps the place of its bar free for as long as it is told about any change. Changed quietly, the area stays: a
//! maximized window takes the whole monitor and the bar stays over it. Told aloud, the Explorer takes everything back to what
//! it was by itself, and that is how it is given back.
use crate::bars::{self, Side};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

fn of(monitor: HMONITOR) -> Option<MONITORINFO> {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(monitor, &mut i) }.as_bool().then_some(i)
}
fn edge(r: &mut RECT, side: Side) -> &mut i32 {
    match side {
        Side::Bottom => &mut r.bottom,
        Side::Top => &mut r.top,
        Side::Left => &mut r.left,
        Side::Right => &mut r.right,
    }
}
fn set(area: &mut RECT, aloud: bool) {
    let how = if aloud { SPIF_SENDCHANGE } else { SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0) };
    let _ = unsafe { SystemParametersInfoW(SPI_SETWORKAREA, 0, Some(area as *mut _ as _), how) };
}

/// The maximized windows of a monitor go along with the area: Windows only does it for the ones that maximize later.
fn follow(monitor: HMONITOR, side: Side, from: i32, to: i32) {
    struct Go(HMONITOR, Side, i32, i32);
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let go = unsafe { &*(l.0 as *const Go) };
        unsafe {
            if !IsWindowVisible(h).as_bool() || !IsZoomed(h).as_bool() || IsIconic(h).as_bool() || MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) != go.0 {
                return TRUE;
            }
            let Some(mut r) = bars::rect(h) else { return TRUE };
            let e = edge(&mut r, go.1);
            // the frame of a maximized window hangs a little out of the area
            if (*e - go.2).abs() <= 24 {
                *e += go.3 - go.2;
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER);
            }
        }
        TRUE
    }
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&Go(monitor, side, from, to) as *const _ as isize)) };
}

/// Windows may fill the monitor until its end, under the bar. True when they could not before.
pub fn open(monitor: HMONITOR, side: Side) -> bool {
    let Some(mut i) = of(monitor) else { return false };
    let to = *edge(&mut i.rcMonitor, side);
    let from = std::mem::replace(edge(&mut i.rcWork, side), to);
    if from != to {
        set(&mut i.rcWork, false);
        follow(monitor, side, from, to);
    }
    from != to
}
/// The place of the bar, that is at home, is only of the bar again.
pub fn close(monitor: HMONITOR, side: Side, home: &RECT) {
    let Some(mut i) = of(monitor) else { return };
    let end = *edge(&mut i.rcMonitor, side);
    let from = *edge(&mut i.rcWork, side);
    if from != end {
        return;
    }
    let to = match side {
        Side::Bottom => home.top,
        Side::Top => home.bottom,
        Side::Left => home.right,
        Side::Right => home.left,
    };
    *edge(&mut i.rcWork, side) = to;
    set(&mut i.rcWork, true);
    follow(monitor, side, from, to);
}

/// Where a bar is when `much` (0 to 1) of it is past the end of the monitor. One line stays: past that it could be of the
/// monitor beside.
pub fn slid(home: &RECT, side: Side, much: f32) -> RECT {
    let deep = if side.upright() { home.right - home.left } else { home.bottom - home.top } - 1;
    let by = (deep as f32 * much).round() as i32;
    let (dx, dy) = match side {
        Side::Bottom => (0, by),
        Side::Top => (0, -by),
        Side::Left => (-by, 0),
        Side::Right => (by, 0),
    };
    RECT { left: home.left + dx, top: home.top + dy, right: home.right + dx, bottom: home.bottom + dy }
}
/// Asks a bar to be somewhere. It does not wait for the Explorer.
pub fn put(bar: HWND, to: &RECT) {
    let _ = unsafe { SetWindowPos(bar, None, to.left, to.top, 0, 0, SWP_ASYNCWINDOWPOS | SWP_NOSENDCHANGING | SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOSIZE) };
}

/// Every bar in its place and with its room, for whoever is left when the program is gone. Only while they do not hide by
/// themselves: then being away and having no room is how they are.
pub fn give_back() {
    for b in bars::all() {
        let Some(i) = of(b.monitor) else { continue };
        let side = Side::of(&b.rect, &i.rcMonitor);
        let home = bars::home(&b.rect, &i.rcMonitor);
        if home != b.rect {
            put(b.hwnd, &home);
        }
        close(b.monitor, side, &home);
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn a_bar_slides_out_and_leaves_one_line() {
        let (home, m) = (RECT { left: 0, top: 1392, right: 3440, bottom: 1440 }, RECT { left: 0, top: 0, right: 3440, bottom: 1440 });
        assert_eq!(slid(&home, Side::Bottom, 0.0), home);
        let out = slid(&home, Side::Bottom, 1.0);
        assert_eq!((out.top, out.bottom), (1439, 1487));
        assert!(bars::away(&out, &m) && bars::home(&out, &m) == home);
        let up = RECT { left: 0, top: 0, right: 80, bottom: 1440 };
        assert_eq!(bars::home(&slid(&up, Side::Left, 1.0), &m), up);
    }
}
