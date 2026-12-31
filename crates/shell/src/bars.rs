//! Which taskbars there are, where, and whether something lies over them.
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, MonitorFromWindow};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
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
    /// Across the bar, the way that leaves the edge of the monitor.
    pub fn inward(self) -> f32 {
        if matches!(self, Side::Top | Side::Left) { 1.0 } else { -1.0 }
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

/// Where a bar is when it is not hiding: past the end of the monitor there is nothing.
pub fn home(b: &RECT, m: &RECT) -> RECT {
    let (dx, dy) = ((m.left - b.left).max(0) + (m.right - b.right).min(0), (m.top - b.top).max(0) + (m.bottom - b.bottom).min(0));
    RECT { left: b.left + dx, top: b.top + dy, right: b.right + dx, bottom: b.bottom + dy }
}

pub fn is_bar(h: HWND) -> bool {
    let mut name = [0u16; 32];
    let n = unsafe { GetClassNameW(h, &mut name) } as usize;
    matches!(String::from_utf16_lossy(&name[..n]).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

/// The window of the hidden icons opens in the middle of its arrow, wherever that is, and with little left in the corner of the
/// clock half of it would be out of the monitor. Brings it in, as far from the end as Windows leaves its own.
pub fn keep_whole(h: HWND) {
    let mut name = [0u16; 48];
    let n = unsafe { GetClassNameW(h, &mut name) } as usize;
    if String::from_utf16_lossy(&name[..n]) != "TopLevelWindowForOverflowXamlIsland" {
        return;
    }
    let (mut r, mut m) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
    unsafe {
        let _ = GetWindowRect(h, &mut r);
        // the arrow is always on the monitor, and so is the middle
        let on = MonitorFromPoint(POINT { x: r.left.midpoint(r.right), y: r.top.midpoint(r.bottom) }, MONITOR_DEFAULTTONEAREST);
        if r.right - r.left < 8 || !GetMonitorInfoW(on, &mut m).as_bool() {
            return;
        }
        let far = (12.0 * GetDpiForWindow(h) as f32 / 96.0).round() as i32;
        let by = |a: i32, b: i32, lo: i32, hi: i32| if b > hi - far { hi - far - b } else if a < lo + far { lo + far - a } else { 0 };
        let (x, y) = (by(r.left, r.right, m.rcMonitor.left, m.rcMonitor.right), by(r.top, r.bottom, m.rcMonitor.top, m.rcMonitor.bottom));
        if (x, y) != (0, 0) {
            // the Explorer may be busy, and nobody here waits for it
            let _ = SetWindowPos(h, None, r.left + x, r.top + y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS);
        }
    }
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
    hider_at(bar, rect(bar)?)
}
/// The same for a place where the bar is not yet.
fn hider_at(bar: HWND, b: RECT) -> Option<HWND> {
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
/// Brings a bar in front of what is in full screen over its place, and says what that is. It does not wait for the Explorer.
pub fn lift(bar: HWND, home: &RECT) -> Option<isize> {
    let who = hider_at(bar, *home)?;
    order(bar, HWND_TOPMOST);
    Some(who.0 as isize)
}
/// And puts it behind that again, unless it is gone or another window took its place: then the bar is where Windows wants it.
pub fn lower(bar: HWND, who: isize) -> bool {
    let (who, front) = (HWND(who as _), unsafe { GetForegroundWindow() });
    let on = |h: HWND| unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) };
    let there = unsafe { IsWindowVisible(who) }.as_bool() && !unsafe { IsIconic(who) }.as_bool() && (front == who || front.is_invalid() || on(front) != on(who));
    if there {
        order(bar, who);
    }
    there
}
fn order(bar: HWND, after: HWND) {
    let _ = unsafe { SetWindowPos(bar, Some(after), 0, 0, 0, 0, SWP_ASYNCWINDOWPOS | SWP_NOSENDCHANGING | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOMOVE | SWP_NOSIZE) };
}

/// A window that somebody works in, as far as a bar cares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
    /// what is seen of it, without the invisible frame that takes the mouse
    pub rect: RECT,
    pub maximized: bool,
    /// put against an edge or a corner by Windows
    pub snapped: bool,
    pub monitor: HMONITOR,
    /// the thread it lives in
    pub thread: u32,
}
/// The windows that could be against a bar: with a button on it, and not minimized.
pub fn windows() -> Vec<Near> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let list = unsafe { &mut *(l.0 as *mut Vec<Near>) };
        let through = unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32 & WS_EX_TRANSPARENT.0 != 0;
        if !through && !unsafe { IsIconic(h) }.as_bool() && crate::apps::has_button(h) && crate::apps::process_of(h.0 as isize) != std::process::id() {
            let mut r = RECT::default();
            let seen = unsafe { DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32) }.is_ok();
            if let Some(rect) = if seen { Some(r) } else { rect(h) } {
                list.push(Near { rect, maximized: unsafe { IsZoomed(h) }.as_bool(), snapped: snapped(h), monitor: unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) }, thread: unsafe { GetWindowThreadProcessId(h, None) } });
            }
        }
        TRUE
    }
    let mut all: Vec<Near> = vec![];
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize)) };
    all
}
/// Not in the import libraries, and in every Windows 11.
fn snapped(h: HWND) -> bool {
    type Ask = unsafe extern "system" fn(HWND) -> BOOL;
    static ASK: std::sync::LazyLock<Option<Ask>> = std::sync::LazyLock::new(|| unsafe {
        let user = windows::Win32::System::LibraryLoader::GetModuleHandleW(w!("user32.dll")).ok()?;
        std::mem::transmute(windows::Win32::System::LibraryLoader::GetProcAddress(user, s!("IsWindowArranged")))
    });
    ASK.is_some_and(|f| unsafe { f(h) }.as_bool())
}
/// Whether one of them fills the monitor until the edge where the bar is: maximized, or snapped there. One that somebody only
/// left there does not count.
pub fn filled(list: &[Near], side: Side, m: &RECT, monitor: HMONITOR) -> bool {
    list.iter().filter(|w| w.monitor == monitor).any(|w| {
        w.maximized
            || w.snapped
                && match side {
                    Side::Bottom => w.rect.bottom >= m.bottom - 3,
                    Side::Top => w.rect.top <= m.top + 3,
                    Side::Left => w.rect.left <= m.left + 3,
                    Side::Right => w.rect.right >= m.right - 3,
                }
    })
}
/// A game or a film over a whole monitor. A maximized window takes the whole monitor too when the bar floats, and what tells them
/// apart is the frame, that only a film has not.
pub fn film(m: &RECT) -> bool {
    let mut film = false;
    over(m, None, |h, r| {
        let all = r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
        let all = all && crate::apps::process_of(h.0 as isize) != std::process::id() && !of_the_shell(h) && !is_desktop(h);
        film = all && unsafe { GetWindowLongPtrW(h, GWL_STYLE) } as u32 & WS_THICKFRAME.0 == 0;
        all
    });
    film
}
fn is_desktop(h: HWND) -> bool {
    let mut name = [0u16; 32];
    let n = unsafe { GetClassNameW(h, &mut name) } as usize;
    matches!(String::from_utf16_lossy(&name[..n]).as_str(), "Progman" | "WorkerW")
}
/// A menu of any program is open, or the list of the hidden icons.
pub fn menu() -> bool {
    let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    let open = unsafe { GetGUIThreadInfo(0, &mut g) }.is_ok() && (g.flags.contains(GUI_INMENUMODE) || g.flags.contains(GUI_POPUPMENUMODE));
    let mut name = [0u16; 64];
    let n = unsafe { GetClassNameW(GetForegroundWindow(), &mut name) } as usize;
    open || String::from_utf16_lossy(&name[..n]) == "TopLevelWindowForOverflowXamlIsland"
}
/// Whether one of them is maximized where the bar is, or touches it. `bar` is where it is when it does not hide.
pub fn against(list: &[Near], bar: &RECT, side: Side, monitor: HMONITOR) -> bool {
    const CLOSE: i32 = 3;
    list.iter().any(|w| {
        let r = &w.rect;
        let along = if side.upright() { r.top < bar.bottom && r.bottom > bar.top } else { r.left < bar.right && r.right > bar.left };
        let reaches = match side {
            Side::Bottom => r.bottom >= bar.top - CLOSE && r.top < bar.top,
            Side::Top => r.top <= bar.bottom + CLOSE && r.bottom > bar.bottom,
            Side::Left => r.left <= bar.right + CLOSE && r.right > bar.right,
            Side::Right => r.right >= bar.left - CLOSE && r.left < bar.left,
        };
        w.maximized && w.monitor == monitor || along && reaches
    })
}
/// Somebody is holding a window by its title or its edge.
pub fn being_moved() -> bool {
    let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    unsafe { GetGUIThreadInfo(0, &mut g) }.is_ok() && g.flags.contains(GUI_INMOVESIZE)
}
/// Where Start, search or a panel of the corner is open. They take the keyboard, and the notices that only pass by do not.
pub fn panel() -> Option<HMONITOR> {
    let h = unsafe { GetForegroundWindow() };
    let open = !h.is_invalid() && unsafe { IsWindowVisible(h) }.as_bool() && !cloaked(h) && of_the_shell(h);
    open.then(|| unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) })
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
    fn a_window_against_the_bar() {
        let (bar, here, there) = (RECT { left: 0, top: 1380, right: 3440, bottom: 1440 }, HMONITOR(1 as _), HMONITOR(2 as _));
        let on = |l, t, r, b, maximized, monitor| against(&[Near { rect: RECT { left: l, top: t, right: r, bottom: b }, maximized, snapped: false, monitor, thread: 0 }], &bar, Side::Bottom, here);
        assert!(on(0, 0, 3440, 1380, true, here));
        // snapped to a side, and pushed under the bar
        assert!(on(1720, 0, 3440, 1380, false, here) && on(100, 900, 800, 1420, false, here));
        assert!(!on(100, 100, 800, 1370, false, here));
        // maximized on the other monitor, that begins where this one ends
        assert!(!on(-1080, -231, 0, 1641, true, there));
        // a window under everything is not against it
        assert!(!on(100, 1400, 800, 1500, false, here));
        assert!(!against(&[], &bar, Side::Bottom, here));
    }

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
