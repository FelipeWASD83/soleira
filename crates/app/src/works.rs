//! What is asked of the taskbar of Windows from outside: its shape, the room over it, and whether it hides itself. All of it
//! waits for the Explorer, that may be frozen, so it happens on one thread, in order.
use crate::config::Config;
use crate::ears::{Event, Mouth};
use soleira_shell::bars::Side;
use soleira_shell::{bars, cut, room};
use std::collections::HashMap;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::WM_APP;

pub enum Job {
    /// leaves only these boxes of a bar
    Keep(isize, Vec<RECT>),
    /// the same as before, if the Explorer took it off: it does when a bar finishes to hide
    Again(isize, Vec<RECT>),
    Whole(isize),
    /// keeps `more` pixels free over a bar, in the name of a window of ours, while the bar does not hide
    Reserve { of: isize, monitor: RECT, side: Side, more: i32 },
    Free(isize),
    /// windows may go under a bar that floats, until the end of its monitor
    Open(isize, Side),
    /// and not any more: the bar that was maybe away goes to its place
    Close { bar: isize, monitor: isize, side: Side, home: RECT },
    /// the bar hides itself, or not
    Hide(bool),
    /// hides itself, and has to be told once more
    Nudge,
    Look,
    /// says when everything before it is done
    Bell(Sender<()>),
}

#[derive(Clone)]
pub struct Works(Sender<Job>);

fn data(h: isize) -> APPBARDATA {
    APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: HWND(h as _), uCallbackMessage: WM_APP + 9, ..Default::default() }
}
fn state() -> usize {
    unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data(0)) }
}
fn set_state(s: usize) {
    let mut d = data(bars::main_bar().map_or(0, |h| h.0 as isize));
    d.lParam = LPARAM(s as isize);
    unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d) };
}
/// The bar hides itself, or not, and says how it was.
pub fn hiding(on: bool) -> bool {
    let was = state();
    let to = if on { was | ABS_AUTOHIDE as usize } else { was & !(ABS_AUTOHIDE as usize) };
    if to != was {
        set_state(to);
    }
    was & ABS_AUTOHIDE as usize != 0
}

/// Everything of the Explorer that was changed from outside goes back. For whoever is left when the program is gone.
pub fn give_back(c: &mut Config) {
    cut::give_all_back();
    if state() & ABS_AUTOHIDE as usize == 0 {
        room::give_back();
    }
    if let Some(was) = c.dock.was_hiding.take() {
        hiding(was);
        c.save();
    }
}

struct Strip {
    monitor: RECT,
    side: Side,
    more: i32,
    here: bool,
}
fn strip(of: isize, s: &mut Strip, wanted: bool) {
    unsafe {
        if !wanted {
            if std::mem::take(&mut s.here) {
                SHAppBarMessage(ABM_REMOVE, &mut data(of));
            }
            return;
        }
        if s.here {
            return;
        }
        let mut d = data(of);
        if SHAppBarMessage(ABM_NEW, &mut d) == 0 {
            return;
        }
        d.rc = s.monitor;
        let cut = |d: &mut APPBARDATA| match s.side {
            Side::Bottom => (d.uEdge, d.rc.top) = (ABE_BOTTOM, d.rc.bottom - s.more),
            Side::Top => (d.uEdge, d.rc.bottom) = (ABE_TOP, d.rc.top + s.more),
            Side::Left => (d.uEdge, d.rc.right) = (ABE_LEFT, d.rc.left + s.more),
            Side::Right => (d.uEdge, d.rc.left) = (ABE_RIGHT, d.rc.right - s.more),
        };
        cut(&mut d);
        SHAppBarMessage(ABM_QUERYPOS, &mut d);
        cut(&mut d);
        SHAppBarMessage(ABM_SETPOS, &mut d);
        s.here = true;
    }
}

impl Works {
    pub fn new(mouth: Mouth) -> Works {
        let (to, from) = channel::<Job>();
        std::thread::spawn(move || {
            let mut strips: HashMap<isize, Strip> = HashMap::new();
            let mut hides = None;
            while let Ok(job) = from.recv() {
                match job {
                    Job::Keep(bar, boxes) => {
                        let done = cut::keep(HWND(bar as _), &boxes);
                        mouth.say(Event::Cut(bar, done.map_err(String::from)));
                    }
                    Job::Again(bar, boxes) => {
                        if cut::is_cut(HWND(bar as _)) {
                            let _ = cut::keep(HWND(bar as _), &boxes);
                        }
                    }
                    Job::Whole(bar) => {
                        cut::give_back(HWND(bar as _));
                    }
                    Job::Reserve { of, monitor, side, more } => {
                        let hidden = state() & ABS_AUTOHIDE as usize != 0;
                        let same = strips.get(&of).is_some_and(|s| (s.monitor, s.side, s.more) == (monitor, side, more));
                        if !same {
                            if let Some(s) = strips.get_mut(&of) {
                                strip(of, s, false);
                            }
                            strips.insert(of, Strip { monitor, side, more, here: false });
                        }
                        strip(of, strips.get_mut(&of).unwrap(), !hidden && more > 0);
                    }
                    Job::Free(of) => {
                        if let Some(mut s) = strips.remove(&of) {
                            strip(of, &mut s, false);
                        }
                    }
                    Job::Open(monitor, side) => {
                        if room::open(HMONITOR(monitor as _), side) {
                            crate::log("windows may go under the bar");
                        }
                    }
                    Job::Close { bar, monitor, side, home } => {
                        room::put(HWND(bar as _), &home);
                        room::close(HMONITOR(monitor as _), side, &home);
                    }
                    Job::Hide(on) => {
                        let was = hiding(on);
                        if was != on {
                            mouth.say(Event::WasHiding(was));
                        }
                    }
                    Job::Nudge => {
                        if hiding(false) {
                            // both at once are nothing for the Explorer
                            std::thread::sleep(Duration::from_millis(300));
                            hiding(true);
                        }
                    }
                    Job::Look => {}
                    Job::Bell(to) => {
                        let _ = to.send(());
                        continue;
                    }
                }
                let now = state() & ABS_AUTOHIDE as usize != 0;
                if hides != Some(now) {
                    hides = Some(now);
                    for (of, s) in &mut strips {
                        strip(*of, s, !now && s.more > 0);
                    }
                    mouth.say(Event::Hides(now));
                }
            }
        });
        Works(to)
    }
    pub fn ask(&self, j: Job) {
        let _ = self.0.send(j);
    }
    /// Waits for what was asked. False when the Explorer does not answer.
    pub fn done(&self, most: Duration) -> bool {
        let (to, from) = channel();
        self.ask(Job::Bell(to));
        from.recv_timeout(most).is_ok()
    }
}
