//! Whether a dock is in the way of something. A thread looks at what is under it while a window fills the monitor.
use crate::ears::{Event, Mouth};
use soleira_glass::monitor::Monitor;
use soleira_glass::peek::Peek;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Threading::{GetCurrentProcessId, WaitForSingleObject};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

/// Something came under it: this long, and it is not only passing. It leaves sooner than it comes back.
const BUSY: Duration = Duration::from_millis(260);
const CLEAR: Duration = Duration::from_millis(900);

pub struct Under {
    stop: Arc<AtomicBool>,
    boxes: Arc<Mutex<Vec<RECT>>>,
    pub area: RECT,
    pub turn: u32,
    /// nothing until it was seen
    pub busy: Option<bool>,
}
impl Drop for Under {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Every window of ours that is showing, and the bar.
fn ours(bar: isize) -> Vec<isize> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let list = unsafe { &mut *(l.0 as *mut Vec<isize>) };
        let mut who = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut who)) };
        if who == unsafe { GetCurrentProcessId() } && unsafe { IsWindowVisible(h) }.as_bool() {
            list.push(h.0 as isize);
        }
        TRUE
    }
    let mut list: Vec<isize> = vec![];
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut list as *mut _ as isize)) };
    if unsafe { IsWindowVisible(HWND(bar as _)) }.as_bool() {
        list.push(bar);
    }
    // in front of each other they change places all the time, and that is no news
    list.sort_unstable();
    list
}

/// What is believed, and since when something else is being seen.
#[derive(Default)]
struct Belief {
    now: Option<bool>,
    other: Option<Instant>,
}
impl Belief {
    /// True when it changed.
    fn see(&mut self, busy: bool, at: Instant) -> bool {
        if self.now == Some(busy) {
            self.other = None;
            return false;
        }
        let since = *self.other.get_or_insert(at);
        let done = at.saturating_duration_since(since) >= if busy || self.now.is_none() { BUSY } else { CLEAR };
        if done {
            (self.now, self.other) = (Some(busy), None);
        }
        done
    }
}

impl Under {
    /// The answers come as [`Event::Under`]. When it cannot see, there is something.
    pub fn watch(monitor: &Monitor, area: RECT, bar: isize, turn: u32, boxes: Vec<RECT>, mouth: Mouth) -> Under {
        struct Go(Monitor);
        unsafe impl Send for Go {}
        let (stop, boxes) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(boxes)));
        let (over, places, go) = (stop.clone(), boxes.clone(), Go(monitor.clone()));
        std::thread::spawn(move || {
            let go = go;
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let look = || -> windows::core::Result<()> {
                let mut peek = Peek::open(&go.0, area, &ours(bar))?;
                let (mut belief, mut seen) = (Belief::default(), None);
                while !over.load(Ordering::Relaxed) {
                    if peek.gone() {
                        return Err(E_ABORT.into());
                    }
                    let list = places.lock().unwrap().clone();
                    seen = peek.see(&list, &ours(bar))?.or(seen);
                    if let Some(b) = seen
                        && belief.see(b, Instant::now())
                    {
                        mouth.say(Event::Under(bar, turn, b));
                    }
                    std::thread::sleep(Duration::from_millis(130));
                    unsafe { WaitForSingleObject(peek.bell(), if belief.other.is_some() { 60 } else { 500 }) };
                }
                Ok(())
            };
            if let Err(e) = look() {
                crate::log(&format!("nobody can say what is under the dock: {e}"));
                mouth.say(Event::Under(bar, turn, true));
            }
        });
        Under { stop, boxes, area, turn, busy: None }
    }
    pub fn at(&self, boxes: Vec<RECT>) {
        *self.boxes.lock().unwrap() = boxes;
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn what_only_passes_is_not_believed() {
        let (t, ms) = (Instant::now(), Duration::from_millis);
        let mut b = Belief::default();
        assert!(!b.see(false, t) && b.see(false, t + ms(300)) && b.now == Some(false));
        assert!(!b.see(true, t + ms(400)) && !b.see(false, t + ms(500)) && !b.see(true, t + ms(700)));
        assert!(b.see(true, t + ms(1000)));
        assert!(!b.see(false, t + ms(1100)) && !b.see(false, t + ms(1800)) && b.see(false, t + ms(2100)));
    }
}
