//! The Start menu of Soleira: a process of its own, that waits hidden and opens at once when the dock calls. If it falls, the
//! dock is still there, and if the dock ends it ends too.
mod book;
mod find;
mod glaze;
#[cfg(feature = "photo")]
mod photo;
mod view;

use crate::config::{Config, Pin};
use crate::pane::{Pane, Picture};
use crate::style::{Adjust, Levels, MOST, Room, Style, plan};
use crate::window::canvas::Canvas;
use crate::words::Lang;
use crate::{app, around};
use book::{Ask, Came};
use soleira_glass::monitor;
use soleira_glass::spring::Spring;
use soleira_shell::bars::Side;
use soleira_shell::{apps, programs};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use view::{Do, Power, SIZE, View};
use windows::Foundation::Numerics::{Vector2, Vector3};
use windows::UI::Composition::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::ValidateRect;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::Threading::*;
use windows::Win32::System::WinRT::Composition::ICompositorInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

const CLASS: PCWSTR = w!("Soleira.Menu");
const NEWS: u32 = WM_APP + 1;
const SHUT: u32 = WM_APP + 2;
/// one for each side of the monitor
const CALL: u32 = WM_APP + 8;
/// room around the panel, for its shadow
const HALO: f32 = 40.0;
/// between the dock and the panel
const AWAY: f32 = 10.0;
const ROUND: f32 = 26.0;

// ------------------------------------------------------------------------------------------- for the program of the dock

fn window() -> Option<HWND> {
    unsafe { FindWindowW(CLASS, None) }.ok()
}
/// Opens it over a point, that is the middle of the inner side of the dock, or closes it. False when it is not there.
pub fn call(monitor: isize, side: Side, x: i32, y: i32) -> bool {
    let Some(h) = window() else { return false };
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut pid));
        // who was just clicked may let another take the keyboard
        let _ = AllowSetForegroundWindow(pid);
        let at = (x as u16 as u32 | (y as u16 as u32) << 16) as i32;
        PostMessageW(Some(h), CALL + side as u32, WPARAM(monitor as usize), LPARAM(at as isize)).is_ok()
    }
}
pub fn shut() {
    if let Some(h) = window().filter(|h| unsafe { IsWindowVisible(*h) }.as_bool()) {
        let _ = unsafe { PostMessageW(Some(h), SHUT, WPARAM(0), LPARAM(0)) };
    }
}
pub fn shown() -> bool {
    window().is_some_and(|h| unsafe { IsWindowVisible(h) }.as_bool())
}

// --------------------------------------------------------------------------------------------------- the process itself

struct Menu {
    hwnd: HWND,
    comp: Compositor,
    view: View,
    pane: Option<Pane>,
    /// the frames, and how tall they are in pixels
    chain: Option<(IDXGISwapChain1, u32)>,
    target: Option<ID2D1Bitmap1>,
    sheet: Option<(SpriteVisual, RectangleClip)>,
    k: f32,
    light: bool,
    side: Side,
    /// the panel, in pixels of the screen
    at: RECT,
    /// and the part of it that takes the mouse
    felt: RECT,
    levels: Levels,
    grow: Spring,
    seen: Spring,
    /// how tall it is now, in units
    tall: Spring,
    /// when the programs were last read
    read: Option<Instant>,
    open: bool,
    dirty: bool,
    last: Instant,
    ask: Sender<Ask>,
    from: Receiver<Came>,
    glass: glaze::Glaze,
    /// where the panel is drawn now, in pixels of its pane
    edge: [f32; 4],
}
thread_local! {
    static MENU: RefCell<Option<Menu>> = const { RefCell::new(None) };
}
fn with<T>(f: impl FnOnce(&mut Menu) -> T) -> Option<T> {
    MENU.with(|m| m.try_borrow_mut().ok().and_then(|mut m| m.as_mut().map(f)))
}

impl Menu {
    fn alive(&self) -> bool {
        self.open || self.seen.x > 0.0
    }
    /// Makes what the monitor, the scale and the theme ask for. Most times it is all there already.
    fn ready(&mut self, m: &monitor::Monitor, side: Side, x: i32, y: i32) -> Result<()> {
        let look = around::look();
        let k = m.scale;
        let halo = (HALO * k).round() as i32;
        let away = (AWAY * k).round() as i32;
        let r = m.rect;
        let (w, h) = (((SIZE[0] * k) as i32).min(r.right - r.left - 2 * away), ((SIZE[1] * k) as i32).min(if side.upright() { r.bottom - r.top } else if side == Side::Top { r.bottom - y } else { y - r.top } - 2 * away));
        let along = |c: i32, n: i32, lo: i32, hi: i32| (c - n / 2).min(hi - n - away).max(lo + away);
        let (left, top) = match side {
            Side::Bottom => (along(x, w, r.left, r.right), y - away - h),
            Side::Top => (along(x, w, r.left, r.right), y + away),
            Side::Left => (x + away, along(y, h, r.top, r.bottom)),
            Side::Right => (x - away - w, along(y, h, r.top, r.bottom)),
        };
        self.at = RECT { left, top, right: left + w, bottom: top + h };
        self.side = side;
        let area = RECT { left: left - halo, top: top - halo, right: left + w + halo, bottom: top + h + halo };
        self.view.dress(look.light, (view::ICON * k).round() as u32, around::calm());
        if k == self.k && look.light == self.light && self.pane.as_mut().is_some_and(|p| p.slide(area)) {
            return Ok(());
        }
        (self.k, self.light, self.read) = (k, look.light, None);
        (self.pane, self.sheet, self.target, self.chain) = (None, None, None, None);
        self.glass.forget();
        let pane = Pane::new(&self.comp, area, k, look.light, false, 1)?;
        crate::log(&format!("menu: {w}x{h} at {left},{top}, scale {k}, drawn by {}", self.view.c.gpu.name));
        let chain = Canvas::loose_chain(&self.view.c.gpu, w as u32, h as u32)?;
        self.target = Some(self.view.c.clear_target(&chain)?);
        let surface = unsafe { self.comp.cast::<ICompositorInterop>()?.CreateCompositionSurfaceForSwapChain(&chain)? };
        let brush = self.comp.CreateSurfaceBrushWithSurface(&surface)?;
        brush.SetStretch(CompositionStretch::None)?;
        let stage = self.comp.CreateContainerVisual()?;
        let size = pane.size();
        stage.SetSize(Vector2 { x: size.Width as f32, y: size.Height as f32 })?;
        let clip = self.comp.CreateRectangleClip()?;
        stage.SetClip(&clip)?;
        let sheet = self.comp.CreateSpriteVisual()?;
        sheet.SetSize(Vector2 { x: w as f32, y: h as f32 })?;
        sheet.SetBrush(&brush)?;
        stage.Children()?.InsertAtTop(&sheet)?;
        pane.over.Children()?.InsertAtTop(&stage)?;
        let room = Room { bar: [0.0, 0.0, 400.0, 48.0], side: Side::Bottom, programs: vec![], tray: None, dock: None, shift: 0.0, deep: 34.0 };
        // a little more body than the bar has: here there is much to read
        let body = if look.light { [0.96, 0.965, 0.975] } else { [0.10, 0.105, 0.12] };
        let levels = plan(Style::FloatingFrosted, &Adjust::default(), &look, &room).levels;
        self.levels = Levels { from: body, to: body, tint: levels.tint.max(0.34), ..levels };
        (self.pane, self.chain, self.sheet) = (Some(pane), Some((chain, h as u32)), Some((sheet, clip)));
        Ok(())
    }
    fn look(&mut self) {
        // reading them all is not free, and they do not change by the second
        if self.read.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) {
            return;
        }
        self.read = Some(Instant::now());
        let _ = self.ask.send(Ask::Look { side: (view::ICON * self.k).round() as u32, light: self.light, pins: self.view.kept.pins.is_none() });
    }
    fn call(&mut self, handle: isize, side: Side, x: i32, y: i32) {
        if self.open {
            return self.shut();
        }
        let from = Instant::now();
        let here = monitor::all();
        let Some(m) = here.iter().find(|m| m.handle.0 as isize == handle).or(here.first()) else { return };
        let config = Config::load();
        self.view.lang = Lang::of(&config.lang);
        let glass = glassy(config, m, &here);
        if let Err(e) = self.ready(m, side, x, y) {
            crate::log(&format!("menu: {e}"));
            (self.pane, self.sheet, self.target, self.chain) = (None, None, None, None);
            return;
        }
        self.view.fresh();
        self.open = true;
        self.dirty = true;
        self.last = Instant::now();
        (self.grow.to, self.seen.to) = (1.0, 1.0);
        self.seen.pace(0.17);
        // the first frame is there before the window is
        let _ = self.draw();
        if let Some(p) = &self.pane {
            p.raise();
        }
        let a = self.at;
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
        }
        if let Some(p) = self.pane.as_ref().filter(|_| glass && !soleira_shell::bars::secret_near(&a)) {
            self.glass.open(m, p);
        }
        self.look();
        crate::log(&format!("menu: open in {} ms at {},{} of {}x{}", from.elapsed().as_millis(), a.left, a.top, a.right - a.left, a.bottom - a.top));
    }
    fn shut(&mut self) {
        if self.open {
            self.open = false;
            (self.grow.to, self.seen.to) = (0.0, 0.0);
            self.seen.pace(0.12);
            self.last = Instant::now();
            crate::log("menu: closed");
        }
    }
    fn draw(&mut self) -> Result<()> {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(1.0 / 30.0);
        self.last = now;
        let i = &self.view.ui.i;
        // what was just written shows in the next frame
        self.dirty = i.pressed || i.released || i.right || !i.keys.is_empty() || !i.text.is_empty() || i.wheel != 0.0;
        let most = self.chain.as_ref().map_or(SIZE[1], |c| c.1 as f32 / self.k);
        self.tall.to = self.view.tall().min(most);
        if self.grow.x == 0.0 {
            self.tall.jump(self.tall.to);
        }
        for s in [&mut self.grow, &mut self.seen, &mut self.tall, &mut self.glass.much] {
            if self.view.ui.calm {
                s.jump(s.to);
            }
            s.step(dt, false);
        }
        self.paint()?;
        self.fit();
        if let (Some((chain, high)), Some(t)) = (&self.chain, &self.target) {
            let h = *high as f32 / self.k;
            let w = (self.at.right - self.at.left) as f32 / self.k;
            self.view.frame(t, self.k, [w, self.tall.x.min(h)], self.down(), dt)?;
            unsafe { chain.Present(1, DXGI_PRESENT(0)) }.ok()?;
        }
        if !self.open && self.seen.resting() {
            self.hide();
        }
        Ok(())
    }
    /// Where the panel begins in its picture: it changes its height on the side that is away from the dock.
    fn down(&self) -> f32 {
        let most = self.chain.as_ref().map_or(SIZE[1], |c| c.1 as f32 / self.k);
        let left = (most - self.tall.x).max(0.0);
        match self.side {
            Side::Bottom => left,
            Side::Top => 0.0,
            _ => left / 2.0,
        }
    }
    /// The window that takes the mouse is where the panel is, and beside it the click is of whatever is there.
    fn fit(&mut self) {
        let top = self.at.top + (self.down() * self.k).round() as i32;
        let now = RECT { top, bottom: (top + (self.tall.to * self.k).round() as i32).min(self.at.bottom), ..self.at };
        if now != self.felt {
            self.felt = now;
            let _ = unsafe { SetWindowPos(self.hwnd, None, now.left, now.top, now.right - now.left, now.bottom - now.top, SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOREDRAW) };
        }
    }
    fn busy(&self) -> bool {
        self.alive() && (self.dirty || self.view.ui.moving || [&self.grow, &self.seen, &self.tall, &self.glass.much].iter().any(|s| !s.resting()))
    }
    fn hide(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), 1);
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            if let Some(p) = &self.pane {
                p.hide();
            }
            self.grow.jump(0.0);
            self.glass.close();
            // hidden it needs nearly nothing: what it had goes back to Windows until the next time
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }
    /// It grows out of the dock, with its foot always in the same place.
    fn paint(&mut self) -> Result<()> {
        let down = self.down();
        let (Some(pane), Some((sheet, clip))) = (&mut self.pane, &self.sheet) else { return Ok(()) };
        let (g, much) = (self.grow.x, self.seen.x.clamp(0.0, 1.0));
        let a = pane.area;
        let mut full = [self.at.left - a.left, self.at.top - a.top, self.at.right - a.left, self.at.bottom - a.top].map(|v| v as f32);
        let corner = [full[0], full[1]];
        full[1] += down * self.k;
        full[3] = full[1] + self.tall.x * self.k;
        let size = [full[2] - full[0], full[3] - full[1]];
        let (across, deep) = (0.90 + 0.10 * g, 0.78 + 0.22 * g);
        let part = if self.side.upright() { [size[0] * deep, size[1] * across] } else { [size[0] * across, size[1] * deep] };
        let mid = [(full[0] + full[2]) / 2.0, (full[1] + full[3]) / 2.0];
        let mut e = [mid[0] - part[0] / 2.0, mid[1] - part[1] / 2.0, mid[0] + part[0] / 2.0, mid[1] + part[1] / 2.0];
        match self.side {
            Side::Bottom => (e[1], e[3]) = (full[3] - part[1], full[3]),
            Side::Top => (e[1], e[3]) = (full[1], full[1] + part[1]),
            Side::Left => (e[0], e[2]) = (full[0], full[0] + part[0]),
            Side::Right => (e[0], e[2]) = (full[2] - part[0], full[2]),
        }
        if self.grow.resting() {
            e = e.map(f32::round);
        }
        let glass = self.glass.much.x.clamp(0.0, 1.0);
        // under the whole glass there is nothing: when they leave together, two half layers would be darker than one
        let l = &if self.glass.whole() { Levels { frost: 0.0, veil: 0.0, tint: 0.0, line: 0.0, shadow: 0.0, ..self.levels } } else { self.levels };
        let levels = Levels { frost: l.frost * much, veil: l.veil * much, tint: l.tint * much, line: l.line * much, shadow: l.shadow * much, ..*l };
        let (mut pieces, mut free) = ([None; MOST], [0.0; MOST]);
        (pieces[0], free[0]) = (Some(e), 1.0);
        pane.paint(&Picture { pieces, free, radius: [ROUND * self.k; MOST], levels, glass: glass * much, hollow: 0.0, halo: 1.0, plate: ([0.0; 4], 0.0, 0.0), ends: [0.0, pane.size().Width as f32] })?;
        if e != self.edge {
            self.edge = e;
            self.glass.moved();
        }
        self.glass.draw(pane, e, ROUND * self.k, self.k, &self.levels, self.light);
        clip.SetLeft(e[0])?;
        clip.SetTop(e[1])?;
        clip.SetRight(e[2])?;
        clip.SetBottom(e[3])?;
        let r = Vector2 { x: ROUND * self.k, y: ROUND * self.k };
        clip.SetTopLeftRadius(r)?;
        clip.SetTopRightRadius(r)?;
        clip.SetBottomLeftRadius(r)?;
        clip.SetBottomRightRadius(r)?;
        // what is written comes a little from where the dock is
        let slip = 22.0 * self.k * (1.0 - g);
        let way = match self.side {
            Side::Bottom => [0.0, slip],
            Side::Top => [0.0, -slip],
            Side::Left => [-slip, 0.0],
            Side::Right => [slip, 0.0],
        };
        let mut at = [corner[0] + way[0], corner[1] + way[1]];
        if self.grow.resting() {
            at = at.map(f32::round);
        }
        sheet.SetOffset(Vector3 { x: at[0], y: at[1], z: 0.0 })?;
        sheet.SetOpacity(much * much)
    }
    fn at_of(&self, l: LPARAM) -> [f32; 2] {
        [(l.0 & 0xffff) as i16 as f32 / self.k, (l.0 >> 16 & 0xffff) as i16 as f32 / self.k]
    }
    /// What is behind changed and the menu did not.
    fn glance(&mut self) {
        if let Some(p) = self.pane.as_ref().filter(|_| self.alive()) {
            self.glass.draw(p, self.edge, ROUND * self.k, self.k, &self.levels, self.light);
        }
    }
    fn news(&mut self) {
        self.glass.news(self.pane.as_ref());
        while let Ok(c) = self.from.try_recv() {
            match c {
                Came::Programs(l) => self.view.programs = l,
                Came::Pins(p) => {
                    self.view.kept.pins = Some(p);
                    self.view.kept.save();
                }
                Came::Picture(of, side, bits) => self.view.picture(of, side, &bits),
                Came::Recents(r) => self.view.recents = Some(r),
                Came::Person(n) => self.view.person = n,
            }
            self.dirty = true;
        }
    }
}

/// Ours is of glass where the dock is, unless the person or Windows does not want to see through things.
fn glassy(mut c: Config, m: &monitor::Monitor, here: &[monitor::Monitor]) -> bool {
    c.start.glass && c.look_of(m, here).style.glass() && !around::look().solid
}

/// The person went to another window. It may be said in the middle of a drawing, and so it is only written down.
static LEFT: AtomicBool = AtomicBool::new(false);

/// The keyboard is ours only if Windows agrees, and it does not always when it was a key that called.
fn front(h: HWND) {
    unsafe {
        if !SetForegroundWindow(h).as_bool() || GetForegroundWindow() != h {
            let (me, other) = (GetCurrentThreadId(), GetWindowThreadProcessId(GetForegroundWindow(), None));
            let tied = other != 0 && other != me && AttachThreadInput(me, other, true).as_bool();
            let _ = BringWindowToTop(h);
            // whoever pressed the last key may come to the front, and this one is of nobody
            let one = |up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(crate::win_key::NOBODY), dwFlags: up, ..Default::default() } } };
            SendInput(&[one(Default::default()), one(KEYEVENTF_KEYUP)], size_of::<INPUT>() as i32);
            let _ = SetForegroundWindow(h);
            if tied {
                let _ = AttachThreadInput(me, other, false);
            }
            crate::log(&format!("menu: asked twice for the keyboard: {}", GetForegroundWindow() == h));
        }
        let _ = SetFocus(Some(h));
    }
}

/// Does what was asked for, away from the drawing: a program may take its time to answer.
fn obey() {
    let Some(orders) = with(|m| std::mem::take(&mut m.view.out)) else { return };
    for o in orders {
        crate::log(&format!("menu: {o:?}"));
        if o == Do::Recents {
            with(|m| m.ask.send(Ask::Recents).is_ok());
            continue;
        }
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
            let done = match o {
                Do::Program { id, admin: true } => programs::as_administrator(&id),
                Do::Program { id, .. } => apps::launch(&id, None),
                Do::Open(what, with) => apps::start(&what, &with, None),
                Do::Where(id) => apps::target(&id, None).is_some_and(|t| apps::start("explorer.exe", &format!("/select,\"{t}\""), None)),
                Do::Dock(id) => {
                    let mut c = Config::load();
                    let file = apps::target(&id, None);
                    let pins = c.dock.pins.get_or_insert_default();
                    if !pins.iter().any(|p| p.id == id) {
                        pins.push(Pin { id, file });
                        c.save();
                        crate::signal(app::RELOAD);
                    }
                    true
                }
                Do::Power(p) => power(p),
                Do::Recents | Do::Close => true,
            };
            if !done {
                crate::log("menu: that did not open");
            }
        });
        with(Menu::shut);
    }
}
fn power(p: Power) -> bool {
    use std::os::windows::process::CommandExt;
    // the same program of Windows that turns it off by the command line: it lets the others save first
    let run = |a: &[&str]| std::process::Command::new("shutdown.exe").args(a).creation_flags(0x0800_0000).spawn().is_ok();
    match p {
        Power::Lock => unsafe { LockWorkStation() }.is_ok(),
        Power::Sleep => unsafe { SetSuspendState(0, 0, 0) != 0 },
        Power::Leave => run(&["/l"]),
        Power::Restart => run(&["/r", "/t", "0"]),
        Power::Off => run(&["/s", "/hybrid", "/t", "0"]),
    }
}

extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let at = || {
        with(|x| x.at_of(l)).unwrap_or_default()
    };
    let mut frame = false;
    match m {
        _ if (CALL..CALL + 4).contains(&m) => {
            let side = [Side::Bottom, Side::Top, Side::Left, Side::Right].into_iter().find(|s| CALL + *s as u32 == m).unwrap_or_default();
            let open = with(|x| {
                x.call(w.0 as isize, side, (l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32);
                x.open
            });
            if open == Some(true) {
                front(h);
                LEFT.store(false, Ordering::Relaxed);
                unsafe { SetTimer(Some(h), 1, 1500, None) };
            }
        }
        SHUT => {
            with(Menu::shut);
        }
        NEWS => {
            with(Menu::news);
        }
        // somewhere else is where the person is now
        WM_ACTIVATE => LEFT.store(w.0 & 0xffff == WA_INACTIVE as usize, Ordering::Relaxed),
        // without the keyboard nobody tells that the person left: then it is asked
        WM_TIMER => {
            let mut p = POINT::default();
            let _ = unsafe { GetCursorPos(&mut p) };
            let over = with(|x| (x.felt.left..x.felt.right).contains(&p.x) && (x.felt.top..x.felt.bottom).contains(&p.y)).unwrap_or(true);
            if !over && unsafe { GetForegroundWindow() } != h {
                LEFT.store(true, Ordering::Relaxed);
            }
        }
        WM_MOUSEMOVE => {
            with(|x| {
                x.view.ui.i.at = Some(x.at_of(l));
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
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP => {
            if m == WM_LBUTTONDOWN {
                unsafe { SetCapture(h) };
            } else {
                let _ = unsafe { ReleaseCapture() };
            }
            let p = at();
            with(|x| {
                let i = &mut x.view.ui.i;
                i.at = Some(p);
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
        WM_KEYDOWN => {
            with(|x| x.view.ui.i.keys.push((VIRTUAL_KEY(w.0 as u16), crate::keys::held())));
            frame = true;
        }
        WM_CHAR => {
            with(|x| x.view.ui.i.text.extend(char::decode_utf16([w.0 as u16]).filter_map(|c| c.ok())));
            frame = true;
        }
        WM_SYSCHAR => {}
        WM_PAINT => {
            let _ = unsafe { ValidateRect(Some(h), None) };
        }
        WM_ERASEBKGND => return LRESULT(1),
        // closing it only puts it away
        WM_CLOSE => {
            with(Menu::shut);
        }
        WM_SETTINGCHANGE | WM_DISPLAYCHANGE => {
            with(|x| if !x.alive() { x.k = 0.0 });
            return unsafe { DefWindowProcW(h, m, w, l) };
        }
        WM_ENDSESSION => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    }
    if frame {
        with(|x| if x.open && x.draw().is_err() { x.dirty = true });
        obey();
    }
    LRESULT(0)
}

pub fn run(args: &[String]) {
    #[cfg(feature = "photo")]
    if let Some(folder) = args.get(1) {
        return photo::run(folder);
    }
    if let Err(e) = live(args.first().and_then(|a| a.parse().ok()).unwrap_or(0)) {
        crate::log(&format!("menu: {e}"));
    }
}

fn live(boss: u32) -> Result<()> {
    unsafe {
        let boss = OpenProcess(PROCESS_SYNCHRONIZE, false, boss)?;
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE })?;
        let me: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: me, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: CLASS, ..Default::default() });
        let lang = Lang::of(&Config::load().lang);
        let title = HSTRING::from(lang.t("Menu Iniciar da Soleira", "Soleira Start menu"));
        let hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, CLASS, &title, WS_POPUP, 0, 0, 8, 8, None, None, Some(me), None)?;
        let (ask, asked) = channel();
        let (to, from) = channel();
        let h = hwnd.0 as isize;
        std::thread::spawn(move || {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
            book::read(asked, |c| {
                let _ = to.send(c);
                let _ = PostMessageW(Some(HWND(h as _)), NEWS, WPARAM(0), LPARAM(0));
            });
        });
        let mut menu = Menu {
            hwnd,
            comp: Compositor::new()?,
            view: View::new(lang)?,
            pane: None,
            chain: None,
            target: None,
            sheet: None,
            k: 0.0,
            light: false,
            side: Side::Bottom,
            at: RECT::default(),
            felt: RECT::default(),
            levels: Levels::default(),
            grow: Spring::new(0.0, 0.34, 0.80).eps(0.0008),
            seen: Spring::new(0.0, 0.17, 1.0).eps(0.004),
            tall: Spring::new(SIZE[1], 0.30, 0.92).eps(0.05),
            read: None,
            open: false,
            dirty: false,
            last: Instant::now(),
            ask,
            from,
            glass: glaze::Glaze::new(hwnd),
            edge: [0.0; 4],
        };
        // everything is made before anybody asks, on the main monitor: the first time is as quick as the others
        let here = monitor::all();
        if let Some(m) = here.iter().find(|m| m.main) {
            if glassy(Config::load(), m, &here) {
                menu.glass.prepare(m);
            }
            menu.ready(m, Side::Bottom, (m.rect.left + m.rect.right) / 2, m.rect.bottom - (90.0 * m.scale) as i32)?;
        }
        menu.look();
        let _ = menu.draw();
        MENU.with(|x| *x.borrow_mut() = Some(menu));
        crate::log("menu: waiting");
        let mut msg = MSG::default();
        'all: loop {
            let busy = with(|x| x.busy()).unwrap_or(false);
            if WaitForSingleObject(boss, 0) == WAIT_OBJECT_0 {
                break;
            }
            if !busy {
                let (bells, doubt) = with(|x| (x.glass.bells(), x.glass.doubt_in())).unwrap_or_default();
                let all: Vec<HANDLE> = [boss].into_iter().chain(bells).collect();
                let woke = MsgWaitForMultipleObjects(Some(&all), false, doubt.map_or(INFINITE, |d| d.as_millis() as u32 + 1), QS_ALLINPUT).0 as usize;
                with(|x| {
                    // the wait takes the ring away
                    if let Some(b) = all.get(woke) {
                        x.glass.rang(*b);
                    }
                    x.glance();
                });
                with(|x| x.last = x.last.max(Instant::now() - Duration::from_millis(8)));
            }
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break 'all;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if LEFT.swap(false, Ordering::Relaxed) {
                with(Menu::shut);
            }
            let lost = with(|x| x.busy() && x.draw().is_err()).unwrap_or(false);
            obey();
            if lost {
                // the card was taken away: the dock opens another one when it is needed
                crate::log("menu: lost its card");
                break;
            }
        }
        MENU.with(|x| x.borrow_mut().take());
        let _ = DestroyWindow(hwnd);
        Ok(())
    }
}
