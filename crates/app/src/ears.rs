//! What Windows tells: nobody here asks again and again. Everything becomes an [`Event`] in one line.
use crate::palette::Palette;
use crate::tray::Choice;
use soleira_glass::card::Card;
use soleira_glass::eye::Eye;
use soleira_shell::art::Kind;
use soleira_shell::bars;
use crate::census::Roster;
use soleira_shell::jump::Jump;
use soleira_shell::parts::Parts;
use soleira_shell::tap::Page;
use std::cell::{Cell, RefCell};
use std::sync::mpsc::{Receiver, Sender, channel};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::*;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

#[derive(Debug)]
pub enum Event {
    /// monitors, resolution, scale
    Display,
    /// theme, accent, transparency, movement
    Setting,
    /// the Explorer made its bars
    Bars,
    Resume,
    /// somebody is looking: the screen is on and the session is open
    Awake(bool),
    /// a window was born or ended: the bar will have more or less buttons
    Windows,
    /// what is over what changed
    Order,
    /// a bar moved, came or went
    Moved,
    /// something on a bar changed
    Buttons,
    Pick(Choice),
    /// a shortcut of a style: which one
    Key(i32),
    Parts(isize, Option<Parts>),
    Tap(std::result::Result<Page, String>),
    /// a graphics card is ready, or could not be
    Card(LUID, std::result::Result<Card, String>),
    /// the glass of a bar can see again, or could not: the bar, and which of the times it was asked
    Eye(isize, u32, std::result::Result<Box<Eye>, String>),
    /// whether there is something under a dock: the bar, and which of the times it was asked
    Under(isize, u32, bool),
    End,
    /// a window came to the front, or none did
    Front(isize),
    /// a window asks to be looked at
    Calls(isize),
    /// a title changed
    Title,
    /// the keyboard moved inside a bar
    Focus,
    Focused(Option<String>),
    Roster(Box<Roster>),
    Jump(String, Jump),
    /// the Recycle Bin may have changed
    Trash,
    /// what one thing of Windows may look like, drawn in a size
    Gallery(Kind, u32, Vec<(Option<&'static str>, Vec<u8>)>),
    /// a bar was cut, or could not be
    Cut(isize, std::result::Result<(), String>),
    /// whether the bars hide themselves, and whether they did before we asked
    Hides(bool),
    WasHiding(bool),
    /// a window was moved, maximized, minimized, or went to another desktop
    Placed,
    /// the wallpaper may be another
    Paper,
    /// the colors of the wallpaper in each monitor that was asked about, and whether it is one that moves
    Papers(Vec<(isize, Option<Palette>)>, bool),
    /// the key of Windows, alone
    Start,
    /// the colors of the cover of what is playing
    Song(Option<Palette>),
}

/// For the other threads: says something and wakes the main one.
#[derive(Clone)]
pub struct Mouth {
    to: Sender<Event>,
    hwnd: isize,
}
impl Mouth {
    pub fn say(&self, e: Event) {
        let _ = self.to.send(e);
        let _ = unsafe { PostMessageW(Some(HWND(self.hwnd as _)), WM_APP, WPARAM(0), LPARAM(0)) };
    }
}

thread_local! {
    static HEARD: RefCell<Vec<Event>> = const { RefCell::new(vec![]) };
    static TOLD: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
    /// the threads whose windows are heard when they move: the ones with a button on the bar. The pointer is a window too,
    /// and hearing everybody would wake the program each time the mouse moves
    static FOLLOWED: RefCell<Vec<(u32, HWINEVENTHOOK)>> = const { RefCell::new(vec![]) };
    static AWAKE: Cell<(bool, bool)> = const { Cell::new((true, true)) };
}
fn hear(e: Event) {
    HEARD.with_borrow_mut(|h| {
        // one of each kind is enough: they only say that it is time to look
        if !h.iter().any(|x| std::mem::discriminant(x) == std::mem::discriminant(&e)) || matches!(e, Event::Awake(_) | Event::Front(_) | Event::Calls(_)) {
            h.push(e);
        }
    });
}

pub struct Ears {
    pub hwnd: HWND,
    from: Receiver<Event>,
    pub mouth: Mouth,
    order: [HWINEVENTHOOK; 5],
    /// only of the Explorer that owns the bars
    shell: Vec<HWINEVENTHOOK>,
}

unsafe extern "system" fn order(_: HWINEVENTHOOK, event: u32, h: HWND, _: i32, _: i32, _: u32, _: u32) {
    if event == EVENT_SYSTEM_FOREGROUND {
        // it may be too new to be known
        follow(unsafe { GetWindowThreadProcessId(h, None) });
    }
    hear(Event::Order);
}
unsafe extern "system" fn placed(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object == OBJID_WINDOW.0 {
        bars::keep_whole(h);
    }
    if object == OBJID_WINDOW.0 && child == 0 && !h.is_invalid() && unsafe { GetAncestor(h, GA_ROOT) } == h {
        hear(Event::Placed);
    }
}
/// True when it was not followed yet.
fn follow(thread: u32) -> bool {
    FOLLOWED.with_borrow_mut(|all| {
        if thread == 0 || all.iter().any(|x| x.0 == thread) {
            return false;
        }
        let hook = unsafe { SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(placed), 0, thread, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) };
        if !hook.is_invalid() {
            all.push((thread, hook));
        }
        !hook.is_invalid()
    })
}
/// Follows the windows of these threads and of no other. True when some is new: it may have moved before anybody heard.
pub fn follow_only(threads: &[u32]) -> bool {
    FOLLOWED.with_borrow_mut(|all| {
        all.retain(|(t, hook)| {
            let stays = threads.contains(t);
            if !stays {
                let _ = unsafe { UnhookWinEvent(*hook) };
            }
            stays
        })
    });
    threads.iter().fold(false, |new, t| follow(*t) | new)
}
unsafe extern "system" fn shell(_: HWINEVENTHOOK, event: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
    if object == OBJID_WINDOW.0 && matches!(event, EVENT_OBJECT_SHOW | EVENT_OBJECT_LOCATIONCHANGE) {
        bars::keep_whole(h);
    }
    if event == EVENT_OBJECT_FOCUS {
        if bars::is_bar(unsafe { GetAncestor(h, GA_ROOT) }) {
            hear(Event::Focus);
        }
    } else if object == OBJID_WINDOW.0 && bars::is_bar(h) {
        hear(Event::Moved);
    } else if event != EVENT_OBJECT_LOCATIONCHANGE && bars::is_bar(unsafe { GetAncestor(h, GA_ROOT) }) {
        hear(Event::Buttons);
    }
}

unsafe extern "system" fn message(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let (bars, windows) = TOLD.get();
    let awake = |screen: Option<bool>, session: Option<bool>| {
        let (a, b) = AWAKE.get();
        let now = (screen.unwrap_or(a), session.unwrap_or(b));
        AWAKE.set(now);
        hear(Event::Awake(now.0 && now.1));
    };
    match msg {
        WM_DISPLAYCHANGE | WM_DPICHANGED => hear(Event::Display),
        WM_SETTINGCHANGE if w.0 as u32 == SPI_SETDESKWALLPAPER.0 => hear(Event::Paper),
        WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED | WM_THEMECHANGED => hear(Event::Setting),
        WM_WTSSESSION_CHANGE => match w.0 as u32 {
            WTS_SESSION_LOCK => awake(None, Some(false)),
            WTS_SESSION_UNLOCK => awake(None, Some(true)),
            _ => {}
        },
        WM_POWERBROADCAST => {
            match w.0 as u32 {
                PBT_APMRESUMEAUTOMATIC => hear(Event::Resume),
                PBT_POWERSETTINGCHANGE => {
                    let s = unsafe { &*(l.0 as *const POWERBROADCAST_SETTING) };
                    if s.PowerSetting == GUID_CONSOLE_DISPLAY_STATE {
                        awake(Some(s.Data[0] != 0), None);
                    }
                }
                _ => {}
            }
            return LRESULT(1);
        }
        WM_HOTKEY => hear(Event::Key(w.0 as i32)),
        WM_ENDSESSION if w.0 != 0 => hear(Event::End),
        _ if msg == bars && msg != 0 => hear(Event::Bars),
        _ if msg == windows && msg != 0 => {
            const HIGH: u32 = 0x8000;
            match w.0 as u32 {
                HSHELL_WINDOWCREATED | HSHELL_WINDOWDESTROYED | HSHELL_WINDOWREPLACED => hear(Event::Windows),
                x if x & !HIGH == HSHELL_WINDOWACTIVATED => hear(Event::Front(l.0)),
                x if x == HSHELL_REDRAW | HIGH => hear(Event::Calls(l.0)),
                HSHELL_REDRAW => hear(Event::Title),
                x if matches!(x & !HIGH, HSHELL_WINDOWCREATED | HSHELL_WINDOWDESTROYED | HSHELL_WINDOWREPLACED) => hear(Event::Windows),
                _ => {}
            }
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
    LRESULT(0)
}

impl Ears {
    pub fn new() -> Result<Ears> {
        unsafe {
            let me: HINSTANCE = GetModuleHandleW(None)?.into();
            let class = w!("SoleiraEars");
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(message), hInstance: me, lpszClassName: class, ..Default::default() });
            let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class, w!("Soleira"), WS_POPUP, 0, 0, 0, 0, None, None, Some(me), None)?;
            TOLD.set((RegisterWindowMessageW(w!("TaskbarCreated")), RegisterWindowMessageW(w!("SHELLHOOK"))));
            let _ = RegisterShellHookWindow(hwnd);
            let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
            let _ = RegisterPowerSettingNotification(HANDLE(hwnd.0), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
            let hook = |a, b, f| SetWinEventHook(a, b, None, Some(f), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
            let order = [
                hook(EVENT_OBJECT_REORDER, EVENT_OBJECT_REORDER, order as _),
                hook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, order as _),
                hook(EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND, placed as _),
                hook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, placed as _),
                hook(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED, placed as _),
            ];
            let (to, from) = channel();
            Ok(Ears { hwnd, from, mouth: Mouth { to, hwnd: hwnd.0 as isize }, order, shell: vec![] })
        }
    }
    pub fn listen_to(&mut self, explorer: u32) {
        self.deaf();
        let hook = |a, b| unsafe { SetWinEventHook(a, b, None, Some(shell), explorer, 0, WINEVENT_OUTOFCONTEXT) };
        self.shell = vec![hook(EVENT_OBJECT_CREATE, EVENT_OBJECT_HIDE), hook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE), hook(EVENT_OBJECT_FOCUS, EVENT_OBJECT_FOCUS)];
    }
    pub fn deaf(&mut self) {
        for h in self.shell.drain(..) {
            let _ = unsafe { UnhookWinEvent(h) };
        }
    }
    pub fn all(&self) -> Vec<Event> {
        pump();
        HEARD.take().into_iter().chain(self.from.try_iter()).collect()
    }
}
/// Takes the messages of the windows of this thread. What they say stays in `HEARD`.
pub fn pump() {
    let mut m = MSG::default();
    while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
        let _ = unsafe { DispatchMessageW(&m) };
    }
}
impl Drop for Ears {
    fn drop(&mut self) {
        self.deaf();
        follow_only(&[]);
        for h in self.order {
            let _ = unsafe { UnhookWinEvent(h) };
        }
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}
