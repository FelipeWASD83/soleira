//! Which taskbars there are, where, and whether something lies over them.
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{HMONITOR, MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Side {
    #[default]
    Bottom,
    Top,
    Left,
    Right,
}
impl Side {
    /// Build 26300 lets the bar live on any side.
    pub fn of(bar: &RECT, monitor: &RECT) -> Side {
        let (w, h) = (bar.right - bar.left, bar.bottom - bar.top);
        // where its middle is: a bar that hides itself hangs over the end of the monitor
        let near = |a: i32, b: i32, from: i32, to: i32| (a + b) < (from + to);
        match (w >= h, near(bar.top, bar.bottom, monitor.top, monitor.bottom), near(bar.left, bar.right, monitor.left, monitor.right)) {
            (true, true, _) => Side::Top,
            (true, false, _) => Side::Bottom,
            (false, _, true) => Side::Left,
            (false, _, false) => Side::Right,
        }
    }
    pub fn upright(self) -> bool {
        matches!(self, Side::Left | Side::Right)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub hwnd: HWND,
    pub main: bool,
    pub rect: RECT,
    pub monitor: HMONITOR,
}

pub fn rect(h: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r) }.ok()?;
    (r.right > r.left && r.bottom > r.top).then_some(r)
}

/// The one with the clock and the hidden icons. It belongs to the Explorer that runs the desktop.
pub fn main_bar() -> Option<HWND> {
    unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.ok()
}
/// The process of the Explorer that owns the bars.
pub fn explorer() -> Option<u32> {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(main_bar()?, Some(&mut pid)) };
    (pid != 0).then_some(pid)
}

pub fn all() -> Vec<Bar> {
    let mut list = vec![];
    let mut add = |hwnd: HWND, main| {
        if let Some(rect) = rect(hwnd) {
            list.push(Bar { hwnd, main, rect, monitor: unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) } });
        }
    };
    if let Some(h) = main_bar() {
        add(h, true);
    }
    let mut last = None;
    while let Ok(h) = unsafe { FindWindowExW(None, last, w!("Shell_SecondaryTrayWnd"), None) } {
        add(h, false);
        last = Some(h);
    }
    list
}

/// The bar that hides itself is out of its monitor, or on its way.
pub fn away(bar: &RECT, monitor: &RECT) -> bool {
    bar.left < monitor.left - 1 || bar.top < monitor.top - 1 || bar.right > monitor.right + 1 || bar.bottom > monitor.bottom + 1
}

pub fn is_bar(h: HWND) -> bool {
    let mut name = [0u16; 32];
    let n = unsafe { GetClassNameW(h, &mut name) } as usize;
    matches!(String::from_utf16_lossy(&name[..n]).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

fn cloaked(h: HWND) -> bool {
    let mut v = 0u32;
    unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut v as *mut _ as _, 4) }.is_ok() && v != 0
}

/// The windows over `place`, from the top one down to `until`. Layers that let the mouse through (assistants, glass,
/// overlays of games) do not count.
fn over(place: &RECT, until: Option<HWND>, mut each: impl FnMut(HWND, &RECT) -> bool) -> bool {
    let mut next = unsafe { GetTopWindow(None) };
    while let Ok(h) = next {
        if Some(h) == until {
            return false;
        }
        next = unsafe { GetWindow(h, GW_HWNDNEXT) };
        if !unsafe { IsWindowVisible(h) }.as_bool() {
            continue;
        }
        let Some(r) = rect(h) else { continue };
        if r.left >= place.right || r.right <= place.left || r.top >= place.bottom || r.bottom <= place.top {
            continue;
        }
        let ex = unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32;
        if ex & WS_EX_TRANSPARENT.0 != 0 || cloaked(h) {
            continue;
        }
        if each(h, &r) {
            return true;
        }
    }
    false
}

/// Start, search and the panels of the corner use a window of the size of the screen, almost all of it empty.
fn of_the_shell(h: HWND) -> bool {
    let file = crate::apps::file_of(crate::apps::process_of(h.0 as isize)).unwrap_or_default().to_lowercase();
    ["startmenuexperiencehost.exe", "searchhost.exe", "searchapp.exe", "shellexperiencehost.exe", "shellhost.exe"].iter().any(|n| file.ends_with(n))
}

/// The window above the bar that hides it whole: a game or a film in full screen, never one of ours.
fn hider(bar: HWND) -> Option<HWND> {
    let b = rect(bar)?;
    let mut who = None;
    over(&b, Some(bar), |h, r| {
        let all = r.left <= b.left && r.top <= b.top && r.right >= b.right && r.bottom >= b.bottom;
        let all = all && crate::apps::process_of(h.0 as isize) != std::process::id() && !of_the_shell(h);
        who = all.then_some(h);
        all
    });
    // while Start is open the bar is above everything and is not even in the list: nothing covers it then
    who.filter(|h| under(*h, bar))
}
/// Going down from a window, the other one comes.
fn under(from: HWND, what: HWND) -> bool {
    std::iter::successors(Some(from), |h| unsafe { GetWindow(*h, GW_HWNDNEXT) }.ok()).any(|h| h == what)
}
/// Who does it, for the diary.
pub fn cover(bar: HWND) -> String {
    let Some(h) = hider(bar) else { return "nobody".into() };
    let mut name = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut name) } as usize;
    format!("{} of {}", String::from_utf16_lossy(&name[..n]), crate::apps::file_of(crate::apps::process_of(h.0 as isize)).unwrap_or_default().rsplit('\\').next().unwrap_or_default())
}
pub fn covered(bar: HWND) -> bool {
    rect(bar).is_none() || hider(bar).is_some()
}

/// A window near the bar forbids captures (a film, a password manager): the glass would see black there.
pub fn secret_near(place: &RECT) -> bool {
    over(place, None, |h, _| {
        let mut kind = 0u32;
        unsafe { GetWindowDisplayAffinity(h, &mut kind) }.is_ok() && kind == WDA_MONITOR.0
    })
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn the_side_is_seen_even_while_the_bar_hides() {
        let m = RECT { left: -1080, top: -231, right: 0, bottom: 1689 };
        let at = |l, t, r, b| Side::of(&RECT { left: l, top: t, right: r, bottom: b }, &m);
        assert_eq!(at(-1080, 1641, 0, 1689), Side::Bottom);
        assert_eq!(at(-1080, 1687, 0, 1735), Side::Bottom);
        assert_eq!(at(-1080, -277, 0, -229), Side::Top);
        assert_eq!(at(-1080, -231, -1000, 1689), Side::Left);
        assert_eq!(at(-2, -231, 78, 1689), Side::Right);
    }
}
