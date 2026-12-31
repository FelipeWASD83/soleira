//! The window of the program, a process of its own: closing it gives all of its memory back, and the bar never waits for it.
//! It writes the same file the program reads, and says when it did.
pub mod canvas;
#[cfg(feature = "photo")]
mod photo;
mod sample;
pub mod ui;
mod view;

use crate::config::Config;
use crate::{app, census, guard, keys, preview, startup, update};
use sample::Row;
use soleira_glass::monitor;
use soleira_shell::{apps, art, glaze, icon, paper};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime};
use update::Now;
use view::{Order, View};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub const QUIT: PCWSTR = w!("Local\\Soleira.Window.Quit");
const ONE: PCWSTR = w!("Local\\Soleira.Window");
const CLASS: PCWSTR = w!("Soleira.Window");
const NEWS: u32 = WM_APP + 1;
const TICK: usize = 1;

pub fn open() {
    guard::launch(&["--window"]);
}

/// What the other threads bring.
enum Came {
    Papers(Vec<Option<paper::Small>>, bool),
    Row(std::boxed::Box<Row>),
    Update(Now),
}
struct Win {
    hwnd: HWND,
    view: View,
    chain: IDXGISwapChain1,
    target: Option<ID2D1Bitmap1>,
    size: [u32; 2],
    dirty: bool,
    last: Instant,
    from: Receiver<Came>,
    to: Sender<Came>,
    /// what the icons of the samples wear
    looks: art::Looks,
    ask: Sender<Vec<RECT>>,
    /// the wallpaper is one that moves, and when it was last seen
    lively: bool,
    seen: Instant,
    file: Option<SystemTime>,
    quit: HANDLE,
}
thread_local! {
    static WIN: RefCell<Option<Win>> = const { RefCell::new(None) };
}

fn with<T>(f: impl FnOnce(&mut Win) -> T) -> Option<T> {
    WIN.with(|w| w.try_borrow_mut().ok().and_then(|mut w| w.as_mut().map(f)))
}
fn stamp() -> Option<SystemTime> {
    std::fs::metadata(Config::folder().join("config.json")).and_then(|m| m.modified()).ok()
}
fn program_is_there() -> bool {
    unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, app::QUIT) }.is_ok_and(|e| {
        let _ = unsafe { CloseHandle(e) };
        true
    })
}

impl Win {
    fn scale(&self) -> f32 {
        unsafe { GetDpiForWindow(self.hwnd) }.max(96) as f32 / 96.0
    }
    fn resize(&mut self) {
        let mut r = RECT::default();
        let _ = unsafe { GetClientRect(self.hwnd, &mut r) };
        let size = [r.right.max(1) as u32, r.bottom.max(1) as u32];
        if size != self.size {
            self.target = None;
            if unsafe { self.chain.ResizeBuffers(0, size[0], size[1], Default::default(), Default::default()) }.is_ok() {
                self.size = size;
            }
            self.dirty = true;
        }
    }
    fn draw(&mut self) -> Result<()> {
        if unsafe { IsIconic(self.hwnd) }.as_bool() {
            self.dirty = false;
            self.view.ui.moving = false;
            return Ok(());
        }
        if self.target.is_none() {
            self.target = Some(self.view.c.target(&self.chain)?);
        }
        let (k, now) = (self.scale(), Instant::now());
        // after a rest the first step is a small one, and not a jump
        let dt = (now - self.last).as_secs_f32().min(1.0 / 30.0);
        self.last = now;
        let i = &self.view.ui.i;
        // what was pressed shows only in the frame after the one that heard it
        self.dirty = i.pressed || i.released || i.right || !i.keys.is_empty() || !i.text.is_empty() || i.wheel != 0.0;
        self.view.frame(self.target.as_ref().unwrap(), k, [self.size[0] as f32 / k, self.size[1] as f32 / k], dt)?;
        // the samples wear the icons that were just picked
        let looks = self.view.config.dock.looks();
        if looks != self.looks {
            self.looks = looks;
            fill(&self.to, self.hwnd, &self.view.config);
        }
        unsafe { self.chain.Present(1, Default::default()) }.ok()
    }
    fn title(&self) {
        let t = self.view.ui.t;
        let set = |a: DWMWINDOWATTRIBUTE, v: u32| {
            let _ = unsafe { DwmSetWindowAttribute(self.hwnd, a, &v as *const _ as _, 4) };
        };
        let of = |c: [f32; 3]| (c[0] * 255.0) as u32 | ((c[1] * 255.0) as u32) << 8 | ((c[2] * 255.0) as u32) << 16;
        set(DWMWA_USE_IMMERSIVE_DARK_MODE, !t.light as u32);
        set(DWMWA_CAPTION_COLOR, of(t.stage));
        set(DWMWA_TEXT_COLOR, of(t.dim));
    }
    fn hang(&mut self) {
        self.seen = Instant::now();
        let _ = self.ask.send(self.view.here.iter().map(|m| m.rect).collect());
    }
    /// The monitors, the theme or the wallpaper may be others.
    fn around(&mut self) {
        self.view.dress();
        self.view.place(monitor::all());
        self.title();
        self.hang();
        self.dirty = true;
    }
    /// Once a second, while somebody can see it.
    fn tick(&mut self) {
        let now = stamp();
        if now != self.file {
            self.file = now;
            self.view.reread();
            self.dirty = true;
        }
        let (there, refused) = (program_is_there(), preview::refused_ones());
        if there != self.view.running || refused != self.view.refused {
            (self.view.running, self.view.refused) = (there, refused);
            self.dirty = true;
        }
        self.dirty |= self.view.counts();
        if self.lively && self.seen.elapsed() > Duration::from_secs(4) && unsafe { GetForegroundWindow() } == self.hwnd {
            self.hang();
        }
    }
    fn news(&mut self) {
        while let Ok(c) = self.from.try_recv() {
            match c {
                Came::Papers(p, lively) => {
                    self.lively = lively;
                    self.view.hang(p);
                }
                Came::Row(r) => self.view.fill(*r),
                Came::Update(n) => self.view.news = n,
            }
            self.dirty = true;
        }
    }
}

/// Things that take time, each in a thread of its own.
fn far(to: &Sender<Came>, hwnd: HWND, f: impl FnOnce(&dyn Fn(Came)) + Send + 'static) {
    let (to, h) = (to.clone(), hwnd.0 as isize);
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        f(&|c| {
            let _ = to.send(c);
            let _ = unsafe { PostMessageW(Some(HWND(h as _)), NEWS, WPARAM(0), LPARAM(0)) };
        });
    });
}
fn fill(to: &Sender<Came>, hwnd: HWND, c: &Config) {
    let c = c.clone();
    far(to, hwnd, move |say| say(Came::Row(std::boxed::Box::new(row(&c)))));
}
/// The icons that are on the bar now, for the samples.
fn row(c: &Config) -> Row {
    let accent = crate::around::look().accent;
    let looks = c.dock.looks();
    let of = |k: art::Kind| census::thing(k, looks.get(k), accent, apps::trash() > 0, looks.glass);
    let mut seen = std::collections::HashSet::new();
    let (mut programs, mut plain) = (vec![], vec![]);
    let mut put = |id: &str, file: Option<&str>, window: Option<isize>| {
        let Some(i) = icon::of(id, file, window) else { return };
        programs.push(if id.eq_ignore_ascii_case(art::EXPLORER) { of(art::Kind::Files).unwrap_or(i.clone()) } else { glaze::dressed(i.clone(), id, file, looks.glass) });
        plain.push(i);
    };
    for w in apps::Census::new().look() {
        if seen.len() < 6 && seen.insert(w.id.clone()) {
            put(&w.id, apps::file_of(apps::process_of(w.hwnd)).as_deref(), Some(w.hwnd));
        }
    }
    if seen.len() < 3 && seen.insert(art::EXPLORER.into()) {
        put(art::EXPLORER, None, None);
    }
    let t = unsafe { GetLocalTime() };
    Row { plain: (Some(census::drawn(false, accent)), plain), start: of(art::Kind::Start), programs, trash: of(art::Kind::Trash), clock: format!("{:02}:{:02}", t.wHour, t.wMinute) }
}

extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let at = || {
        let k = unsafe { GetDpiForWindow(h) }.max(96) as f32 / 96.0;
        [(l.0 & 0xffff) as i16 as f32 / k, (l.0 >> 16 & 0xffff) as i16 as f32 / k]
    };
    let mut frame = false;
    let mut heard = true;
    match m {
        WM_MOUSEMOVE => {
            with(|x| {
                x.view.ui.i.at = Some(at());
                x.dirty = true;
            });
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = unsafe { TrackMouseEvent(&mut t) };
        }
        WM_MOUSELEAVE => {
            with(|x| {
                x.view.ui.i.at = None;
                x.dirty = true;
            });
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN => {
            unsafe {
                match m {
                    WM_LBUTTONDOWN => {
                        SetCapture(h);
                    }
                    WM_LBUTTONUP => {
                        let _ = ReleaseCapture();
                    }
                    _ => {}
                }
            }
            with(|x| {
                let i = &mut x.view.ui.i;
                i.at = Some(at());
                match m {
                    WM_LBUTTONDOWN => (i.down, i.pressed) = (true, true),
                    WM_LBUTTONUP => (i.down, i.released) = (false, true),
                    _ => i.right = true,
                }
            });
            frame = true;
        }
        WM_MOUSEWHEEL => {
            with(|x| {
                x.view.ui.i.wheel += (w.0 >> 16) as i16 as f32 / 120.0;
                x.dirty = true;
            });
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let vk = VIRTUAL_KEY(w.0 as u16);
            // Alt with F4 and Alt with space are of Windows
            if m == WM_SYSKEYDOWN && (vk == VK_F4 || vk == VK_SPACE) && keys::held() & keys::CTRL == 0 {
                return unsafe { DefWindowProcW(h, m, w, l) };
            }
            with(|x| x.view.ui.i.keys.push((vk, keys::held())));
            frame = true;
        }
        WM_CHAR => {
            with(|x| x.view.ui.i.text.extend(char::decode_utf16([w.0 as u16]).filter_map(|c| c.ok())));
            frame = true;
        }
        // the beep of a menu that is not there
        WM_SYSCHAR => {}
        WM_SIZE => {
            with(|x| {
                x.resize();
                let _ = x.draw();
            });
        }
        WM_GETMINMAXINFO => unsafe {
            let k = GetDpiForWindow(h).max(96) as f32 / 96.0;
            (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (960.0 * k) as i32, y: (640.0 * k) as i32 };
        },
        WM_DPICHANGED => unsafe {
            let r = *(l.0 as *const RECT);
            let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        },
        WM_PAINT => {
            let _ = unsafe { ValidateRect(Some(h), None) };
            with(|x| x.dirty = true);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_TIMER => {
            // a dialog of files is open and the loop is waiting for it: here is where the order to close is heard
            if with(|x| unsafe { WaitForSingleObject(x.quit, 0) } == WAIT_OBJECT_0).unwrap_or(false) {
                with(|x| x.view.leave());
                obey();
                std::process::exit(0);
            }
            with(Win::tick);
        }
        NEWS => {
            with(Win::news);
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED => {
            with(Win::around);
            heard = false;
        }
        WM_CLOSE | WM_ENDSESSION => unsafe {
            with(|x| x.view.leave());
            obey();
            PostQuitMessage(0);
        },
        _ => heard = false,
    }
    if frame {
        // each press is a frame of its own, or two of them would be one
        with(|x| if x.draw().is_err() { x.dirty = true });
        obey();
    }
    if heard { LRESULT(0) } else { unsafe { DefWindowProcW(h, m, w, l) } }
}

/// Does what the drawing asked for, with nothing of the window in the hand: a dialog brings messages of its own.
fn obey() {
    let Some((orders, hwnd, to)) = with(|x| (std::mem::take(&mut x.view.out), x.hwnd, x.to.clone())) else { return };
    for o in orders {
        match o {
            Order::Reload => {
                crate::signal(app::RELOAD);
                with(|x| x.file = stamp());
            }
            Order::Launch => {
                guard::launch(&["--closed"]);
            }
            Order::Import => {
                if let Some(p) = dialog(hwnd, None) {
                    let text = std::fs::metadata(&p).ok().filter(|m| m.len() <= crate::mine::BIGGEST).and_then(|_| std::fs::read_to_string(&p).ok());
                    with(|x| x.view.bring(text.as_deref()));
                }
            }
            Order::Export(id) => {
                let Some(Some(m)) = with(|x| x.view.config.my(id).cloned()) else { continue };
                let safe: String = m.name.chars().map(|c| if "\\/:*?\"<>|".contains(c) { ' ' } else { c }).collect();
                if let Some(p) = dialog(hwnd, Some(&safe)) {
                    let done = std::fs::write(&p, m.export()).is_ok();
                    with(|x| {
                        let l = x.view.lang;
                        let text = if done { l.t("Exportado", "Exported") } else { l.t("Não consegui gravar nessa pasta.", "That folder could not be written to.") };
                        x.view.say(text.into(), !done);
                    });
                }
            }
            Order::Startup(on) => {
                let done = startup::set(on);
                with(|x| {
                    x.view.startup = startup::is_on();
                    if done.is_err() {
                        let l = x.view.lang;
                        x.view.say(l.t("O Windows não deixou mudar isso.", "Windows did not allow that change.").into(), true);
                    }
                });
            }
            Order::LookForUpdate => {
                with(|x| x.view.news = Now::Looking);
                far(&to, hwnd, |say| say(Came::Update(match update::look() {
                    Ok(Some(r)) => Now::There(r),
                    Ok(None) => Now::Latest,
                    Err(e) => Now::Trouble(e),
                })));
            }
            Order::Download(r) => {
                with(|x| x.view.news = Now::Coming(r.clone(), 0.0));
                far(&to, hwnd, move |say| {
                    let done = update::download(&r, &|k| say(Came::Update(Now::Coming(r.clone(), k))), &AtomicBool::new(false));
                    say(Came::Update(done.map_or_else(Now::Trouble, Now::Here)));
                });
            }
            Order::Show(p) => update::show(&p),
            Order::Page => update::page(),
        }
        with(|x| x.dirty = true);
    }
}

/// Asks for a file: to save with a name, or to open.
fn dialog(hwnd: HWND, save: Option<&str>) -> Option<PathBuf> {
    unsafe {
        let d: IFileDialog = if save.is_some() { CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL) } else { CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL) }.ok()?;
        let _ = d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Soleira"), pszSpec: w!("*.soleira") }]);
        let _ = d.SetDefaultExtension(w!("soleira"));
        if let Some(name) = save {
            let _ = d.SetFileName(&HSTRING::from(name));
        }
        d.Show(Some(hwnd)).ok()?;
        let path = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let out = path.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(path.0 as _));
        out
    }
}

pub fn run(args: &[String]) {
    #[cfg(feature = "photo")]
    if let Some(folder) = args.first() {
        return photo::run(folder);
    }
    let _ = args;
    if let Err(e) = live() {
        crate::log(&format!("window: {e}"));
    }
}

fn live() -> Result<()> {
    unsafe {
        let _one = CreateMutexW(None, true, ONE)?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(h) = FindWindowW(CLASS, None) {
                if IsIconic(h).as_bool() {
                    let _ = ShowWindow(h, SW_RESTORE);
                }
                let _ = SetForegroundWindow(h);
            }
            return Ok(());
        }
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let quit = CreateEventW(None, false, false, QUIT)?;
        let me = GetModuleHandleW(None)?;
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc),
            hInstance: me.into(),
            hIcon: LoadIconW(Some(me.into()), PCWSTR(1 as _)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        });
        // on the monitor of the pointer, in the middle of what the bar leaves free
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let here = monitor::all();
        let m = here.iter().find(|m| m.rect.left <= p.x && p.x < m.rect.right && m.rect.top <= p.y && p.y < m.rect.bottom).or(here.first()).cloned().ok_or_else(|| soleira_glass::gpu::fail("no monitor"))?;
        let (w, h) = (((1220.0 * m.scale) as i32).min(m.work.right - m.work.left - 20), ((860.0 * m.scale) as i32).min(m.work.bottom - m.work.top - 20));
        let (x, y) = ((m.work.left + m.work.right - w) / 2, (m.work.top + m.work.bottom - h) / 2);
        let hwnd = CreateWindowExW(Default::default(), CLASS, w!("Soleira"), WS_OVERLAPPEDWINDOW, x, y, w, h, None, None, Some(me.into()), None)?;

        let mut view = View::new(Config::load())?;
        view.dress();
        view.place(here);
        view.running = program_is_there();
        view.near = keys::neighbours(&PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()));
        view.refused = preview::refused_ones();
        view.startup = startup::is_on();
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r)?;
        let chain = view.c.chain(hwnd, r.right as u32, r.bottom as u32)?;
        let _ = soleira_glass::gpu::factory()?.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER);
        let (to, from) = channel();
        // one thread for the wallpaper: two questions that wait become one
        let (ask, asked) = channel::<Vec<RECT>>();
        far(&to, hwnd, move |say| {
            while let Ok(mut places) = asked.recv() {
                while let Ok(p) = asked.try_recv() {
                    places = p;
                }
                let (papers, lively) = paper::pictures(&places, 440);
                say(Came::Papers(papers, lively));
            }
        });
        let looks = view.config.dock.looks();
        fill(&to, hwnd, &view.config);
        if view.config.updates {
            far(&to, hwnd, |say| if let Some(r) = update::look_quietly() { say(Came::Update(Now::There(r))) });
        }
        let win = Win { hwnd, view, chain, target: None, size: [r.right as u32, r.bottom as u32], dirty: true, last: Instant::now(), from, to, ask, looks, lively: false, seen: Instant::now(), file: stamp(), quit };
        WIN.with(|x| *x.borrow_mut() = Some(win));
        with(|x| {
            x.title();
            x.hang();
            let _ = x.draw();
        });
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(hwnd);
        SetTimer(Some(hwnd), TICK, 1000, None);
        let mut msg = MSG::default();
        'all: loop {
            let still = with(|x| !x.dirty && !x.view.ui.moving).unwrap_or(true);
            if still {
                let who = MsgWaitForMultipleObjects(Some(&[quit]), false, INFINITE, QS_ALLINPUT);
                if who == WAIT_OBJECT_0 {
                    with(|x| x.view.leave());
                    obey();
                    break;
                }
            } else if WaitForSingleObject(quit, 0) == WAIT_OBJECT_0 {
                with(|x| x.view.leave());
                obey();
                break;
            }
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break 'all;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let bad = with(|x| (x.dirty || x.view.ui.moving) && x.draw().is_err()).unwrap_or(false);
            obey();
            if bad {
                // the card was taken away: a new window is quicker to trust than half of an old one
                crate::log("the window lost its card");
                with(|x| x.view.leave());
                let _ = CloseHandle(_one);
                open();
                break;
            }
        }
        WIN.with(|x| x.borrow_mut().take());
        let _ = DestroyWindow(hwnd);
        Ok(())
    }
}
