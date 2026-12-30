//! What Windows tells: nobody here asks again and again. Everything becomes an [`Event`] in one line.
use crate::tray::Choice;
use soleira_glass::card::Card;
use soleira_shell::bars;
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
    Parts(isize, Option<Parts>),
    Tap(std::result::Result<Page, String>),
    /// a graphics card is ready, or could not be
    Card(LUID, std::result::Result<Card, String>),
    End,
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
    static AWAKE: Cell<(bool, bool)> = const { Cell::new((true, true)) };
}
fn hear(e: Event) {
    HEARD.with_borrow_mut(|h| {
        // one of each kind is enough: they only say that it is time to look
        if !h.iter().any(|x| std::mem::discriminant(x) == std::mem::discriminant(&e)) || matches!(e, Event::Awake(_)) {
            h.push(e);
        }
    });
}

pub struct Ears {
    pub hwnd: HWND,
    from: Receiver<Event>,
    pub mouth: Mouth,
    order: [HWINEVENTHOOK; 2],
    /// only of the Explorer that owns the bars
    shell: Vec<HWINEVENTHOOK>,
}

unsafe extern "system" fn order(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    hear(Event::Order);
}
unsafe extern "system" fn shell(_: HWINEVENTHOOK, event: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
    if object == OBJID_WINDOW.0 && bars::is_bar(h) {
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
        WM_ENDSESSION if w.0 != 0 => hear(Event::End),
        _ if msg == bars && msg != 0 => hear(Event::Bars),
        _ if msg == windows && msg != 0 => {
            if matches!(w.0 as u32 & 0x7fff, HSHELL_WINDOWCREATED | HSHELL_WINDOWDESTROYED | HSHELL_WINDOWREPLACED) {
                hear(Event::Windows);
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
            let hook = |e| SetWinEventHook(e, e, None, Some(order), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
            let order = [hook(EVENT_OBJECT_REORDER), hook(EVENT_SYSTEM_FOREGROUND)];
            let (to, from) = channel();
            Ok(Ears { hwnd, from, mouth: Mouth { to, hwnd: hwnd.0 as isize }, order, shell: vec![] })
        }
    }
    pub fn listen_to(&mut self, explorer: u32) {
        self.deaf();
        let hook = |a, b| unsafe { SetWinEventHook(a, b, None, Some(shell), explorer, 0, WINEVENT_OUTOFCONTEXT) };
        self.shell = vec![hook(EVENT_OBJECT_CREATE, EVENT_OBJECT_HIDE), hook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE)];
    }
    pub fn deaf(&mut self) {
        for h in self.shell.drain(..) {
            let _ = unsafe { UnhookWinEvent(h) };
        }
    }
    pub fn all(&self) -> Vec<Event> {
        let mut m = MSG::default();
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            let _ = unsafe { DispatchMessageW(&m) };
        }
        HEARD.take().into_iter().chain(self.from.try_iter()).collect()
    }
}
impl Drop for Ears {
    fn drop(&mut self) {
        self.deaf();
        for h in self.order {
            let _ = unsafe { UnhookWinEvent(h) };
        }
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}
