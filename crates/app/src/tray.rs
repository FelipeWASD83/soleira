//! The icon near the clock and its menu, on a thread of their own: an open menu stops the thread it lives on, and the
//! glass must go on.
use crate::mine::Pick;
use crate::scene::{Scene, When};
use crate::style::{Color, OWN, Style};
use crate::words::Lang;
use soleira_shell::art::Kind;
use std::cell::RefCell;
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// Ready colors for the style Color, in the order of their names.
pub fn colors() -> [Color; 9] {
    ["wallpaper", "windows", "#2b2e34", "#4b1525", "#10182f>#2c1f4d", "#0b3450>#0d5a64", "#11362a>#1f4a3c", "#381f52>#5b2350", "#5a2413>#743a12"].map(|c| c.parse().unwrap())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Seat {
    pub id: String,
    pub label: String,
    pub style: Style,
    pub color: Option<Color>,
    pub music: bool,
    pub changed: bool,
    pub steady: bool,
    pub when: When,
}
/// What the menu shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Facts {
    pub lang: Lang,
    pub on: bool,
    pub same: bool,
    pub key: bool,
    /// there is a dock somewhere
    pub dock: bool,
    pub seats: Vec<Seat>,
    /// name, the keys that call it, and whether it is the one that is on
    pub favorites: Vec<(Pick, String, String, bool)>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    Style(String, Style),
    Color(String, Color),
    /// a little of the color of the wallpaper on a style that has none
    Tint(String, bool),
    Music(String, bool),
    Steady(String, bool),
    When(String, Scene, Option<Style>),
    Default(String),
    Same(bool),
    Look(Kind),
    Pick(Pick),
    /// the window of the program
    Window,
    On(bool),
    Quit,
}

const CALL: u32 = WM_APP + 1;
const FACTS: u32 = WM_APP + 2;
const TELL: u32 = WM_APP + 3;
const LEAVE: u32 = WM_APP + 4;

struct Inside {
    facts: Arc<Mutex<Facts>>,
    say: Box<dyn Fn(Choice)>,
    notice: Arc<Mutex<Option<(String, String)>>>,
    icon: HICON,
    /// Windows made the taskbar again: the icon has to be put there again
    again: u32,
}
thread_local!(static INSIDE: RefCell<Option<Inside>> = const { RefCell::new(None) });

pub struct Tray {
    hwnd: isize,
    facts: Arc<Mutex<Facts>>,
    notice: Arc<Mutex<Option<(String, String)>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Tray {
    pub fn new(facts: Facts, say: impl Fn(Choice) + Send + 'static) -> Tray {
        let (facts, notice) = (Arc::new(Mutex::new(facts)), Arc::new(Mutex::new(None)));
        let (f, n) = (facts.clone(), notice.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            let hwnd = live(f, n, Box::new(say));
            let _ = tx.send(hwnd.0 as isize);
            let mut m = MSG::default();
            while unsafe { GetMessageW(&mut m, None, 0, 0) }.0 > 0 {
                let _ = unsafe { DispatchMessageW(&m) };
            }
        });
        Tray { hwnd: rx.recv().unwrap_or(0), facts, notice, thread: Some(thread) }
    }
    fn post(&self, m: u32) {
        let _ = unsafe { PostMessageW(Some(HWND(self.hwnd as _)), m, WPARAM(0), LPARAM(0)) };
    }
    pub fn know(&self, f: Facts) {
        let mut old = self.facts.lock().unwrap();
        if *old != f {
            *old = f;
            self.post(FACTS);
        }
    }
    pub fn tell(&self, title: &str, text: &str) {
        *self.notice.lock().unwrap() = Some((title.into(), text.into()));
        self.post(TELL);
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        self.post(LEAVE);
        // the icon is of the Explorer: frozen, it would hold the whole program here
        if let Some(t) = self.thread.take() {
            for _ in 0..40 {
                if t.is_finished() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
        }
    }
}

fn live(facts: Arc<Mutex<Facts>>, notice: Arc<Mutex<Option<(String, String)>>>, say: Box<dyn Fn(Choice)>) -> HWND {
    unsafe {
        let me: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        // menus follow the dark theme of Windows. The door has no name, so nothing depends on it
        if let Ok(ux) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)
            && let Some(f) = GetProcAddress(ux, PCSTR(135 as _))
        {
            let allow: extern "system" fn(i32) -> i32 = std::mem::transmute(f);
            allow(1);
        }
        let class = w!("SoleiraTray");
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(hear), hInstance: me, lpszClassName: class, ..Default::default() });
        // a window nobody sees, but a real one: Windows tells only those when the taskbar is made again
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class, w!("Soleira"), WS_POPUP, 0, 0, 0, 0, None, None, Some(me), None).unwrap_or_default();
        let size = GetSystemMetrics(SM_CXSMICON) * 2;
        let icon = LoadImageW(Some(me), PCWSTR(1 as _), IMAGE_ICON, size, size, LR_DEFAULTCOLOR).map(|h| HICON(h.0)).unwrap_or_default();
        INSIDE.set(Some(Inside { facts, notice, say, icon, again: RegisterWindowMessageW(w!("TaskbarCreated")) }));
        put(hwnd, NIM_ADD, None);
        hwnd
    }
}

fn fill(to: &mut [u16], s: &str) {
    let text: Vec<u16> = s.encode_utf16().take(to.len() - 1).collect();
    to[..text.len()].copy_from_slice(&text);
}

fn put(hwnd: HWND, how: NOTIFY_ICON_MESSAGE, notice: Option<(String, String)>) {
    INSIDE.with_borrow(|i| {
        let Some(i) = i else { return };
        let mut n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP, uCallbackMessage: CALL, hIcon: i.icon, ..Default::default() };
        let f = i.facts.lock().unwrap();
        fill(&mut n.szTip, if f.on { "Soleira" } else { f.lang.resting_tip() });
        if let Some((title, text)) = notice {
            n.uFlags |= NIF_INFO;
            n.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON;
            fill(&mut n.szInfoTitle, &title);
            fill(&mut n.szInfo, &text);
        }
        let _ = unsafe { Shell_NotifyIconW(how, &n) };
    });
}

unsafe extern "system" fn hear(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let again = INSIDE.with_borrow(|i| i.as_ref().map_or(0, |i| i.again));
    match msg {
        CALL if l.0 as u32 == WM_RBUTTONUP => menu(hwnd),
        CALL if l.0 as u32 == WM_LBUTTONUP => INSIDE.with_borrow(|i| (i.as_ref().unwrap().say)(Choice::Window)),
        FACTS => put(hwnd, NIM_MODIFY, None),
        TELL => {
            let n = INSIDE.with_borrow(|i| i.as_ref().and_then(|i| i.notice.lock().unwrap().take()));
            put(hwnd, NIM_MODIFY, n);
        }
        LEAVE => {
            put(hwnd, NIM_DELETE, None);
            unsafe { PostQuitMessage(0) };
        }
        _ if msg == again && msg != 0 => put(hwnd, NIM_ADD, None),
        _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
    LRESULT(0)
}

fn menu(hwnd: HWND) {
    let Some(f) = INSIDE.with_borrow(|i| i.as_ref().map(|i| i.facts.lock().unwrap().clone())) else { return };
    let mut choices: Vec<Choice> = vec![];
    unsafe {
        let Ok(root) = CreatePopupMenu() else { return };
        let mut item = |m: HMENU, text: &str, mark: bool, c: Choice| {
            choices.push(c);
            let _ = AppendMenuW(m, MF_STRING | if mark { MF_CHECKED } else { MF_UNCHECKED }, choices.len(), &HSTRING::from(text));
        };
        let line = |m: HMENU| {
            let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
        };
        item(root, f.lang.open_window(), false, Choice::Window);
        let _ = SetMenuDefaultItem(root, 0, 1);
        line(root);
        for (p, name, keys, on) in &f.favorites {
            let keys = if keys.is_empty() { String::new() } else { format!("\t{keys}") };
            item(root, &format!("{}{keys}", name.replace('&', "&&")), *on, Choice::Pick(*p));
        }
        if !f.favorites.is_empty() {
            line(root);
        }
        let seats = if f.same { &f.seats[..f.seats.len().min(1)] } else { &f.seats[..] };
        for s in seats.iter().filter(|_| f.on) {
            let Ok(sub) = CreatePopupMenu() else { continue };
            for style in Style::ALL {
                if style == Style::Color {
                    let Ok(more) = CreatePopupMenu() else { continue };
                    for (i, c) in colors().into_iter().enumerate() {
                        item(more, f.lang.color(i), s.style == style && s.color.unwrap_or(OWN) == c, Choice::Color(s.id.clone(), c));
                    }
                    let _ = AppendMenuW(sub, MF_POPUP | if s.style == style { MF_CHECKED } else { MF_UNCHECKED }, more.0 as usize, &HSTRING::from(f.lang.style(style)));
                } else {
                    item(sub, f.lang.style(style), s.style == style, Choice::Style(s.id.clone(), style));
                }
            }
            line(sub);
            if s.style != Style::Color {
                let on = s.color == Some(Color::Wallpaper);
                item(sub, f.lang.tint(), on, Choice::Tint(s.id.clone(), !on));
            }
            item(sub, f.lang.music(), s.music, Choice::Music(s.id.clone(), !s.music));
            if let Ok(more) = CreatePopupMenu() {
                item(more, f.lang.reacts(), !s.steady, Choice::Steady(s.id.clone(), !s.steady));
                line(more);
                for (scene, name) in [(Scene::Window, f.lang.with_window()), (Scene::Panel, f.lang.with_panel())] {
                    let Ok(list) = CreatePopupMenu() else { continue };
                    item(list, f.lang.by_itself(), s.when.of(scene).is_none(), Choice::When(s.id.clone(), scene, None));
                    line(list);
                    for style in Style::ALL.into_iter().filter(|x| s.style.becomes(*x)) {
                        item(list, f.lang.style(style), s.when.of(scene) == Some(style), Choice::When(s.id.clone(), scene, Some(style)));
                    }
                    let _ = AppendMenuW(more, MF_POPUP | if s.steady { MF_GRAYED } else { MF_ENABLED }, list.0 as usize, &HSTRING::from(name));
                }
                let _ = AppendMenuW(sub, MF_POPUP, more.0 as usize, &HSTRING::from(f.lang.scenes()));
            }
            if s.changed {
                item(sub, f.lang.default(), false, Choice::Default(s.id.clone()));
            }
            let _ = AppendMenuW(root, MF_POPUP, sub.0 as usize, &HSTRING::from(s.label.replace('&', "&&")));
        }
        if f.on {
            if f.seats.len() > 1 {
                item(root, f.lang.same(), f.same, Choice::Same(!f.same));
            }
            if f.dock
                && let Ok(sub) = CreatePopupMenu()
            {
                for k in Kind::ALL {
                    item(sub, f.lang.look_of(k), false, Choice::Look(k));
                }
                let _ = AppendMenuW(root, MF_POPUP, sub.0 as usize, &HSTRING::from(f.lang.icons()));
            }
            line(root);
            let key = if f.key { "\tCtrl+Alt+Shift+B" } else { "" };
            item(root, &format!("{}{key}", f.lang.pause()), false, Choice::On(false));
            if !f.key {
                let _ = AppendMenuW(root, MF_STRING | MF_GRAYED, 0, &HSTRING::from(f.lang.key_taken()));
            }
        } else {
            item(root, f.lang.dressed(), false, Choice::On(true));
        }
        line(root);
        item(root, f.lang.quit(), false, Choice::Quit);

        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        // without this the menu stays open when the person clicks somewhere else
        let _ = SetForegroundWindow(hwnd);
        let picked = TrackPopupMenu(root, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, at.x, at.y, None, hwnd, None).0 as usize;
        let _ = DestroyMenu(root);
        if picked > 0 && picked <= choices.len() {
            INSIDE.with_borrow(|i| (i.as_ref().unwrap().say)(choices.swap_remove(picked - 1)));
        }
    }
}
