//! The Windows key, pressed alone, for the menu of ours. Nothing is put in the way of the keyboard: Windows only tells this thread
//! what was pressed, and of all the keys the only question is whether it was that one. While it is still down, a key that does not
//! exist is pressed too, and so for Windows it was not alone and its own menu stays closed. If that did not get through, as over a
//! program of an administrator, the menu of Windows opens and ours does not.
use crate::ears::{Event, Mouth};
use soleira_shell::bars;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// No keyboard has it and no program uses it.
pub const NOBODY: u16 = 0xE8;
/// Held for longer it was not a call.
const LONG: Duration = Duration::from_millis(900);

static ON: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct State {
    down: Option<Instant>,
    alone: bool,
    /// the key that does not exist got through
    masked: bool,
    /// the others that are down
    held: std::collections::HashSet<u16>,
}
impl State {
    /// `mask` presses the other key. True when the menu should open.
    fn key(&mut self, vk: u16, up: bool, on: bool, mask: impl FnOnce()) -> bool {
        let win = vk == VK_LWIN.0 || vk == VK_RWIN.0;
        match (win, up) {
            (true, false) if self.down.is_none() => {
                (self.down, self.alone, self.masked) = (Some(Instant::now()), on, false);
                if on {
                    mask();
                }
            }
            (true, true) => {
                return self.down.take().is_some_and(|t| t.elapsed() < LONG) && self.alone && self.masked;
            }
            (false, _) if vk == NOBODY => self.masked = true,
            (false, false) => {
                self.alone = false;
                self.held.insert(vk);
            }
            // a shortcut of Windows, as Win+E, hides the press and tells only that it was let go
            (false, true) => self.alone &= self.held.remove(&vk),
            _ => {}
        }
        false
    }
}
thread_local! {
    static STATE: RefCell<(State, Option<Mouth>)> = RefCell::new((State::default(), None));
}

/// A game or a film has the screen: the key is of Windows there.
fn busy() -> bool {
    unsafe {
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY), &mut m).as_bool() && bars::film(&m.rcMonitor)
    }
}
/// Some other key is down now, even one that nobody told about.
fn others() -> bool {
    (VK_BACK.0..0xFF).filter(|k| ![VK_LWIN.0, VK_RWIN.0, NOBODY].contains(k)).any(|k| unsafe { GetAsyncKeyState(k as i32) } < 0)
}
fn mask() {
    let one = |up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(NOBODY), dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() } } };
    unsafe { SendInput(&[one(false), one(true)], size_of::<INPUT>() as i32) };
}

extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_INPUT {
        let mut r = RAWINPUT::default();
        let mut size = size_of::<RAWINPUT>() as u32;
        let got = unsafe { GetRawInputData(HRAWINPUT(l.0 as _), RID_INPUT, Some(&mut r as *mut _ as _), &mut size, size_of::<RAWINPUTHEADER>() as u32) };
        if got != u32::MAX && r.header.dwType == RIM_TYPEKEYBOARD.0 {
            let k = unsafe { r.data.keyboard };
            let up = k.Flags as u32 & RI_KEY_BREAK != 0;
            let win = k.VKey == VK_LWIN.0 || k.VKey == VK_RWIN.0;
            let on = win && !up && ON.load(Ordering::Relaxed) && !busy();
            STATE.with_borrow_mut(|(s, mouth)| {
                if s.key(k.VKey, up, on, mask)
                    && !others()
                    && let Some(m) = mouth
                {
                    m.say(Event::Start);
                }
            });
        }
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// Turns it on or off. The thread is born the first time it is on.
pub fn listen(on: bool, mouth: &Mouth) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ON.store(on, Ordering::Relaxed);
    if !on {
        return;
    }
    let mouth = mouth.clone();
    ONCE.call_once(|| {
        std::thread::spawn(move || unsafe {
            STATE.with_borrow_mut(|s| s.1 = Some(mouth));
            let Ok(me) = GetModuleHandleW(None) else { return };
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: me.into(), lpszClassName: w!("Soleira.Key"), ..Default::default() });
            let Ok(h) = CreateWindowExW(Default::default(), w!("Soleira.Key"), None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(me.into()), None) else { return };
            let keyboard = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: RIDEV_INPUTSINK, hwndTarget: h };
            if RegisterRawInputDevices(&[keyboard], size_of::<RAWINPUTDEVICE>() as u32).is_err() {
                return;
            }
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                DispatchMessageW(&m);
            }
        });
    });
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn only_the_key_alone_opens_it() {
        let (win, e) = (VK_LWIN.0, 0x45);
        let run = |keys: &[(u16, bool)], on: bool| {
            let mut s = State::default();
            keys.iter().fold(false, |r, (k, up)| s.key(*k, *up, on, || {}) || r)
        };
        let none = [(NOBODY, false), (NOBODY, true)];
        let with = |mid: &[(u16, bool)]| [&[(win, false)][..], &none, mid, &[(win, true)]].concat();
        assert!(run(&with(&[]), true));
        // it repeats while it is held
        assert!(run(&with(&[(win, false)]), true));
        assert!(!run(&with(&[(e, false), (e, true)]), true));
        assert!(!run(&with(&[]), false));
        // the other key never came: Windows opened its own
        assert!(!run(&[(win, false), (win, true)], true));
        // what was let go after the key went down was not pressed with it
        assert!(run(&[&[(e, false)][..], &with(&[(e, true)])].concat(), true));
        // and one that only tells it was let go was a shortcut of Windows
        assert!(!run(&with(&[(e, true)]), true));
    }
}
