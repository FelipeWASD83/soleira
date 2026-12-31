//! What the docks of all monitors share: which programs are on them and in which order, what was asked of the bars of
//! Windows, and what the hand of the person does on each one.
use crate::app::{App, Later};
use crate::census::{self, Ask, Found, Roster};
use crate::config::Pin;
use crate::dock::{Shelf, Shop, Tiles, Told, What};
use crate::ears::{Event, Mouth};
use crate::hand::{self, Button, Hand, Touch};
use crate::ink::{Ink, Tile, margin};
use crate::log;
use crate::pane::Pane;
use crate::scene::Scene;
use crate::sheet::{Act, Sheet, Show};
use crate::under::Under;
use crate::works::{Job, Works};
use soleira_shell::art::{EXPLORER, Kind};
use soleira_shell::jump::Jump;
use soleira_shell::{apps, bars, jump};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use windows::Foundation::Numerics::{Vector2, Vector3};
use windows::Foundation::TimeSpan;
use windows::UI::Composition::{Compositor, SpriteVisual};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// how far the pointer goes, in units, before a click becomes a drag
const SLACK: f32 = 6.0;
/// resting this long on a program shows its windows; the name comes sooner
const PEEK: u64 = 420;
const TIP: u64 = 90;
/// time to cross from the dock to what it showed
const GRACE: u64 = 260;
/// a dock that is away comes when the pointer touches the edge, or passes slowly by the strip next to it, this wide in units
const STRIP: f32 = 12.0;
const KNOCK: Duration = Duration::from_millis(110);
/// how often it is asked where the pointer is: far from there, and near
const FAR: u64 = 120;
const NEAR: u64 = 30;
/// and this long after the last use of it, it goes again
const STAY: Duration = Duration::from_millis(480);
/// who called it from the edge may still have a way to go to it
const WAY: Duration = Duration::from_millis(900);
/// The menu of ours has this long to show itself.
const CALLED: Duration = Duration::from_millis(500);
/// files held this long over a program that is open bring it to the front
const SPRING: u64 = 800;

/// The icon that is held, in a window that goes with the pointer.
struct Float {
    pane: Pane,
    picture: SpriteVisual,
    by: [f32; 2],
    side: i32,
}
impl Float {
    fn new(comp: &Compositor, tile: &Tile, ratio: f32, side: f32, by: [f32; 2], light: bool) -> Result<Float> {
        let whole = (side * ratio).round() as i32;
        let pane = Pane::new(comp, RECT { left: 0, top: 0, right: whole, bottom: whole }, 1.0, light, false, 0)?;
        let picture = comp.CreateSpriteVisual()?;
        picture.SetBrush(&tile.brush)?;
        picture.SetSize(Vector2 { x: whole as f32, y: whole as f32 })?;
        picture.SetCenterPoint(Vector3 { x: whole as f32 / 2.0, y: whole as f32 / 2.0, z: 0.0 })?;
        pane.over.Children()?.InsertAtTop(&picture)?;
        Ok(Float { pane, picture, by, side: whole })
    }
    fn go(&mut self, x: i32, y: i32) {
        let (l, t) = ((x as f32 + self.by[0]).round() as i32 - self.side / 2, (y as f32 + self.by[1]).round() as i32 - self.side / 2);
        self.pane.slide(RECT { left: l, top: t, right: l + self.side, bottom: t + self.side });
    }
    /// It was let go outside: gets small and is no more.
    fn vanish(&self, comp: &Compositor) -> Result<()> {
        let time = TimeSpan { duration: 1_800_000 };
        let fade = comp.CreateScalarKeyFrameAnimation()?;
        fade.InsertKeyFrame(1.0, 0.0)?;
        fade.SetDuration(time)?;
        self.picture.StartAnimation(h!("Opacity"), &fade)?;
        let less = comp.CreateVector3KeyFrameAnimation()?;
        less.InsertKeyFrame(1.0, Vector3 { x: 0.55, y: 0.55, z: 1.0 })?;
        less.SetDuration(time)?;
        self.picture.StartAnimation(h!("Scale"), &less)
    }
}

/// Where the pointer is and what it is doing.
#[derive(Default)]
struct Finger {
    /// the bar whose dock it is on
    on: Option<isize>,
    over: Option<What>,
    down: Option<(Button, What, i32, i32)>,
    /// the empty part of the dock was pressed
    blank: Option<Button>,
    /// files are held, not the pointer alone
    files: bool,
}

pub struct Desk {
    pub shop: Shop,
    ask: Sender<Ask>,
    pub works: Works,
    /// programs on the docks, in order
    pub row: Vec<String>,
    programs: HashMap<String, Found>,
    counts: HashMap<String, u32>,
    /// windows that asked to be looked at
    calls: HashSet<isize>,
    pub front: isize,
    /// what was asked to stay of each bar, and whether Windows did it
    kept: HashMap<isize, (Vec<RECT>, Option<bool>)>,
    /// windows that hold the room over each bar; they live as long as the program
    owners: HashMap<isize, Hand>,
    reserved: HashMap<isize, (RECT, i32)>,
    /// monitors where windows may go under the bar: which, the side, and where the bar is at home
    open: HashMap<isize, (isize, bars::Side, RECT)>,
    /// something changed in Windows, and it may have taken that back
    pub reopen: bool,
    /// the edge of a monitor whose dock is away: the pointer there brings it back
    edges: HashMap<isize, Hand>,
    /// since when the pointer is at one
    knock: HashMap<isize, Instant>,
    /// whether a film has the monitor of a dock that is away, and when that was seen
    films: HashMap<isize, (Instant, bool)>,
    /// when somebody last had something to do with a dock that is over a window
    used: HashMap<isize, Instant>,
    /// who looks at what is under each dock, while a window fills its monitor
    unders: HashMap<isize, Under>,
    unders_made: u32,
    /// the bar in front was clicked, and not reached with the keyboard
    clicked: bool,
    asked_hide: Option<Option<bool>>,
    /// the bars hide themselves now
    pub hides: bool,
    /// and the shape of the bars counts with it
    lines: bool,
    /// it was told to hide and did not yet
    pub nudge: bool,
    finger: Finger,
    pub sheet: Option<Sheet>,
    float: Option<Float>,
    /// what one thing may look like, while it is shown
    looks: Option<(Kind, u32, Vec<(Option<&'static str>, Tile)>)>,
    /// where that was asked
    looking: isize,
    /// a menu that waits for what Windows knows of the program
    menu: Option<(isize, What)>,
    known: bool,
    /// the process of the Start menu, and the bar it was opened over
    clerk: Option<std::process::Child>,
    start: Option<isize>,
    /// when it was called
    called: Option<Instant>,
    /// the bar that came in front of something in full screen with it, and what that is
    lifted: Option<(isize, isize)>,
}

/// Something that may take long, away from the loop.
fn away(f: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        f();
        CoUninitialize();
    });
}
fn press(keys: &[VIRTUAL_KEY]) {
    let one = |k: VIRTUAL_KEY, up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() } } };
    let all: Vec<INPUT> = keys.iter().map(|k| one(*k, false)).chain(keys.iter().rev().map(|k| one(*k, true))).collect();
    unsafe { SendInput(&all, size_of::<INPUT>() as i32) };
}

impl Desk {
    /// The process of the Start menu waits hidden, so that it opens at once.
    pub fn hire(&mut self) {
        if !self.clerk.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None))) {
            self.clerk = crate::guard::launch(&["--menu", &std::process::id().to_string()]);
        }
    }
    pub fn dismiss(&mut self) {
        if let Some(mut c) = self.clerk.take() {
            let _ = c.kill();
        }
        self.start = None;
    }
    pub fn new(comp: &Compositor, mouth: Mouth) -> Desk {
        let ink = Ink::new(comp).inspect_err(|e| log(&format!("no ink: {e}"))).ok();
        Desk {
            shop: Shop { ink, tiles: Tiles::default(), full: false },
            ask: census::start(mouth.clone()),
            works: Works::new(mouth),
            row: vec![],
            programs: HashMap::new(),
            counts: HashMap::new(),
            calls: HashSet::new(),
            front: 0,
            kept: HashMap::new(),
            owners: HashMap::new(),
            reserved: HashMap::new(),
            open: HashMap::new(),
            reopen: false,
            edges: HashMap::new(),
            knock: HashMap::new(),
            films: HashMap::new(),
            used: HashMap::new(),
            unders: HashMap::new(),
            unders_made: 0,
            clicked: false,
            asked_hide: None,
            hides: false,
            lines: false,
            nudge: false,
            finger: Finger::default(),
            sheet: None,
            float: None,
            looks: None,
            looking: 0,
            menu: None,
            known: false,
            clerk: None,
            start: None,
            called: None,
            lifted: None,
        }
    }
    fn of_window(&self, h: isize) -> Option<&str> {
        self.programs.values().find(|p| p.windows.iter().any(|w| w.hwnd == h)).map(|p| p.id.as_str())
    }
    fn told(&self) -> HashMap<String, Told> {
        self.programs
            .values()
            .map(|p| {
                let count = self.counts.get(&p.id).copied().or_else(|| p.windows.iter().filter_map(|w| apps::count_in(&w.title)).max());
                (p.id.clone(), Told { windows: p.windows.len(), count, calls: p.windows.iter().any(|w| self.calls.contains(&w.hwnd)) })
            })
            .collect()
    }
    pub fn is_cut(&self, bar: isize) -> bool {
        self.kept.get(&bar).is_some_and(|k| k.1 == Some(true))
    }
    pub fn sheet_moving(&self) -> bool {
        self.sheet.as_ref().is_some_and(Sheet::moving)
    }
    pub fn step(&mut self, dt: f32, calm: bool) {
        if let Some(s) = &mut self.sheet {
            if let Err(e) = s.step(dt, calm) {
                log(&format!("the sheet: {e}"));
            }
            if s.gone() {
                s.rest();
            }
        }
    }
    fn has_menu(&self) -> bool {
        self.sheet.as_ref().is_some_and(|s| s.open() && s.is_menu())
    }
    /// The bars of an Explorer that is gone.
    pub fn forget_bars(&mut self) {
        self.kept.clear();
        self.reserved.clear();
        self.open.clear();
        self.edges.clear();
        self.knock.clear();
        self.used.clear();
        self.unders.clear();
        self.sheet = None;
        self.float = None;
        self.menu = None;
        self.finger = Finger::default();
    }
}

impl App {
    fn docked(&self) -> bool {
        self.dresses.iter().any(|d| d.style.dock())
    }
    /// Asks what programs there are. `bar`: and what their buttons say, which takes longer.
    pub fn ask_census(&mut self, bar: bool) {
        if !self.docked() {
            return;
        }
        let mut wants: Vec<(u32, bool)> = self.dresses.iter().filter_map(|d| d.dock.as_ref()).flat_map(|d| d.needs().map(|n| (n, d.light()))).collect();
        wants.sort();
        wants.dedup();
        let _ = self.desk.ask.send(Ask {
            bar: bar.then(|| bars::main_bar().map(|h| h.0 as isize)).flatten(),
            pins: self.config.dock.pins.iter().flatten().map(|p| (p.id.clone(), p.file.clone())).collect(),
            wants,
            accent: self.around.accent,
            looks: self.config.dock.looks(),
        });
    }

    pub fn census(&mut self, r: Roster) {
        log(&format!("{r:?}"));
        let mut laps = vec![Instant::now()];
        if let Some(ink) = &self.desk.shop.ink {
            for (key, bits) in r.tiles {
                match ink.picture(key.1 + 2 * margin(key.1), &bits) {
                    Ok(t) => {
                        self.desk.shop.tiles.all.insert(key, t);
                    }
                    Err(e) => log(&format!("a picture was refused: {e}")),
                }
            }
        }
        laps.push(Instant::now());
        self.desk.shop.full = r.full;
        if let Some(c) = r.counts {
            self.desk.counts = c;
        }
        // the first time they are the ones of Windows, and from then on only ours: nothing there is ever changed
        if self.config.dock.pins.is_none()
            && let Some(list) = &r.pinned
        {
            self.config.dock.pins = Some(list.iter().map(|id| Pin { id: id.clone(), file: r.programs.iter().find(|p| p.id == *id).and_then(|p| p.file.clone()) }).collect());
            self.config.save();
        }
        self.desk.programs = r.programs.into_iter().map(|p| (p.id.clone(), p)).collect();
        let here: HashSet<isize> = self.desk.programs.values().flat_map(|p| p.windows.iter().map(|w| w.hwnd)).collect();
        self.desk.calls.retain(|h| here.contains(h));
        self.desk.known |= self.config.dock.pins.is_some();
        self.arrange();
        laps.push(Instant::now());
        self.serve();
        laps.push(Instant::now());
        if let Some(s) = self.desk.sheet.as_ref().filter(|s| s.open())
            && let Some((bar, what)) = s.of()
            && matches!(s.shows(), Show::Windows)
        {
            self.show(bar, what, Show::Windows);
        }
        laps.push(Instant::now());
        if laps[4] - laps[0] > Duration::from_millis(30) {
            let ms: Vec<u128> = laps.windows(2).map(|w| (w[1] - w[0]).as_millis()).collect();
            log(&format!("the programs took {ms:?} ms: pictures, order, dock, panel"));
        }
    }

    fn pinned(&self, id: &str) -> bool {
        self.config.dock.pins.iter().flatten().any(|p| p.id == id)
    }
    /// Puts who arrived at the end and takes out who has no reason to stay.
    fn arrange(&mut self) {
        let pins: Vec<String> = self.config.dock.pins.iter().flatten().map(|p| p.id.clone()).collect();
        let d = &mut self.desk;
        let stays = |id: &String| d.programs.get(id).is_some_and(|p| !p.windows.is_empty() || pins.contains(id));
        let mut row: Vec<String> = d.row.iter().filter(|id| stays(id)).cloned().collect();
        for (i, id) in pins.iter().enumerate() {
            if stays(id) && !row.contains(id) {
                // after the pin that comes before it
                let at = pins[..i].iter().rev().find_map(|b| row.iter().position(|r| r == b)).map_or(0, |p| p + 1);
                row.insert(at, id.clone());
            }
        }
        let mut new: Vec<&Found> = d.programs.values().filter(|p| !p.windows.is_empty() && !row.contains(&p.id)).collect();
        new.sort_by_key(|p| p.windows.iter().map(|w| w.hwnd).min());
        row.extend(new.into_iter().map(|p| p.id.clone()));
        d.row = row;
    }

    /// Shows on every dock what is known, and asks Windows for the place of the ones that are ready.
    pub fn serve(&mut self) {
        if !self.docked() || !self.desk.known || self.desk.shop.ink.is_none() {
            return self.settle();
        }
        let looks = self.config.dock.looks();
        if looks != self.desk.shop.tiles.looks {
            self.desk.shop.tiles.looks = looks;
            self.dresses.iter_mut().filter_map(|d| d.dock.as_mut()).for_each(|d| d.dirty());
        }
        let told = self.desk.told();
        let active = self.desk.of_window(self.desk.front).map(String::from);
        let color = active.as_ref().and_then(|a| self.desk.programs.get(a)).map(|p| p.color);
        let shelf = Shelf { row: &self.desk.row, told: &told, active: active.as_deref() };
        let mut missing = false;
        for d in &mut self.dresses {
            if let Err(e) = d.serve(&self.comp, &shelf, self.calm) {
                log(&format!("no dock on {}: {e}", d.monitor.name));
            }
            if let Some(dock) = &mut d.dock {
                if let Some(c) = color {
                    dock.color(c);
                }
                missing |= !dock.drawn(&self.desk.shop.tiles, self.desk.shop.full);
            }
            d.stir();
        }
        if missing {
            self.after(Later::Census, 40);
        }
        self.settle();
    }

    /// What the bars of Windows should be now: their shape, the room over them, whether they hide.
    pub fn settle(&mut self) {
        let mut wanted: HashSet<isize> = HashSet::new();
        let (tiles, full, lines) = (&self.desk.shop.tiles, self.desk.shop.full, self.desk.lines);
        let over = self.config.dock.over() && !self.desk.hides;
        let mut open: HashMap<isize, (isize, bars::Side, RECT)> = HashMap::new();
        for d in &mut self.dresses {
            let bar = d.bar.hwnd.0 as isize;
            let ready = d.dock.as_ref().is_some_and(|x| x.drawn(tiles, full)) || d.cut;
            let Some(boxes) = d.keeps(lines).filter(|_| ready) else { continue };
            wanted.insert(bar);
            match self.desk.kept.get(&bar) {
                // it said no: this one stays as islands until something changes
                Some((_, Some(false))) => {}
                Some((old, _)) if *old == boxes => {}
                old => {
                    let state = old.and_then(|o| o.1);
                    self.desk.works.ask(Job::Keep(bar, boxes.clone()));
                    self.desk.kept.insert(bar, (boxes, state));
                }
            }
            if d.docked()
                && let Some(b) = d.board()
            {
                // a window that fills the screen stops a little before the dock
                let home = bars::home(&d.bar.rect, &d.monitor.rect);
                let more = match d.side {
                    bars::Side::Bottom => home.top as f32 - b[1],
                    bars::Side::Top => b[3] - home.bottom as f32,
                    bars::Side::Left => b[2] - home.right as f32,
                    bars::Side::Right => home.left as f32 - b[0],
                };
                // over the windows it asks for no room, and not even the bar has one
                if over {
                    open.insert(bar, (d.monitor.handle.0 as isize, d.side, home));
                }
                let more = if over { 0 } else { (more + 4.0 * d.monitor.scale).round().max(0.0) as i32 };
                if !self.desk.owners.contains_key(&bar)
                    && let Ok(h) = Hand::new("Soleira")
                {
                    self.desk.owners.insert(bar, h);
                }
                if self.desk.reserved.get(&bar) != Some(&(home, more))
                    && let Some(o) = self.desk.owners.get(&bar)
                {
                    self.desk.reserved.insert(bar, (home, more));
                    self.desk.works.ask(Job::Reserve { of: o.hwnd.0 as isize, monitor: d.monitor.rect, side: d.side, more });
                }
            }
        }
        let gone: Vec<isize> = self.desk.kept.keys().filter(|b| !wanted.contains(b)).copied().collect();
        for bar in gone {
            self.desk.kept.remove(&bar);
            self.desk.works.ask(Job::Whole(bar));
            if self.desk.reserved.remove(&bar).is_some()
                && let Some(o) = self.desk.owners.get(&bar)
            {
                self.desk.works.ask(Job::Free(o.hwnd.0 as isize));
            }
            if let Some(d) = self.dresses.iter_mut().find(|d| d.bar.hwnd.0 as isize == bar) {
                d.trim(false);
            }
        }
        for d in &mut self.dresses {
            let bar = d.bar.hwnd.0 as isize;
            let on = open.contains_key(&bar);
            if on != d.over {
                d.over = on;
                if !on {
                    // whoever hides it now, it is not us
                    d.leave_it();
                }
                self.desk.edges.remove(&bar);
                d.hold(false);
            }
        }
        let again = std::mem::take(&mut self.desk.reopen);
        let shut: Vec<isize> = self.desk.open.keys().filter(|b| !open.contains_key(b)).copied().collect();
        for bar in shut {
            let (monitor, side, home) = self.desk.open.remove(&bar).unwrap();
            self.desk.works.ask(Job::Close { bar, monitor, side, home });
        }
        for (bar, o) in open {
            let job = Job::Open(o.0, o.1);
            let old = self.desk.open.insert(bar, o);
            if again || old != Some(o) {
                self.desk.works.ask(job);
                self.after(Later::Scene, 0);
            }
        }
        let want = if self.docked() { self.config.dock.hide } else { None };
        if self.desk.asked_hide != Some(want) {
            self.desk.asked_hide = Some(want);
            if let Some(h) = want {
                self.desk.works.ask(Job::Hide(h));
            } else if let Some(was) = self.config.dock.was_hiding.take() {
                self.config.save();
                self.desk.works.ask(Job::Hide(was));
            }
        }
    }
    /// Somebody looked under a dock.
    pub fn found(&mut self, bar: isize, turn: u32, busy: bool) {
        if let Some(u) = self.desk.unders.get_mut(&bar).filter(|u| u.turn == turn) {
            log(&format!("under the dock: {}", if busy { "something" } else { "nothing" }));
            u.busy = Some(busy);
            self.tuck();
        }
    }
    /// Whether a dock has a reason to leave a window alone. Looks under it, when that is what counts.
    fn in_the_way(&mut self, i: usize) -> bool {
        let d = &self.dresses[i];
        let bar = d.bar.hwnd.0 as isize;
        if !self.config.dock.only_covering {
            self.desk.unders.remove(&bar);
            return true;
        }
        let (area, boxes) = (d.rest(), d.stands());
        if self.desk.unders.get(&bar).is_none_or(|u| u.area != area) {
            self.desk.unders_made += 1;
            let u = Under::watch(&d.monitor, area, bar, self.desk.unders_made, boxes, self.ears.mouth.clone());
            self.desk.unders.insert(bar, u);
            return d.tucked();
        }
        let u = &self.desk.unders[&bar];
        u.at(boxes);
        u.busy.unwrap_or(d.tucked())
    }
    /// A dock over the windows goes away while one of them fills the monitor, unless somebody wants it.
    pub fn tuck(&mut self) {
        let now = Instant::now();
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        let inside = |r: &RECT, by: i32| p.x >= r.left - by && p.x < r.right + by && p.y >= r.top - by && p.y < r.bottom + by;
        let front = bars::is_bar(unsafe { GetForegroundWindow() });
        let (menu, sheet) = (bars::menu(), self.desk.sheet.as_ref().filter(|s| s.open()).and_then(Sheet::of).map(|s| s.0));
        // it takes some frames to be there
        if self.desk.start.is_some() && !crate::menu::shown() && self.desk.called.is_none_or(|t| t.elapsed() > CALLED) {
            self.desk.start = None;
        }
        self.lift();
        let mut next: Option<u64> = (self.desk.start.is_some() || self.desk.lifted.is_some()).then_some(60);
        let mut turned = false;
        if !front {
            self.desk.clicked = false;
        }
        for i in 0..self.dresses.len() {
            let there = self.fills.get(&(self.dresses[i].bar.hwnd.0 as isize)).map_or(Scene::Free, |s| s.now);
            let way = there == Scene::Window && self.dresses[i].over && self.in_the_way(i);
            let d = &self.dresses[i];
            let (bar, m, k) = (d.bar.hwnd.0 as isize, d.monitor.rect, d.monitor.scale);
            if !d.over || there == Scene::Free {
                self.desk.unders.remove(&bar);
            }
            if !d.over {
                continue;
            }
            let home = bars::home(&d.bar.rect, &m);
            // with a monitor right after the edge, the bar would only go to it
            let past = soleira_shell::room::slid(&home, d.side, 1.0);
            let beside = self.monitors.iter().any(|o| o.handle != d.monitor.handle && past.left < o.rect.right && past.right > o.rect.left && past.top < o.rect.bottom && past.bottom > o.rect.top);
            let fills = way && !beside;
            let edge = match d.side {
                bars::Side::Bottom => RECT { top: m.bottom - 2, ..m },
                bars::Side::Top => RECT { bottom: m.top + 2, ..m },
                bars::Side::Left => RECT { right: m.left + 2, ..m },
                bars::Side::Right => RECT { left: m.right - 2, ..m },
            };
            // the window at the edge only sees what is over it, and the strip has to leave the clicks to who is under
            let near = {
                let (s, far) = ((STRIP * k) as i32, (160.0 * k) as i32);
                let by = |n: i32| RECT { left: m.left.max(edge.left - n), top: m.top.max(edge.top - n), right: m.right.min(edge.right + n), bottom: m.bottom.min(edge.bottom + n) };
                (inside(&by(s), 0), inside(&by(far), 0))
            };
            let film = d.tucked() && {
                let seen = self.desk.films.entry(bar).or_insert((now - Duration::from_secs(9), false));
                if now - seen.0 > Duration::from_millis(if near.0 { 200 } else { 1500 }) {
                    *seen = (now, bars::film(&m));
                }
                seen.1
            };
            let mut wants = !fills;
            if fills && d.tucked() {
                if self.desk.start == Some(bar) {
                    wants = true;
                } else if film || !near.0 {
                    self.desk.knock.remove(&bar);
                } else {
                    wants = inside(&edge, 0) || self.desk.knock.entry(bar).or_insert(now).elapsed() >= KNOCK;
                }
                let wait = if near.1 { NEAR } else { FAR };
                next = Some(next.unwrap_or(wait).min(wait));
            } else if fills {
                let board = d.board().unwrap_or_default().map(|v| v as i32);
                // on its pieces or between them and the edge. The rest of the strip is of the window
                let hem = |r: RECT| match d.side {
                    bars::Side::Bottom => RECT { bottom: m.bottom, ..r },
                    bars::Side::Top => RECT { top: m.top, ..r },
                    bars::Side::Left => RECT { left: m.left, ..r },
                    bars::Side::Right => RECT { right: m.right, ..r },
                };
                let on = near.0 || d.stands().into_iter().chain([RECT { left: board[0], top: board[1], right: board[2], bottom: board[3] }]).any(|r| inside(&hem(r), (10.0 * k) as i32));
                self.desk.clicked |= front && on;
                let drag = d.dock.as_ref().is_some_and(|x| x.drag.is_some() || x.focus.is_some());
                if on || menu || drag || sheet == Some(bar) || self.desk.start == Some(bar) || front && !self.desk.clicked {
                    self.desk.used.insert(bar, now);
                }
                // it was there for the person who made the window big, too, and not only for who called it
                wants = self.desk.used.get(&bar).is_some_and(|t| now.saturating_duration_since(*t) < STAY);
                next = Some(next.unwrap_or(110).min(110));
            }
            let d = &mut self.dresses[i];
            if wants == d.tucked() {
                log(&format!("{}: the dock {}", d.monitor.name, if wants { "comes" } else { "goes" }));
                d.put_away(!wants);
                self.desk.knock.remove(&bar);
                if wants {
                    self.desk.used.insert(bar, if near.0 { now + WAY } else { now });
                    d.covered = false;
                    next = Some(next.unwrap_or(110).min(110));
                }
                turned = true;
            } else if d.astray() {
                d.insist();
                next = Some(next.unwrap_or(250).min(250));
            }
            let away = d.tucked() && !film;
            if away && !self.desk.edges.contains_key(&bar)
                && let Ok(h) = Hand::new("Soleira")
            {
                self.desk.edges.insert(bar, h);
            }
            if let Some(h) = self.desk.edges.get_mut(&bar) {
                if away {
                    h.shape(edge, &[(edge, 0)]);
                }
                if away != h.shown() {
                    h.show(away);
                    if away {
                        h.raise();
                    }
                }
            }
        }
        if turned {
            self.after(Later::Order, 0);
        }
        if let Some(ms) = next {
            self.after(Later::Tuck, ms);
        }
    }
    /// Something in full screen is over the bars. The one that the menu was opened over comes in front with it, as that of Windows
    /// does, and goes back with it too.
    fn lift(&mut self) {
        if let Some(d) = self.desk.start.and_then(|b| self.dresses.iter().find(|d| d.bar.hwnd.0 as isize == b)) {
            if let Some(who) = bars::lift(d.bar.hwnd, &bars::home(&d.bar.rect, &d.monitor.rect)) {
                log(&format!("{}: in front of the full screen", d.monitor.name));
                self.desk.lifted = Some((d.bar.hwnd.0 as isize, who));
                self.after(Later::Order, 20);
            }
        } else if let Some((bar, who)) = self.desk.lifted.take() {
            log(&format!("back behind the full screen: {}", bars::lower(HWND(bar as _), who)));
            self.after(Later::Order, 20);
        }
    }
    pub fn was_hiding(&mut self, was: bool) {
        if self.desk.asked_hide.flatten().is_some() && self.config.dock.was_hiding.is_none() {
            self.config.dock.was_hiding = Some(was);
            self.config.save();
        }
    }
    /// The shape of the bars once more, where it has to be. Never while a bar comes or goes: cut then, it stops halfway.
    pub fn cut_again(&mut self) {
        self.desk.lines = self.desk.hides || self.dresses.iter().any(|d| d.gone() && !d.over);
        self.settle();
        for (bar, (boxes, _)) in &self.desk.kept {
            self.desk.works.ask(Job::Again(*bar, boxes.clone()));
        }
    }
    /// Windows hides a bar when the pointer leaves it. If it was on the dock, over the bar, the bar never sees it leave.
    pub fn nudge(&mut self) {
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        let on = |r: &RECT| p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom;
        if self.dresses.iter().any(|d| d.gone()) {
            self.desk.nudge = false;
        } else if self.desk.nudge && self.desk.sheet.as_ref().and_then(Sheet::of).is_none() && !self.dresses.iter().any(|d| on(&d.bar.rect)) {
            log("the bar was told to hide and did not: once more");
            self.desk.nudge = false;
            self.desk.works.ask(Job::Nudge);
        }
    }
    pub fn was_cut(&mut self, bar: isize, done: std::result::Result<(), String>) {
        let Some(k) = self.desk.kept.get_mut(&bar) else { return };
        k.1 = Some(done.is_ok());
        log(&format!("the bar was cut: {done:?}"));
        if let Some(d) = self.dresses.iter_mut().find(|d| d.bar.hwnd.0 as isize == bar) {
            d.trim(done.is_ok());
        }
        self.settle();
    }
    /// Everything of the Explorer goes back to what it was, while there is somebody to do it.
    pub fn give_back(&mut self) {
        self.desk.sheet = None;
        let had = !self.desk.open.is_empty() || !self.desk.kept.is_empty() || !self.desk.reserved.is_empty() || self.config.dock.was_hiding.is_some();
        for bar in self.desk.kept.drain().map(|x| x.0) {
            self.desk.works.ask(Job::Whole(bar));
        }
        for bar in self.desk.reserved.drain().map(|x| x.0) {
            if let Some(o) = self.desk.owners.get(&bar) {
                self.desk.works.ask(Job::Free(o.hwnd.0 as isize));
            }
        }
        for (bar, (monitor, side, home)) in self.desk.open.drain() {
            self.desk.works.ask(Job::Close { bar, monitor, side, home });
        }
        self.desk.edges.clear();
        self.desk.knock.clear();
        self.desk.used.clear();
        self.desk.unders.clear();
        if let Some(was) = self.config.dock.was_hiding.take() {
            self.desk.works.ask(Job::Hide(was));
        }
        self.desk.asked_hide = None;
        if had {
            let done = self.desk.works.done(Duration::from_millis(1500));
            log(&format!("the bars are whole again: {done}"));
            if done {
                self.config.save();
            }
        }
        self.dresses.iter_mut().for_each(|d| d.trim(false));
    }

    // -------------------------------------------------------------------------------------- what windows tell

    pub fn fronted(&mut self, h: isize) {
        self.desk.front = h;
        self.desk.calls.remove(&h);
        // who is over whom changed too, and the next click depends on it
        self.after(Later::Census, 30);
        self.serve();
    }
    pub fn called(&mut self, h: isize) {
        if h != self.desk.front && self.desk.calls.insert(h) {
            self.serve();
        }
    }
    /// The keyboard went to a button of the bar that nobody sees: the one of the dock shows it.
    pub fn focused(&mut self, id: Option<String>) {
        let what = id.map(|id| if id == ":start" { What::Start } else { What::App(id) });
        for d in self.dresses.iter_mut().filter(|d| d.docked()) {
            let w = what.clone().filter(|_| d.monitor.main);
            let Some(x) = d.dock.as_mut().filter(|x| x.focus != w) else { continue };
            log(&format!("the keyboard is on {w:?}"));
            x.attend(w);
            d.stir();
        }
    }
    pub fn focus_left(&mut self) {
        if self.dresses.iter().any(|d| d.dock.as_ref().is_some_and(|x| x.focus.is_some())) && !bars::is_bar(unsafe { GetForegroundWindow() }) {
            self.focused(None);
        }
    }

    // ---------------------------------------------------------------------------------------------- the hand

    pub fn touches(&mut self) {
        for (h, t) in hand::all() {
            if let Some(s) = self.desk.sheet.as_ref().filter(|s| s.hwnd() == h) {
                let was_menu = s.is_menu();
                self.touch_sheet(t, was_menu);
            } else if let Some(i) = self.dresses.iter().position(|d| d.hand.as_ref().is_some_and(|x| x.hwnd.0 as isize == h)) {
                self.touch(i, t);
            } else if let Some(bar) = self.desk.edges.iter().find(|e| e.1.hwnd.0 as isize == h).map(|e| *e.0)
                && matches!(t, Touch::Move(..) | Touch::Over(..))
            {
                self.desk.knock.entry(bar).or_insert_with(Instant::now);
                self.after(Later::Tuck, 0);
            }
        }
    }

    fn touch(&mut self, i: usize, t: Touch) {
        let bar = self.dresses[i].bar.hwnd.0 as isize;
        let k = self.dresses[i].monitor.scale;
        match t {
            Touch::Move(x, y) => {
                self.desk.finger.on = Some(bar);
                self.later.retain(|l| !matches!(l.0, Later::Fold | Later::Away));
                self.dresses[i].hold(true);
                let p = self.dresses[i].at(x, y);
                let Some(dock) = &mut self.dresses[i].dock else { return };
                if dock.drag.is_none()
                    && let Some((Button::Left, What::App(id), dx, dy)) = &self.desk.finger.down
                    && ((x - dx).pow(2) as f32 + (y - dy).pow(2) as f32).sqrt() > SLACK * k
                {
                    dock.point(Some(p));
                    let from = self.dresses[i].at(*dx, *dy);
                    let id = id.clone();
                    let dock = self.dresses[i].dock.as_mut().unwrap();
                    dock.grab(&id, from);
                    if let Some((side, by)) = dock.held()
                        && let Some((px, tile)) = self.desk.shop.tiles.near(&id, side, self.around.light)
                    {
                        let ratio = 1.0 + 2.0 * margin(px) as f32 / px as f32;
                        self.desk.float = Float::new(&self.comp, &tile, ratio, side, by, self.around.light).inspect_err(|e| log(&format!("nothing in the hand: {e}"))).ok();
                        if let Some(f) = &mut self.desk.float {
                            f.go(x, y);
                            f.pane.raise();
                        }
                    }
                    self.fold();
                }
                let dock = self.dresses[i].dock.as_mut().unwrap();
                if dock.drag.is_some() {
                    if let Some(f) = &mut self.desk.float {
                        f.go(x, y);
                    }
                    self.carry(i, p);
                } else {
                    dock.point(Some(p));
                    let over = dock.hit(p);
                    self.hover(bar, over);
                }
                self.dresses[i].stir();
            }
            Touch::Leave => {
                if self.dresses[i].dock.as_ref().is_some_and(|d| d.drag.is_some()) {
                    return;
                }
                self.left(i);
            }
            Touch::Down(b, x, y) => {
                let p = self.dresses[i].at(x, y);
                let hit = self.dresses[i].dock.as_ref().and_then(|d| d.hit(p));
                if self.desk.has_menu() {
                    // the click that closes a menu does only that, unless it asks for another one
                    self.fold_now();
                    if b == Button::Left {
                        return;
                    }
                }
                self.desk.finger.blank = hit.is_none().then_some(b);
                self.desk.finger.down = hit.clone().map(|w| (b, w, x, y));
                if let Some(d) = self.dresses[i].dock.as_mut().filter(|_| b != Button::Right) {
                    d.press(hit);
                }
                self.dresses[i].stir();
            }
            Touch::Up(b, x, y) => {
                let p = self.dresses[i].at(x, y);
                let down = self.desk.finger.down.take();
                let blank = self.desk.finger.blank.take();
                let Some(dock) = &mut self.dresses[i].dock else { return };
                dock.press(None);
                let hit = dock.hit(p);
                if dock.drag.is_some() {
                    self.put_down(i);
                } else if let Some((was, w, ..)) = down
                    && was == b
                    && hit.as_ref() == Some(&w)
                {
                    match b {
                        Button::Left => self.click(i, w),
                        Button::Middle => self.another(i, w),
                        Button::Right => self.ask_menu(bar, w),
                    }
                } else if blank == Some(b) && b == Button::Right {
                    self.show(bar, What::Line, Show::Menu(Jump::default()));
                }
                if let Some(d) = self.dresses.get_mut(i) {
                    d.stir();
                }
            }
            Touch::Lost => {
                self.desk.finger.down = None;
                if let Some(d) = &mut self.dresses[i].dock {
                    d.press(None);
                    if d.drag.is_some() {
                        self.put_down(i);
                    }
                }
                self.dresses[i].stir();
            }
            Touch::Over(x, y) => {
                self.desk.finger.files = true;
                let p = self.dresses[i].at(x, y);
                self.dresses[i].hold(true);
                let Some(dock) = &mut self.dresses[i].dock else { return };
                dock.point(Some(p));
                let over = dock.hit(p);
                hand::answer(matches!(over, Some(What::App(_) | What::Trash)));
                if over != self.desk.finger.over {
                    self.desk.finger.over = over;
                    self.after(Later::Spring, SPRING);
                }
                self.desk.finger.on = Some(bar);
                self.dresses[i].stir();
            }
            Touch::Away => self.left(i),
            Touch::Drop(x, y, files) => {
                log(&format!("{} files let go", files.len()));
                let p = self.dresses[i].at(x, y);
                let hit = self.dresses[i].dock.as_ref().and_then(|d| d.hit(p));
                self.left(i);
                match hit {
                    Some(What::App(id)) => {
                        let file = self.desk.programs.get(&id).and_then(|p| p.file.clone());
                        if let Some(d) = &mut self.dresses[i].dock {
                            d.opens(&What::App(id.clone()));
                        }
                        away(move || {
                            let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
                            let done = apps::open_with(&id, file.as_deref(), &files);
                            log(&format!("{} files on {id}: {done}", files.len()));
                        });
                    }
                    Some(What::Trash) => {
                        let mouth = self.ears.mouth.clone();
                        away(move || {
                            throw_away(&files);
                            mouth.say(Event::Trash);
                        });
                    }
                    _ => {}
                }
                self.dresses[i].stir();
            }
            Touch::Key(_) | Touch::Blur => {}
        }
    }
    fn left(&mut self, i: usize) {
        self.desk.finger.over = None;
        self.desk.finger.files = false;
        self.later.retain(|l| !matches!(l.0, Later::Tip | Later::Peek | Later::Spring));
        if let Some(d) = &mut self.dresses[i].dock {
            d.point(None);
            d.press(None);
        }
        self.after(Later::Fold, GRACE);
        self.after(Later::Away, GRACE + 160);
        self.dresses[i].stir();
    }
    /// Nobody is on the dock any more: when the bar hides, it goes too.
    pub fn let_go(&mut self) {
        if self.desk.sheet.as_ref().is_some_and(Sheet::open) || self.dresses.iter().any(|d| d.dock.as_ref().is_some_and(|x| x.drag.is_some())) {
            return self.after(Later::Away, 300);
        }
        self.desk.finger.on = None;
        self.dresses.iter_mut().filter(|d| d.dock.is_some()).for_each(|d| d.hold(false));
    }

    fn hover(&mut self, bar: isize, over: Option<What>) {
        if self.desk.has_menu() || over == self.desk.finger.over {
            return;
        }
        self.desk.finger.over = over.clone();
        self.later.retain(|l| !matches!(l.0, Later::Tip | Later::Peek));
        let Some(w) = over else { return self.after(Later::Fold, GRACE) };
        // once one of them is open the others open at once
        let was = self.desk.sheet.as_ref().filter(|s| s.open()).map(|s| matches!(s.shows(), Show::Windows));
        match was {
            Some(windows) => {
                self.show(bar, w, if windows { Show::Windows } else { Show::Tip });
                if !windows {
                    self.after(Later::Peek, PEEK);
                }
            }
            None => {
                self.after(Later::Tip, TIP);
                self.after(Later::Peek, PEEK);
            }
        }
    }
    pub fn hovered(&mut self, peek: bool) {
        let (Some(bar), Some(w)) = (self.desk.finger.on, self.desk.finger.over.clone()) else { return };
        if self.desk.finger.down.is_none() && !self.desk.finger.files && !self.desk.has_menu() {
            self.show(bar, w, if peek { Show::Windows } else { Show::Tip });
        }
    }
    /// Files are held over a program that is open: it comes to the front to take them.
    pub fn spring(&mut self) {
        if let (true, Some(What::App(id))) = (self.desk.finger.files, &self.desk.finger.over)
            && let Some(w) = self.desk.programs.get(id).and_then(|p| p.windows.first()).map(|w| w.hwnd)
        {
            away(move || apps::activate(w));
        }
    }

    fn carry(&mut self, i: usize, p: [f32; 2]) {
        let dock = self.dresses[i].dock.as_mut().unwrap();
        let at = dock.over(p);
        let Some(id) = dock.drag.as_ref().map(|d| d.id.clone()) else { return };
        let Some(at) = at else { return };
        let mut row: Vec<String> = self.desk.row.iter().filter(|r| **r != id).cloned().collect();
        row.insert(at.min(row.len()), id);
        if row != self.desk.row {
            self.desk.row = row;
            for d in &mut self.dresses {
                if let Some(x) = &mut d.dock {
                    x.reorder(&self.desk.row);
                }
                d.stir();
            }
        }
    }
    fn put_down(&mut self, i: usize) {
        let Some(d) = self.dresses[i].dock.as_mut().and_then(|d| d.release()) else { return };
        if !d.off {
            self.desk.float = None;
        } else if let Some(f) = &self.desk.float {
            let _ = f.vanish(&self.comp);
            self.after(Later::Float, 220);
        }
        let mut pins: Vec<Pin> = self.config.dock.pins.clone().unwrap_or_default();
        if d.off {
            pins.retain(|p| p.id != d.id);
            log(&format!("{} left the dock", d.id));
        }
        let rank = |id: &str| self.desk.row.iter().position(|r| r == id).unwrap_or(usize::MAX);
        pins.sort_by_key(|p| rank(&p.id));
        self.config.dock.pins = Some(pins);
        self.config.save();
        self.arrange();
        self.serve();
        self.desk.finger.over = None;
        if !hand_is_on(&self.dresses[i]) {
            self.left(i);
        }
    }
    pub fn drop_float(&mut self) {
        if !self.dresses.iter().any(|d| d.dock.as_ref().is_some_and(|x| x.drag.is_some())) {
            self.desk.float = None;
        }
    }
    fn pin(&mut self, id: &str, on: bool) {
        let file = self.desk.programs.get(id).and_then(|p| p.file.clone());
        let pins = self.config.dock.pins.get_or_insert_default();
        pins.retain(|p| p.id != id);
        if on {
            pins.push(Pin { id: id.into(), file });
        }
        let row = &self.desk.row;
        pins.sort_by_key(|p| row.iter().position(|r| *r == p.id).unwrap_or(usize::MAX));
        self.config.save();
        self.arrange();
        self.serve();
    }

    // ------------------------------------------------------------------------------------------- what it does

    fn click(&mut self, i: usize, w: What) {
        let bar = self.dresses[i].bar.hwnd.0 as isize;
        if w != What::Start {
            crate::menu::shut();
        }
        match w {
            What::Start => {
                self.fold_now();
                if self.config.start.own && self.open_start(Some(i), None) {
                    return;
                }
                // the same door of the button and of the key
                if unsafe { PostMessageW(Some(HWND(bar as _)), WM_SYSCOMMAND, WPARAM(SC_TASKLIST as usize), LPARAM(0)) }.is_err() {
                    press(&[VK_LWIN]);
                }
            }
            What::Trash => {
                self.fold_now();
                away(|| {
                    apps::start("shell:RecycleBinFolder", "", None);
                });
            }
            What::More => self.show(bar, What::More, Show::Menu(Jump::default())),
            What::Line => {}
            What::App(id) => {
                let windows: Vec<isize> = self.desk.programs.get(&id).map(|p| p.windows.iter().map(|w| w.hwnd).collect()).unwrap_or_default();
                if windows.is_empty() || hand::held(VK_SHIFT) {
                    return self.another(i, What::App(id));
                }
                self.fold_now();
                let front = unsafe { GetForegroundWindow() }.0 as isize;
                let front = if windows.contains(&front) { front } else if windows.contains(&self.desk.front) { self.desk.front } else { 0 };
                match (&windows[..], front) {
                    ([one], f) if *one == f && !apps::minimized(f) => {
                        let one = *one;
                        away(move || apps::minimize(one));
                    }
                    // one after the other: the one that waits for longest
                    ([.., last], f) if f != 0 && windows.len() > 1 => {
                        let last = *last;
                        away(move || apps::activate(last));
                    }
                    ([first, ..], _) => {
                        let first = *first;
                        // here and now: this program has just had the click, and Windows lets it
                        apps::activate(first);
                    }
                    _ => {}
                }
            }
        }
    }
    /// One more window of a program.
    fn another(&mut self, i: usize, w: What) {
        let What::App(id) = &w else { return };
        self.fold_now();
        if let Some(d) = self.dresses.get_mut(i).and_then(|d| d.dock.as_mut()) {
            d.opens(&w);
        }
        let file = self.desk.programs.get(id).and_then(|p| p.file.clone());
        let id = id.clone();
        away(move || {
            let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
            let done = apps::launch(&id, file.as_deref());
            log(&format!("open {id}: {done}"));
        });
    }

    /// Opens or closes the menu of ours over a dock, or over the end of a monitor that has none.
    fn open_start(&mut self, i: Option<usize>, monitor: Option<&soleira_glass::monitor::Monitor>) -> bool {
        let (handle, side, at) = match (i.map(|i| &self.dresses[i]), monitor) {
            (Some(d), _) => {
                let mut b = d.stands().first().copied().unwrap_or(d.bar.rect);
                if let Some(home) = d.dock.as_ref().map(|x| x.home()) {
                    let r = d.rest();
                    b = RECT { left: r.left + home[0] as i32, top: r.top + home[1] as i32, right: r.left + home[2] as i32, bottom: r.top + home[3] as i32 };
                }
                let mid = ((b.left + b.right) / 2, (b.top + b.bottom) / 2);
                let at = match d.side {
                    bars::Side::Bottom => (mid.0, b.top),
                    bars::Side::Top => (mid.0, b.bottom),
                    bars::Side::Left => (b.right, mid.1),
                    bars::Side::Right => (b.left, mid.1),
                };
                (d.monitor.handle, d.side, at)
            }
            (_, Some(m)) => (m.handle, bars::Side::Bottom, ((m.rect.left + m.rect.right) / 2, m.rect.bottom)),
            _ => return false,
        };
        let was = crate::menu::shown();
        let open = crate::menu::call(handle.0 as isize, side, at.0, at.1);
        log(&format!("Start over {at:?}: {open}"));
        if !open {
            // it is not there: the one of Windows opens this time, and ours comes back for the next
            self.desk.hire();
        }
        self.desk.start = i.map(|i| self.dresses[i].bar.hwnd.0 as isize).filter(|_| open);
        // with it there already, this closes it
        self.desk.called = (!was).then(Instant::now);
        self.after(Later::Tuck, 0);
        open
    }
    /// The key of Windows was pressed alone, and the menu of Windows did not open.
    pub fn start_by_key(&mut self) {
        let front = unsafe { windows::Win32::Graphics::Gdi::MonitorFromWindow(GetForegroundWindow(), windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST) };
        let i = self.dresses.iter().position(|d| d.monitor.handle == front);
        self.fold_now();
        let m = self.monitors.iter().find(|m| m.handle == front).cloned();
        if !self.open_start(i, m.as_ref()) {
            let bar = self.dresses.first().map_or(0, |d| d.bar.hwnd.0 as isize);
            let _ = unsafe { PostMessageW(Some(HWND(bar as _)), WM_SYSCOMMAND, WPARAM(SC_TASKLIST as usize), LPARAM(0)) };
        }
    }

    fn ask_menu(&mut self, bar: isize, w: What) {
        crate::menu::shut();
        match w {
            What::Start => {
                self.fold_now();
                press(&[VK_LWIN, VK_X]);
            }
            What::App(id) => {
                self.fold_now();
                self.desk.menu = Some((bar, What::App(id.clone())));
                let mouth = self.ears.mouth.clone();
                away(move || {
                    let j = jump::of(&id);
                    mouth.say(Event::Jump(id, j));
                });
                // a program with a slow list does not hold its menu
                self.after(Later::Menu, 350);
            }
            w => self.show(bar, w, Show::Menu(Jump::default())),
        }
    }
    /// Shows what one thing of Windows may look like. The pictures are made on the way.
    pub fn ask_looks(&mut self, bar: isize, k: Kind) {
        let Some(d) = self.dresses.iter().find(|d| d.bar.hwnd.0 as isize == bar) else { return };
        let (side, light, accent, full, glass) = ((44.0 * d.monitor.scale).round() as u32, self.around.light, self.around.accent, self.desk.shop.full, self.config.dock.looks().glass);
        self.desk.looking = bar;
        let mouth = self.ears.mouth.clone();
        away(move || mouth.say(Event::Gallery(k, side, census::gallery(k, side, light, accent, full, glass))));
    }
    pub fn gallery(&mut self, k: Kind, side: u32, list: Vec<(Option<&'static str>, Vec<u8>)>) {
        let Some(ink) = &self.desk.shop.ink else { return };
        let list = list.into_iter().filter_map(|(n, bits)| Some((n, ink.picture(side + 2 * margin(side), &bits).ok()?))).collect();
        self.desk.looks = Some((k, side, list));
        self.show_looks();
    }
    fn show_looks(&mut self) {
        let Some(k) = self.desk.looks.as_ref().map(|l| l.0) else { return };
        let bar = self.desk.looking;
        let w = match k {
            Kind::Start => What::Start,
            Kind::Trash => What::Trash,
            Kind::Files => What::App(EXPLORER.into()),
        };
        // the Explorer may not be on the dock
        let there = self.dresses.iter().any(|d| d.bar.hwnd.0 as isize == bar && d.seat(&w).is_some());
        self.show(bar, if there { w } else { What::Start }, Show::Looks);
    }
    pub fn jumped(&mut self, id: Option<String>, j: Jump) {
        if let Some((bar, w)) = self.desk.menu.take() {
            if id.is_some() && w != What::App(id.unwrap()) {
                self.desk.menu = Some((bar, w));
                return;
            }
            self.later.retain(|l| l.0 != Later::Menu);
            self.show(bar, w, Show::Menu(j));
        }
    }

    // ----------------------------------------------------------------------------------------------- the sheet

    fn fold(&mut self) {
        self.later.retain(|l| !matches!(l.0, Later::Tip | Later::Peek | Later::Fold));
        if let Some(s) = &mut self.desk.sheet {
            s.close();
        }
    }
    fn fold_now(&mut self) {
        self.fold();
        self.after(Later::Away, 400);
    }
    pub fn fold_later(&mut self) {
        if !self.desk.has_menu() {
            self.fold();
        }
    }

    fn show(&mut self, bar: isize, w: What, how: Show) {
        let Some(d) = self.dresses.iter().find(|d| d.bar.hwnd.0 as isize == bar && d.docked()) else { return };
        let Some(ink) = &self.desk.shop.ink else { return };
        let Some(board) = d.board() else { return };
        let seat = d.seat(&w).unwrap_or_else(|| {
            // the empty part: where the pointer is
            let mut p = POINT::default();
            let _ = unsafe { GetCursorPos(&mut p) };
            [p.x as f32, board[1], p.x as f32, board[3]]
        });
        let reach = d.dock.as_ref().map_or(0.0, |x| x.reach()) * d.monitor.scale;
        let programs = &self.desk.programs;
        let (lang, pinned) = (self.lang, |id: &str| self.pinned(id));
        let rest: Vec<&Found> = d.dock.iter().flat_map(|x| x.rest.iter()).filter_map(|id| programs.get(id)).collect();
        let picked = self.config.dock.looks();
        let content = match &w {
            _ if matches!(how, Show::Looks) => {
                let Some((k, side, list)) = &self.desk.looks else { return };
                Sheet::looks(lang, *k, *side, list, picked.get(*k))
            }
            What::App(id) => {
                let Some(p) = programs.get(id) else { return };
                match &how {
                    Show::Windows if p.windows.is_empty() => Sheet::tip(&p.name),
                    Show::Tip => Sheet::tip(&p.name),
                    Show::Windows => Sheet::windows(p),
                    Show::Menu(j) => Sheet::program(lang, p, j, pinned(id)),
                    Show::Looks => return,
                }
            }
            What::Start => Sheet::tip(lang.start()),
            What::Trash if matches!(how, Show::Menu(_)) => Sheet::trash(lang, self.desk.shop.full),
            What::Trash => Sheet::tip(lang.trash()),
            What::More if matches!(how, Show::Menu(_)) => Sheet::others(&rest),
            What::More => Sheet::tip(lang.more()),
            What::Line => Sheet::dock(lang, self.desk.hides, self.config.dock.over(), self.config.dock.only_covering, self.config.start.own, self.config.dock.looks().glass),
        };
        let fits = self.desk.sheet.as_ref().is_some_and(|s| s.fits(d, self.around.light));
        if !fits {
            self.desk.sheet = Sheet::new(&self.comp, d, &self.around, reach).inspect_err(|e| log(&format!("no sheet: {e}"))).ok();
        }
        if let Some(s) = &mut self.desk.sheet
            && let Err(e) = s.show(ink, bar, w, how, content, seat)
        {
            log(&format!("the sheet was not drawn: {e}"));
        }
    }

    fn touch_sheet(&mut self, t: Touch, menu: bool) {
        let Some(s) = &mut self.desk.sheet else { return };
        match t {
            Touch::Move(x, y) => {
                self.later.retain(|l| !matches!(l.0, Later::Fold | Later::Away | Later::Tip | Later::Peek));
                s.point(Some((x, y)));
            }
            Touch::Leave => {
                s.point(None);
                if !menu {
                    self.after(Later::Fold, GRACE);
                }
            }
            Touch::Up(b, x, y) => {
                let act = s.at(x, y, b == Button::Middle);
                if let Some(a) = act {
                    self.act(a);
                }
            }
            Touch::Key(k) => {
                if let Some(a) = s.key(VIRTUAL_KEY(k)) {
                    self.act(a);
                }
            }
            Touch::Blur if menu => self.fold_now(),
            _ => {}
        }
    }

    fn act(&mut self, a: Act) {
        log(&format!("picked {a:?}"));
        if !matches!(a, Act::Close(_) | Act::Looks(_) | Act::Look(..)) {
            self.fold_now();
        }
        match a {
            Act::Leave => {}
            Act::Window(h) => apps::activate(h),
            Act::Close(h) => away(move || {
                apps::close(h);
            }),
            Act::CloseAll(id) => {
                let list: Vec<isize> = self.desk.programs.get(&id).map(|p| p.windows.iter().map(|w| w.hwnd).collect()).unwrap_or_default();
                away(move || list.into_iter().for_each(|h| { apps::close(h); }));
            }
            Act::Open(e) => away(move || {
                let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
                let done = apps::start(&e.file, &e.with, Some(&e.from).filter(|f| !f.is_empty()).map(String::as_str));
                log(&format!("open {}: {done}", e.name));
            }),
            Act::New(id) => {
                let i = self.dresses.iter().position(|d| Some(d.bar.hwnd.0 as isize) == self.desk.sheet.as_ref().and_then(Sheet::of).map(|x| x.0)).unwrap_or(0);
                self.another(i, What::App(id));
            }
            Act::Program(id) => {
                let i = self.dresses.iter().position(|d| d.docked()).unwrap_or(0);
                self.click(i, What::App(id));
            }
            Act::Pin(id, on) => self.pin(&id, on),
            Act::OpenTrash => self.click(0, What::Trash),
            Act::EmptyTrash => {
                let mouth = self.ears.mouth.clone();
                // Windows asks before, as always
                away(move || {
                    let _ = unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), 0) };
                    mouth.say(Event::Trash);
                });
            }
            Act::Looks(k) => {
                if let Some((bar, _)) = self.desk.sheet.as_ref().and_then(Sheet::of) {
                    self.ask_looks(bar, k);
                }
            }
            // it stays open: the person may want to see another
            Act::Look(k, name) => {
                self.config.dock.wear(k, name);
                self.config.save();
                self.serve();
                self.show_looks();
            }
            Act::Over(on) => {
                self.config.dock.over = Some(on);
                if on {
                    self.config.dock.hide = self.config.dock.hide.map(|_| false);
                }
                self.config.save();
                self.settle();
            }
            Act::Glass(on) => {
                self.config.dock.glass = Some(on);
                self.config.save();
                self.after(Later::Refresh, 0);
            }
            Act::Covering(on) => {
                self.config.dock.only_covering = on;
                self.config.save();
                self.tuck();
            }
            Act::Start(on) => {
                self.config.start.own = on;
                self.config.save();
                self.after(Later::Refresh, 0);
            }
            Act::Hide(on) => {
                self.config.dock.hide = Some(on);
                self.config.save();
                self.settle();
            }
        }
    }
}

fn hand_is_on(d: &crate::dress::Dress) -> bool {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    d.hand.as_ref().is_some_and(|h| unsafe { WindowFromPoint(p) } == h.hwnd)
}

/// To the Recycle Bin, where they can be taken back from. Windows asks when it cannot keep one of them.
fn throw_away(files: &[String]) {
    let mut from: Vec<u16> = files.iter().flat_map(|f| f.encode_utf16().chain([0])).collect();
    from.push(0);
    let mut op = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(from.as_ptr()), fFlags: (FOF_ALLOWUNDO.0 | FOF_WANTNUKEWARNING.0) as u16, ..Default::default() };
    let done = unsafe { SHFileOperationW(&mut op) };
    log(&format!("{} files to the bin: {done}", files.len()));
}
