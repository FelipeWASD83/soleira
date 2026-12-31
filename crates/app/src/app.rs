//! The program: listens, decides, moves what has to move, and sleeps the rest of the time.
use crate::around;
use crate::card;
use crate::config::{Brake, Config, Look, name_of};
use crate::keys;
use crate::mine::Pick;
use crate::preview;
use crate::desk::Desk;
use crate::dress::Dress;
use crate::ears::{Ears, Event, pump};
use crate::guard;
use crate::palette::Palette;
use crate::scene::{Scene, Settle, worn};
use crate::song::Song;
use crate::style::{Around, Color, OWN, Style};
use crate::tray::{Choice, Facts, Seat, Tray};
use crate::words::Lang;
use soleira_glass::card::Card;
use soleira_glass::gpu::lost;
use soleira_glass::monitor::{self, Monitor};
use soleira_shell::bars::{self, Bar, Side, home};
use crate::works::Job;
use soleira_shell::jump::Jump;
use soleira_shell::paper;
use soleira_shell::parts::{self, Parts};
use soleira_shell::tap::{BARE, SCAN, Tap};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Display::DisplayInformation;
use windows::System::DispatcherQueueController;
use windows::UI::Composition::Compositor;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::Threading::*;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// windows.graphics.display.interop.h, not in the metadata.
#[interface("7449121c-382b-4705-8da7-a795ba482013")]
unsafe trait IDisplayInformationStaticsInterop: IUnknown {
    // the three of IInspectable, never called
    fn GetIids(&self) -> HRESULT;
    fn GetRuntimeClassName(&self) -> HRESULT;
    fn GetTrustLevel(&self) -> HRESULT;
    fn GetForWindow(&self, window: HWND, id: *const GUID, out: *mut *mut std::ffi::c_void) -> HRESULT;
    fn GetForMonitor(&self, monitor: isize, id: *const GUID, out: *mut *mut std::ffi::c_void) -> HRESULT;
}

pub const QUIT: PCWSTR = w!("Local\\Soleira.Quit");
pub const RELOAD: PCWSTR = w!("Local\\Soleira.Reload");
pub const SHOW: PCWSTR = w!("Local\\Soleira.Show");
/// Only for the batteries, and only with a diary: acts as if the graphics card had gone away.
const LOSE: PCWSTR = w!("Local\\Soleira.Lose");

/// Between two readings of the buttons, in milliseconds. It grows while nothing changes: some titles never rest.
const LULL: u64 = 180;
/// How long a style stays as it is after somebody changed it, whatever is against the bar.
const SHOWN: Duration = Duration::from_millis(4000);
/// How long a dock takes to go away when the bar of Windows comes back.
const LEAVE: Duration = Duration::from_millis(130);
/// Between two looks at a wallpaper that moves, in milliseconds. One that does not move is looked at only when it changes.
const PAPER: u64 = 20_000;
/// A wallpaper that moves came black: when to look again, and for how long it has to be black to be believed.
const AGAIN: u64 = 5_000;
const BLACK: Duration = Duration::from_secs(60);
/// How often a color that changes slowly is drawn.
const FADE: f32 = 30.0;
/// The diary tells of what takes longer than this.
const SLOW: Duration = Duration::from_millis(50);

/// Things to look at soon, but not at once: Windows changes many things together and says each one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Later {
    Refresh,
    Buttons,
    Order,
    Tap,
    Proven,
    Glass,
    Census,
    /// what the pointer rests on: its name, its windows; and closing them
    Tip,
    Peek,
    Fold,
    /// the dock may go with its bar
    Away,
    /// the menu does not wait for more
    Menu,
    /// what is held over a program brings it to the front
    Spring,
    /// what was let go outside has faded
    Float,
    /// where the keyboard is on the bar
    Focus,
    /// the shape of the bars, after one came back
    Again,
    /// the dresses that were taken off go away
    Shed,
    /// what the person is doing on each monitor
    Scene,
    /// whether a dock that floats has to get out of the way, or to come back
    Tuck,
    /// the colors of the wallpaper
    Paper,
    /// what was changed was seen enough
    Dressed,
    /// the window that is trying a style may have ended
    Trying,
}

fn scene_of(bar: &Bar, m: &Monitor, list: &[bars::Near], panel: Option<HMONITOR>) -> Scene {
    if panel == Some(m.handle) {
        Scene::Panel
    } else if bars::against(list, &home(&bar.rect, &m.rect), Side::of(&bar.rect, &m.rect), m.handle) {
        Scene::Window
    } else {
        Scene::Free
    }
}

/// The piece inside the Explorer.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Piece {
    Out,
    /// a thread is asking since then; the answer may take as long as the Explorer is frozen
    Asked(Instant),
    In,
}

pub struct App {
    pub config: Config,
    pub lang: Lang,
    pub ears: Ears,
    pub comp: Compositor,
    pub desk: Desk,
    _queue: DispatcherQueueController,
    tray: Tray,
    tap: Tap,
    piece: Piece,
    /// what it was last told about the corner of the clock
    arranged: (u32, Vec<soleira_shell::tap::Corner>),
    /// the Explorer that the piece was put into
    entered: Option<u32>,
    /// how many times in a row the bar was not what is known
    strange: u32,
    explorer: Option<(u32, HANDLE)>,
    guard: Option<std::process::Child>,
    pub dresses: Vec<Dress>,
    leaving: Vec<Dress>,
    pub monitors: Vec<Monitor>,
    colors: Vec<DisplayInformation>,
    /// what is going on over each bar
    pub scenes: HashMap<isize, Settle>,
    /// whether a window fills the monitor of each bar
    pub fills: HashMap<isize, Settle>,
    papers: HashMap<isize, Palette>,
    /// since when a wallpaper that moves comes black, or does not come
    blank: HashMap<isize, Instant>,
    /// somebody went to look at the wallpaper, and when
    painting: Option<Instant>,
    /// some style wears the colors of the wallpaper
    wanted: bool,
    /// Windows tells when the wallpaper changes
    papered: bool,
    /// listens to what is playing, only while some style wants it
    player: Option<Song>,
    song: Option<Palette>,
    cards: Vec<Card>,
    /// the ones that a thread is making ready
    coming: Vec<LUID>,
    pub around: Around,
    /// when the window last changed something
    changed: Option<Instant>,
    pub calm: bool,
    awake: bool,
    pub later: Vec<(Later, Instant)>,
    /// readings of the bars that did not come back yet, when the last ones left, and how long to wait for the next
    reading: usize,
    read: Instant,
    lull: u64,
    signals: [HANDLE; 4],
    /// the shortcuts of the styles, in the order of their ids, and the ones that other programs have
    armed: Vec<(String, keys::Key)>,
    refused: Vec<String>,
    timer: HANDLE,
    build: String,
}

fn log(what: &str) {
    crate::log(what)
}

impl App {
    pub fn new(config: Config) -> Result<App> {
        unsafe {
            // files can be dropped on the dock, and that needs more than COM
            OleInitialize(None)?;
            let queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE })?;
            let ears = Ears::new()?;
            let lang = Lang::of(&config.lang);
            let mouth = ears.mouth.clone();
            let tray = Tray::new(Facts { lang, on: config.on, same: config.same, key: true, dock: false, seats: vec![], favorites: vec![] }, move |c| mouth.say(Event::Pick(c)));
            let comp = Compositor::new()?;
            Ok(App {
                lang,
                config,
                desk: Desk::new(&comp, ears.mouth.clone()),
                ears,
                comp,
                _queue: queue,
                tray,
                tap: Tap::new()?,
                piece: Piece::Out,
                arranged: Default::default(),
                entered: None,
                strange: 0,
                explorer: None,
                guard: None,
                dresses: vec![],
                leaving: vec![],
                monitors: vec![],
                colors: vec![],
                scenes: HashMap::new(),
                fills: HashMap::new(),
                papers: HashMap::new(),
                blank: HashMap::new(),
                painting: None,
                wanted: false,
                papered: false,
                player: None,
                song: None,
                cards: vec![],
                coming: vec![],
                around: around::look(),
                changed: None,
                calm: around::calm(),
                awake: true,
                later: vec![],
                reading: 0,
                read: Instant::now(),
                lull: LULL,
                signals: [CreateEventW(None, false, false, QUIT)?, CreateEventW(None, false, false, RELOAD)?, CreateEventW(None, false, false, SHOW)?, CreateEventW(None, false, false, guard::NO_KEY)?],
                timer: CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0)?,
                build: around::build(),
                armed: vec![],
                refused: vec![],
            })
        }
    }

    // --------------------------------------------------------------------------------------------- on and off

    fn wants(&self) -> bool {
        self.config.on && !around::high_contrast()
    }
    /// Dresses the bars. `chosen`: the person asked now, so an old reason for being off is forgotten.
    pub fn start(&mut self, chosen: bool) {
        if chosen {
            self.config.on = true;
            self.config.brake = None;
            self.config.save();
        }
        if let Some(b) = self.config.brake {
            let text = if b == Brake::Falls { self.lang.braked_falls() } else { self.lang.braked_new() };
            self.tray.tell(self.lang.braked(), text);
        }
        while self.wants() && !guard::processes("TranslucentTB.exe").is_empty() {
            log("TranslucentTB is on");
            if !crate::ask_about_the_other(self.lang) {
                self.config.on = false;
                self.config.save();
            }
        }
        self.strange = 0;
        self.arm();
        self.refresh();
        self.tell();
    }
    fn watch(&mut self) {
        let alive = self.guard.as_mut().is_some_and(|g| matches!(g.try_wait(), Ok(None)));
        if !alive {
            let careful = !around::checked(&self.build) && !self.config.proven.contains(&self.build);
            self.guard = guard::launch(&["--guard", &std::process::id().to_string(), if careful { "1" } else { "0" }]);
            if careful {
                log("this Windows is new here: careful");
                self.after(Later::Proven, guard::TRIAL.as_millis() as u64 + 2000);
            }
        }
    }
    /// The bar of Windows comes back, and only then what was behind it goes away. A dock is not behind it: it goes away
    /// before the buttons of Windows come back to where it is.
    fn undress(&mut self) {
        self.desk.sheet = None;
        if self.piece != Piece::Out {
            let turn = self.tap.ask(0);
            let back = self.tap.answer(turn, Duration::from_millis(1500));
            log(&format!("given back: {back:?}"));
            self.piece = Piece::Out;
        }
        if self.dresses.iter().any(Dress::docked) {
            let time = if self.calm { Duration::ZERO } else { LEAVE };
            let docks = || self.dresses.iter().filter(|d| d.docked());
            if !time.is_zero() {
                docks().for_each(|d| d.fade(time));
                // the compositor only hears of it when this thread takes its messages
                let until = Instant::now() + time;
                while Instant::now() < until {
                    pump();
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
            docks().for_each(Dress::vanish);
        }
        self.give_back();
        self.dresses.clear();
        self.cards.clear();
        self.scenes.clear();
        self.fills.clear();
        (self.player, self.song) = (None, None);
        self.later.clear();
        if let Some(mut g) = self.guard.take() {
            let _ = g.kill();
        }
    }

    // ------------------------------------------------------------------------------------- what there is to wear

    pub fn after(&mut self, what: Later, ms: u64) {
        let at = Instant::now() + Duration::from_millis(ms);
        match self.later.iter_mut().find(|x| x.0 == what) {
            // the glass is asked for as soon as the first one can have it; the others wait for the noise to end
            Some(x) if matches!(what, Later::Glass | Later::Buttons | Later::Census | Later::Scene | Later::Paper) => x.1 = x.1.min(at),
            Some(x) => x.1 = at,
            None => self.later.push((what, at)),
        }
    }

    /// Looks at everything again: monitors, bars, theme, choices. Safe to call at any time.
    fn refresh(&mut self) {
        self.around = around::look();
        self.calm = around::calm();
        let own = self.wants() && self.config.start.own;
        crate::win_key::listen(own && self.config.start.key, &self.ears.mouth);
        if own { self.desk.hire() } else { self.desk.dismiss() }
        if !self.wants() {
            self.undress();
            return self.tell();
        }
        self.watch();
        let pid = bars::explorer();
        if self.explorer.map(|e| e.0) != pid {
            self.leave_explorer();
            if let Some(p) = pid
                && let Ok(h) = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, p) }
            {
                log(&format!("explorer {p}"));
                self.explorer = Some((p, h));
                self.ears.listen_to(p);
            }
        }
        if self.explorer.is_none() {
            return self.after(Later::Refresh, 400);
        }
        self.monitors = monitor::all();
        self.config.adopt(&self.monitors, self.lang);
        self.follow_colors();
        let mut old = std::mem::take(&mut self.dresses);
        let mut fresh = false;
        self.papers.retain(|h, _| self.monitors.iter().any(|m| m.handle.0 as isize == *h));
        self.blank.retain(|h, _| self.monitors.iter().any(|m| m.handle.0 as isize == *h));
        for bar in bars::all() {
            let Some(m) = self.monitors.iter().find(|m| m.handle == bar.monitor).cloned() else { continue };
            let scene = self.scenes.entry(bar.hwnd.0 as isize).or_insert_with(|| {
                let first = scene_of(&bar, &m, &bars::windows(), bars::panel());
                log(&format!("{}: {first:?}", m.name));
                Settle::now(first)
            }).now;
            let look = self.config.look_of(&m, &self.monitors);
            let (style, adjust) = worn(&look, self.as_worn(&look, scene), self.around.light);
            let around = self.around_of(&m);
            let known = old.iter().position(|d| d.bar.hwnd == bar.hwnd);
            let mut dress = match known {
                Some(i) if old[i].fits(&bar, &m, &self.around, style) => {
                    let mut d = old.swap_remove(i);
                    if d.bar.rect != bar.rect {
                        d.follow(bar.rect);
                    }
                    d.wear(style, adjust, around);
                    d
                }
                _ => match Dress::new(&self.comp, bar, &m, style, adjust, around) {
                    Ok(mut d) => {
                        fresh = true;
                        log(&format!("dressed {m:?} side {:?} with {}", d.side, name_of(style)));
                        if let Some(i) = known {
                            // the parts are still right, or nearly: better than one block for an instant
                            if m.scale == old[i].monitor.scale && bar.rect == old[i].bar.rect {
                                if style.dock() == old[i].style.dock() {
                                    d.stays(&old[i]);
                                    d.know(old[i].parts.clone());
                                    d.land();
                                } else {
                                    d.inherit(&old[i]);
                                }
                            }
                        }
                        d
                    }
                    Err(e) => {
                        log(&format!("could not dress {m:?}: {e}"));
                        self.after(Later::Refresh, 2000);
                        continue;
                    }
                },
            };
            if dress.bare != (self.piece == Piece::In) {
                dress.bare = self.piece == Piece::In;
                dress.aim();
            }
            self.dresses.push(dress);
        }
        self.desk.works.ask(Job::Look);
        // a new dress over a bar that is still cut
        for d in &mut self.dresses {
            if d.style.dock() && self.desk.is_cut(d.bar.hwnd.0 as isize) {
                d.trim(true);
            }
        }
        self.desk.reopen = true;
        self.serve();
        self.set_corners();
        // what is new is on the screen only with the next frame of Windows: gone before that, for an instant there was nothing
        if !old.is_empty() {
            self.leaving.append(&mut old);
            self.after(Later::Shed, 20);
        }
        self.config.save();
        if self.dresses.is_empty() {
            self.after(Later::Refresh, 500);
        }
        if fresh || self.piece == Piece::Out {
            self.ask_piece();
        }
        self.ask_bar();
        self.after(Later::Order, 0);
        // it may have been told to change with what goes on only now
        self.after(Later::Scene, 0);
        self.follow_sources();
        self.tell();
    }

    // ------------------------------------------------------------------------------- what goes on, and the colors

    /// Windows as it is, with the colors of one monitor.
    fn around_of(&self, m: &Monitor) -> Around {
        let light = self.around.light;
        Around { paper: self.papers.get(&(m.handle.0 as isize)).map(|p| p.pair(light)), song: self.song.map(|p| p.pair(light)), ..self.around }
    }
    /// The scene as far as the clothes go. While somebody changes a style it is seen as it is, and not as what it becomes against
    /// a window: the numbers of glass do nothing in frost. A dock that floats has nothing against it either.
    fn as_worn(&self, look: &Look, scene: Scene) -> Scene {
        let trying = self.config.preview || self.changed.is_some_and(|t| t.elapsed() < SHOWN);
        let floats = look.style.dock() && self.config.dock.over() && !self.desk.hides;
        let asked = look.when.get(&name_of(look.style)).is_some_and(|w| w.window.is_some());
        if scene == Scene::Window && (trying || floats && !asked) { Scene::Free } else { scene }
    }
    /// The same bars, in what they should be wearing now.
    fn change(&mut self) {
        for i in 0..self.dresses.len() {
            let m = self.dresses[i].monitor.clone();
            let scene = self.scenes.get(&(self.dresses[i].bar.hwnd.0 as isize)).map_or(Scene::Free, |s| s.now);
            let look = self.config.look_of(&m, &self.monitors);
            let (style, adjust) = worn(&look, self.as_worn(&look, scene), self.around.light);
            let around = self.around_of(&m);
            self.dresses[i].wear(style, adjust, around);
        }
        // the icons, the height and the corners of a dock are its own to change
        if self.dresses.iter().any(|d| d.dock.is_some()) {
            self.serve();
        }
        self.set_corners();
    }
    /// Is something against a bar? It is believed after it lasts, and never while a window is in the hand of somebody.
    fn scene(&mut self) {
        // a look that does not change has nothing to look for
        let moves: Vec<bool> = self.dresses.iter().map(|d| d.over || !d.covered && !self.config.look_of(&d.monitor, &self.monitors).steady).collect();
        if !moves.contains(&true) {
            crate::ears::follow_only(&[]);
            return;
        }
        let (now, list, panel, held) = (Instant::now(), bars::windows(), bars::panel(), bars::being_moved());
        if crate::ears::follow_only(&list.iter().map(|w| w.thread).collect::<Vec<_>>()) {
            self.after(Later::Scene, 60);
        }
        let mut changed = false;
        let mut next: Option<Duration> = held.then_some(Duration::from_millis(400));
        for (d, _) in self.dresses.iter().zip(moves).filter(|x| x.1) {
            let seen = scene_of(&d.bar, &d.monitor, &list, panel);
            let settle = self.scenes.entry(d.bar.hwnd.0 as isize).or_default();
            if held && seen != Scene::Panel && settle.now != Scene::Panel {
                continue;
            }
            if settle.see(seen, now) {
                changed = true;
                log(&format!("{}: {seen:?}", d.monitor.name));
            }
            next = [next, settle.wait(now)].into_iter().flatten().min();
            if d.over {
                let fills = bars::filled(&list, d.side, &d.monitor.rect, d.monitor.handle);
                let settle = self.fills.entry(d.bar.hwnd.0 as isize).or_default();
                settle.see(if seen == Scene::Panel { seen } else if fills { Scene::Window } else { Scene::Free }, now);
                next = [next, settle.wait(now)].into_iter().flatten().min();
            }
        }
        if changed {
            self.change();
        }
        self.tuck();
        if let Some(t) = next {
            self.after(Later::Scene, t.as_millis() as u64 + 1);
        }
    }
    /// The wallpaper and the music are followed only while some style wears them.
    fn follow_sources(&mut self) {
        let looks: Vec<_> = self.monitors.clone().iter().filter(|_| !self.dresses.is_empty()).map(|m| self.config.look_of(m, &self.monitors)).collect();
        let worn: Vec<_> = looks.iter().flat_map(|l| [Scene::Free, Scene::Window, Scene::Panel].map(|s| worn(l, s, false))).collect();
        self.wanted = worn.iter().any(|(s, a)| a.color.or((*s == Style::Color).then_some(OWN)) == Some(Color::Wallpaper));
        if self.wanted {
            if !self.papered {
                self.papered = true;
                let mouth = self.ears.mouth.clone();
                paper::watch(move || {
                    mouth.say(Event::Paper);
                    true
                });
            }
            if self.monitors.iter().any(|m| !self.papers.contains_key(&(m.handle.0 as isize))) {
                self.after(Later::Paper, 0);
            }
        } else {
            self.papers.clear();
            self.later.retain(|x| x.0 != Later::Paper);
        }
        let music = worn.iter().any(|(_, a)| a.music == Some(true));
        if !music {
            (self.player, self.song) = (None, None);
        } else if self.player.is_none() {
            self.player = Some(Song::new(self.ears.mouth.clone()));
        }
    }
    /// Reading the wallpaper takes some frames, and waits for the Explorer: on a thread.
    fn ask_paper(&mut self) {
        if self.painting.is_some_and(|t| t.elapsed() < Duration::from_secs(30)) {
            return self.after(Later::Paper, 500);
        }
        // nobody would see the change: when the bar is back, it is asked again
        let places: Vec<(isize, RECT)> = self.dresses.iter().filter(|d| !d.covered).map(|d| (d.monitor.handle.0 as isize, d.monitor.rect)).collect();
        if places.is_empty() {
            return;
        }
        self.painting = Some(Instant::now());
        let mouth = self.ears.mouth.clone();
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let (all, moves) = paper::look(&places.iter().map(|p| p.1).collect::<Vec<_>>());
            mouth.say(Event::Papers(places.iter().zip(all).map(|(p, points)| (p.0, Palette::of(&points))).collect(), moves));
            CoUninitialize();
        });
    }
    fn painted(&mut self, all: Vec<(isize, Option<Palette>)>, moves: bool) {
        if let Some(t) = self.painting.take() {
            log(&format!("the wallpaper was read in {} ms, it moves: {moves}", t.elapsed().as_millis()));
        }
        if !self.wanted {
            return;
        }
        let (mut changed, mut again) = (false, false);
        for (m, p) in all {
            if moves && p.as_ref().is_none_or(Palette::blank) {
                let since = *self.blank.entry(m).or_insert_with(Instant::now);
                if since.elapsed() < BLACK {
                    again = true;
                    if self.papers.contains_key(&m) {
                        continue;
                    }
                }
            } else {
                self.blank.remove(&m);
            }
            let Some(p) = p else { continue };
            // a sea that moves is always the same sea
            if self.papers.get(&m).is_none_or(|old| old.differs(&p)) {
                log(&format!("colors of the wallpaper: {p:?}"));
                self.papers.insert(m, p);
                changed = true;
            }
        }
        if changed {
            self.change();
        }
        if moves {
            self.after(Later::Paper, if again { AGAIN } else { PAPER });
        }
    }

    /// HDR turned on or off, or the light of white changed: only this one tells.
    fn follow_colors(&mut self) {
        self.colors.clear();
        let Ok(from) = factory::<DisplayInformation, IDisplayInformationStaticsInterop>() else { return };
        for m in &self.monitors {
            let mut d: Option<DisplayInformation> = None;
            let _ = unsafe { from.GetForMonitor(m.handle.0 as isize, &DisplayInformation::IID, &mut d as *mut _ as _) };
            let Some(d) = d else { continue };
            let mouth = self.ears.mouth.clone();
            if d.AdvancedColorInfoChanged(&TypedEventHandler::<DisplayInformation, IInspectable>::new(move |_, _| {
                mouth.say(Event::Display);
                Ok(())
            }))
            .is_ok()
            {
                self.colors.push(d);
            }
        }
    }

    /// The Explorer ended, or another one took its place: nothing of ours may stay without a bar over it.
    fn leave_explorer(&mut self) {
        if let Some((p, h)) = self.explorer.take() {
            log(&format!("explorer {p} is gone"));
            let _ = unsafe { CloseHandle(h) };
            self.ears.deaf();
            self.dresses.clear();
            self.scenes.clear();
            self.fills.clear();
            self.desk.forget_bars();
        }
        self.piece = Piece::Out;
    }

    /// Enters the Explorer, or asks the piece that is already there to look for the bars again.
    fn ask_piece(&mut self) {
        if matches!(self.piece, Piece::Asked(t) if t.elapsed() < Duration::from_secs(20)) {
            return self.after(Later::Tap, 700);
        }
        let Some((pid, _)) = self.explorer else { return };
        let (tap, mouth, inside) = (self.tap, self.ears.mouth.clone(), self.entered == Some(pid) && self.tap.look().alive != 0);
        let dll = std::env::current_exe().unwrap_or_default().with_file_name("soleira_tap.dll").to_string_lossy().into_owned();
        self.piece = Piece::Asked(Instant::now());
        let (hidden, corners) = self.corners();
        if inside {
            tap.arrange(hidden, &corners);
        }
        self.arranged = (hidden, corners.clone());
        // one that is there and only took long is asked again, and nobody knocks while it is awake
        self.entered = Some(pid);
        std::thread::spawn(move || {
            let turn = if inside {
                tap.ask(BARE | SCAN)
            } else {
                if let Err(e) = tap.enter(pid, &dll, hidden, &corners) {
                    return mouth.say(Event::Tap(Err(e.to_string())));
                }
                1
            };
            mouth.say(Event::Tap(tap.answer(turn, Duration::from_secs(8)).ok_or_else(|| "no answer".to_string())));
        });
    }
    /// The corner of the clock of every bar, as it should be.
    fn corners(&mut self) -> (u32, Vec<soleira_shell::tap::Corner>) {
        let two = self.config.corner.two();
        (self.config.corner.hidden(), self.dresses.iter_mut().map(|d| d.corner(two)).collect())
    }
    /// Tells the piece when something of that changed. While it was asked for something else, that question goes first.
    fn set_corners(&mut self) {
        if self.piece != Piece::In {
            return;
        }
        let now = self.corners();
        if now != self.arranged {
            if crate::noisy() {
                log(&format!("the corner: {now:?}"));
            }
            self.tap.arrange(now.0, &now.1);
            self.tap.ask(BARE);
            self.arranged = now;
            self.lull = LULL;
            self.after(Later::Buttons, 60);
        }
        for d in &mut self.dresses {
            let c = d.bar.rect;
            d.shifted(self.tap.placed((c.right - c.left) as u32, (c.bottom - c.top) as u32).unwrap_or(0.0));
        }
    }
    fn piece_answered(&mut self, answer: std::result::Result<soleira_shell::tap::Page, String>) {
        if !matches!(self.piece, Piece::Asked(_)) {
            return;
        }
        // each bar has two backgrounds; one that was not found would be half a style
        let good = matches!(&answer, Ok(p) if p.bare as usize >= self.dresses.len().max(1) && p.bare == p.found);
        log(&format!("the piece: {answer:?}, good {good}"));
        self.after(Later::Buttons, 0);
        if good {
            self.piece = Piece::In;
            self.strange = 0;
            for d in &mut self.dresses {
                if !d.bare {
                    d.bare = true;
                    d.aim();
                }
            }
            self.serve();
            self.set_corners();
            return self.after(Later::Glass, 0);
        }
        self.piece = if answer.is_ok() { Piece::In } else { Piece::Out };
        self.strange += 1;
        if self.strange < 6 {
            return self.after(Later::Tap, 400 * self.strange as u64);
        }
        self.config.on = false;
        self.undress();
        self.config.save();
        self.tray.tell(self.lang.strange(), self.lang.strange_more());
        self.tell();
    }

    fn look_soon(&mut self) {
        let next = self.read + Duration::from_millis(self.lull);
        self.after(Later::Buttons, (next.saturating_duration_since(Instant::now()).as_millis() as u64).max(16));
    }
    /// What the bar has. A question that arrives while the piece goes into the Explorer is lost, and Windows takes half a
    /// minute to notice: one waits for the other.
    fn ask_bar(&mut self) {
        let apart = !matches!(self.piece, Piece::Asked(t) if t.elapsed() < Duration::from_millis(1200));
        self.ask_census(apart);
        if apart {
            self.ask_parts();
        } else {
            self.after(Later::Buttons, 300);
        }
    }
    /// A dress that does not know yet what its bar has.
    fn blind(&self, d: &Dress) -> bool {
        d.parts == Parts::default() && !bars::away(&d.bar.rect, &d.monitor.rect)
    }
    fn ask_parts(&mut self) {
        // a frozen Explorer keeps the ones that left; there is no use in sending more
        let blind = self.dresses.iter().any(|d| self.blind(d));
        if self.reading > 0 && self.read.elapsed() < Duration::from_secs(if blind { 2 } else { 15 }) {
            return self.after(Later::Buttons, 100);
        }
        if blind {
            self.after(Later::Buttons, 2000);
        }
        (self.reading, self.read) = (self.dresses.len(), Instant::now());
        for d in &self.dresses {
            let (bar, monitor, mouth, apart) = (d.bar.hwnd.0 as isize, d.monitor.rect, self.ears.mouth.clone(), (48.0 * d.monitor.scale) as i32);
            std::thread::spawn(move || unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                mouth.say(Event::Parts(bar, Parts::read(HWND(bar as _), &monitor, apart)));
                CoUninitialize();
            });
        }
    }

    /// What is over what: the glass goes back behind its bar, and sleeps when a game covers it.
    fn order(&mut self) {
        let awake = self.awake;
        let mut turned = None;
        let mut woke = false;
        for d in &mut self.dresses {
            d.keep_place();
            let covered = !awake || d.gone() || bars::covered(d.bar.hwnd);
            let secret = d.style.glass() && !covered && bars::secret_near(&d.place());
            if covered != d.covered {
                turned = Some(d.gone());
                woke |= !covered;
                log(&format!("{}: {}", d.monitor.name, if covered { "covered, asleep" } else { "awake" }));
                if covered && crate::noisy() {
                    log(&format!("over it: {}, gone {}, awake {awake}", bars::cover(d.bar.hwnd), d.gone()));
                }
            }
            let gpu = self.cards.iter().map(|c| &c.gpu).find(|g| g.luid == d.monitor.luid);
            d.attend(gpu, covered, secret, &self.ears.mouth);
        }
        if woke {
            self.after(Later::Scene, 0);
            if self.wanted {
                self.after(Later::Paper, 300);
            }
        }
        match turned {
            Some(true) => self.cut_again(),
            Some(false) if self.desk.hides => self.after(Later::Again, 900),
            _ => {}
        }
        self.after(Later::Glass, 0);
    }

    /// Gives glass to who should have it, and lets the card go when nobody has.
    fn glass(&mut self) {
        let mut next: Option<Instant> = None;
        // opening the eyes takes tens of milliseconds, the length of many frames: never while something moves. The loop comes back
        // here when all is still.
        let still = !self.dresses.iter().any(|d| d.moving() && !d.fading && !d.covered);
        for d in &mut self.dresses {
            if d.lacks_glass() {
                let luid = d.monitor.luid;
                let Some(gpu) = self.cards.iter().map(|c| &c.gpu).find(|g| g.luid == luid) else {
                    if !self.coming.contains(&luid) {
                        self.coming.push(luid);
                        card::prepare(&d.monitor, self.ears.mouth.clone());
                    }
                    continue;
                };
                if !still {
                    continue;
                }
                if let Err(e) = d.glaze(gpu, &self.ears.mouth) {
                    log(&format!("no glass on {}: {e}", d.monitor.name));
                    d.break_glass();
                }
            }
            if let Some(t) = d.retry {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        self.cards.retain(|c| self.dresses.iter().any(|d| (d.has_glass() || d.lacks_glass()) && d.monitor.luid == c.gpu.luid));
        if let Some(t) = next {
            self.after(Later::Glass, t.saturating_duration_since(Instant::now()).as_millis() as u64 + 1);
        }
    }

    // ----------------------------------------------------------------------------------------- what people choose

    fn tell(&self) {
        let seats = if self.dresses.is_empty() && self.config.on { vec![] } else { self.monitors.iter().filter_map(|m| {
            let l = self.config.monitors.get(&m.id)?;
            let a = l.adjusted();
            let name = if m.label.is_empty() { self.lang.monitor() } else { &m.label };
            let label = if m.main { format!("{name} ({})", self.lang.main_monitor()) } else { name.to_string() };
            Some((!m.main, Seat { id: m.id.clone(), label, style: l.style, color: a.color, music: a.music == Some(true), changed: !a.untouched(), steady: l.steady, when: l.when.get(&name_of(l.style)).copied().unwrap_or_default() }))
        }).collect::<Vec<_>>() };
        let mut seats = seats;
        seats.sort_by_key(|s| s.0);
        let key = unsafe { WaitForSingleObject(self.signals[3], 0) } != WAIT_OBJECT_0;
        if !key {
            let _ = unsafe { SetEvent(self.signals[3]) };
        }
        self.tray.know(Facts { lang: self.lang, on: self.config.on, same: self.config.same, key, dock: self.dresses.iter().any(Dress::docked), seats: seats.into_iter().map(|s| s.1).collect(), favorites: self.favorites() });
    }
    fn favorites(&self) -> Vec<(Pick, String, String, bool)> {
        let c = &self.config;
        let now = self.monitors.iter().find(|m| m.main).and_then(|m| c.worn_on(m, &self.monitors));
        c.favorites.iter().filter_map(|n| {
            let p: Pick = n.parse().ok()?;
            Some((p, c.called(p, self.lang), c.keys.get(n).filter(|_| !self.refused.contains(n)).map(|k| keys::name(*k)).unwrap_or_default(), now == Some(p)))
        }).collect()
    }
    /// Asks Windows for the shortcuts of the styles, and says which ones somebody else has.
    fn arm(&mut self) {
        let want: Vec<(String, keys::Key)> = self.config.keys.iter().map(|(n, k)| (n.clone(), *k)).collect();
        if want == self.armed && self.refused.is_empty() {
            return;
        }
        let hwnd = self.ears.hwnd;
        (0..self.armed.len()).for_each(|i| keys::leave(hwnd, i as i32 + 1));
        let old = std::mem::take(&mut self.refused);
        for (i, (name, k)) in want.iter().enumerate() {
            if !keys::take(hwnd, i as i32 + 1, *k) {
                log(&format!("somebody has {} of {name}", keys::name(*k)));
                self.refused.push(name.clone());
            }
        }
        if let Some(n) = self.refused.iter().find(|n| !old.contains(n)) {
            let k = self.config.keys.get(n).copied().unwrap_or_default();
            self.tray.tell(self.lang.key_lost(), &format!("{}: {}", keys::name(k), self.lang.key_lost_more()));
        }
        self.armed = want;
        if self.refused != old {
            preview::refused(&self.refused);
        }
    }
    /// The monitor of the pointer: a style that was called with a shortcut goes there.
    fn pointed(&self) -> Option<&Monitor> {
        let mut p = Default::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        let (x, y) = (p.x, p.y);
        self.monitors.iter().find(|m| (m.rect.left..m.rect.right).contains(&x) && (m.rect.top..m.rect.bottom).contains(&y)).or_else(|| self.monitors.iter().find(|m| m.main))
    }
    fn pick(&mut self, p: Pick) {
        if self.monitors.is_empty() {
            self.monitors = monitor::all();
        }
        let on = self.pointed().map(|m| m.id.clone());
        let here = self.monitors.clone();
        self.config.wear(p, on.as_deref(), &here);
        self.config.save();
        if self.config.on { self.refresh() } else { self.start(true) }
    }
    /// The file changed, or the window is trying something.
    fn reload(&mut self) {
        let next = preview::read().unwrap_or_else(Config::load);
        if next.preview {
            self.after(Later::Trying, 1500);
        }
        let old = std::mem::replace(&mut self.config, next);
        if self.config.preview || self.config.monitors != old.monitors {
            self.changed = Some(Instant::now());
            self.after(Later::Dressed, SHOWN.as_millis() as u64 + 20);
        }
        self.lang = Lang::of(&self.config.lang);
        self.arm();
        let c = &self.config;
        if c.on && !old.on && !c.preview {
            // it may have to ask about another program first
            return self.start(true);
        }
        // the same bars in other numbers, as when a value is being dragged: nothing has to be looked at again
        let shapes = |c: &Config| c.monitors.iter().map(|(id, l)| (id.clone(), l.style)).collect::<Vec<_>>();
        if !self.dresses.is_empty() && c.on && old.on && c.same == old.same && c.dock == old.dock && c.start == old.start && shapes(c) == shapes(&old) {
            self.change();
            self.after(Later::Scene, 0);
            self.follow_sources();
            return self.tell();
        }
        self.refresh();
    }
    /// True to go on.
    fn choose(&mut self, c: Choice) -> bool {
        if self.config.preview {
            // what is chosen here is chosen, and what was being tried goes away
            preview::end();
            self.config = Config::load();
        }
        let (here, lang) = (self.monitors.clone(), self.lang);
        // over a ready style any of these makes a copy, and the ready one stays as it is
        let look = |c: &mut Config, id: &str, f: &dyn Fn(&mut Look)| c.tweak(&here, lang, |c| if let Some(l) = c.monitors.get_mut(id) { f(l) });
        match c {
            Choice::Quit => return false,
            Choice::Window => {
                guard::launch(&["--window"]);
                return true;
            }
            Choice::Pick(p) => {
                self.pick(p);
                return true;
            }
            Choice::On(true) => {
                self.start(true);
                return true;
            }
            Choice::Look(k) => {
                if let Some(bar) = self.dresses.iter().filter(|d| d.docked()).max_by_key(|d| d.monitor.main).map(|d| d.bar.hwnd.0 as isize) {
                    self.ask_looks(bar, k);
                }
                return true;
            }
            Choice::On(false) => self.config.on = false,
            Choice::Same(s) => self.config.same = s,
            Choice::Style(id, s) => self.config.wear(Pick::Ready(s), Some(&id), &here),
            Choice::Color(id, c) => {
                if self.config.monitors.get(&id).is_some_and(|l| l.style != Style::Color) || c == OWN {
                    self.config.wear(Pick::Ready(Style::Color), Some(&id), &here);
                }
                look(&mut self.config, &id, &|l| l.change(|a| a.color = (c != OWN).then_some(c)));
            }
            Choice::Tint(id, on) => look(&mut self.config, &id, &|l| l.change(|a| a.color = on.then_some(Color::Wallpaper))),
            Choice::Music(id, on) => look(&mut self.config, &id, &|l| l.change(|a| a.music = on.then_some(true))),
            Choice::Steady(id, on) => look(&mut self.config, &id, &|l| l.steady = on),
            Choice::When(id, scene, to) => look(&mut self.config, &id, &|l| l.choose(scene, to)),
            Choice::Default(id) => look(&mut self.config, &id, &|l| l.change(|a| *a = Default::default())),
        }
        self.config.save();
        self.refresh();
        true
    }

    // --------------------------------------------------------------------------------------------------- the loop

    /// True to go on.
    fn hear(&mut self, e: Event) -> bool {
        match e {
            Event::End => return false,
            Event::Pick(c) => return self.choose(c),
            Event::Start => self.start_by_key(),
            Event::Key(i) => {
                let Some((name, _)) = self.armed.get((i - 1).max(0) as usize).cloned() else { return true };
                let p = if name == keys::NEXT {
                    let now = self.pointed().and_then(|m| self.config.worn_on(m, &self.monitors));
                    self.config.next(now)
                } else {
                    name.parse().ok()
                };
                if let Some(p) = p {
                    log(&format!("the shortcut of {name}: {p}"));
                    self.pick(p);
                }
            }
            // the bars come after the monitors, and move more than once
            Event::Display | Event::Resume => self.after(Later::Refresh, 250),
            Event::Setting => self.after(Later::Refresh, 60),
            Event::Bars => self.refresh(),
            Event::Awake(a) => {
                self.awake = a;
                self.after(Later::Order, 0);
            }
            Event::Windows => {
                self.after(Later::Census, 30);
                self.lull = LULL;
                self.look_soon();
                self.after(Later::Scene, 20);
            }
            Event::Placed => self.after(Later::Scene, 60),
            // it changes with an animation of its own: read when that is over
            Event::Paper => {
                if self.wanted {
                    self.after(Later::Paper, 1500);
                }
            }
            Event::Papers(all, moves) => self.painted(all, moves),
            Event::Song(p) if self.player.is_some() => {
                log(&format!("colors of what is playing: {p:?}"));
                self.song = p;
                self.change();
            }
            Event::Song(_) => {}
            Event::Buttons => self.look_soon(),
            Event::Order => {
                self.dresses.iter().for_each(Dress::keep_place);
                self.focus_left();
                self.after(Later::Scene, 20);
                if !self.later.iter().any(|x| x.0 == Later::Order) {
                    self.after(Later::Order, 60);
                }
            }
            Event::Moved => {
                let now = bars::all();
                let mut other = now.len() != self.dresses.len();
                for d in &mut self.dresses {
                    match now.iter().find(|b| b.hwnd == d.bar.hwnd) {
                        Some(b) if b.rect == d.bar.rect => {}
                        Some(b) if d.fits(b, &d.monitor, &self.around, d.style) && b.monitor == d.bar.monitor => {
                            d.follow(b.rect);
                            self.later.retain(|x| x.0 != Later::Order);
                            // coming back it wakes at once; going away it waits for the end
                            let wait = if bars::away(&b.rect, &d.monitor.rect) { 200 } else { 0 };
                            self.later.push((Later::Order, Instant::now() + Duration::from_millis(wait)));
                        }
                        _ => other = true,
                    }
                }
                if other {
                    self.after(Later::Refresh, 80);
                } else {
                    self.settle();
                    if self.dresses.iter().any(Dress::astray) {
                        self.after(Later::Tuck, 60);
                    }
                }
            }
            Event::Parts(bar, p) => {
                self.reading = self.reading.saturating_sub(1);
                self.lull = (self.lull * 3 / 2).min(1500);
                // the bar did not know yet what it has inside, or was still sliding, and it may not tell us when it stops
                let here = self.dresses.iter().find(|d| d.bar.hwnd.0 as isize == bar && !bars::away(&d.bar.rect, &d.monitor.rect));
                if here.is_some_and(|d| p.is_none() || d.parts == Parts::default() && p == Some(Parts::default())) {
                    log("the bar did not say what it has: once more");
                    self.look_soon();
                }
                if let Some(d) = self.dresses.iter_mut().find(|d| d.bar.hwnd.0 as isize == bar)
                    && let Some(p) = p
                {
                    let first = d.parts == Parts::default();
                    let text = format!("{}: {p:?}", d.monitor.name);
                    let mut changed = false;
                    if d.notice(p) {
                        log(&text);
                        changed = true;
                        // the buttons slide to their places: look again until they stop
                        self.lull = LULL;
                    }
                    if first && !d.bare {
                        d.land();
                    }
                    if changed {
                        self.serve();
                    }
                    self.set_corners();
                    if self.lull == LULL {
                        self.look_soon();
                    }
                }
            }
            Event::Tap(a) => self.piece_answered(a),
            Event::Roster(r) => self.census(*r),
            Event::Cut(bar, done) => self.was_cut(bar, done),
            Event::Hides(h) => {
                self.desk.hides = h;
                self.desk.nudge = h;
                self.after(Later::Again, 1000);
            }
            Event::WasHiding(w) => self.was_hiding(w),
            Event::Front(h) => self.fronted(h),
            Event::Calls(h) => self.called(h),
            Event::Title => self.after(Later::Census, 250),
            Event::Trash => self.after(Later::Census, 100),
            Event::Focus => self.after(Later::Focus, 15),
            Event::Focused(id) => {
                self.focused(id);
                self.focus_left();
            }
            Event::Gallery(k, side, list) => self.gallery(k, side, list),
            Event::Jump(id, j) => self.jumped(Some(id), j),
            Event::Card(luid, made) => {
                self.coming.retain(|l| *l != luid);
                match made {
                    Ok(c) => self.cards.push(c),
                    Err(_) => self.dresses.iter_mut().filter(|d| d.monitor.luid == luid && d.lacks_glass()).for_each(Dress::break_glass),
                }
                self.after(Later::Glass, 0);
            }
            Event::Under(bar, turn, busy) => self.found(bar, turn, busy),
            Event::Eye(bar, turn, eye) => {
                if let Some(d) = self.dresses.iter_mut().find(|d| d.bar.hwnd.0 as isize == bar)
                    && let Err(e) = d.sees(turn, eye)
                {
                    log(&format!("no glass on {}: {e}", d.monitor.name));
                    d.break_glass();
                    self.after(Later::Glass, 0);
                }
            }
        }
        true
    }

    fn due(&mut self) {
        let now = Instant::now();
        while let Some(i) = self.later.iter().position(|x| x.1 <= now) {
            let (what, from) = (self.later.swap_remove(i).0, Instant::now());
            match what {
                Later::Refresh => self.refresh(),
                Later::Buttons => self.ask_bar(),
                Later::Census => self.ask_census(false),
                Later::Tip => self.hovered(false),
                Later::Peek => self.hovered(true),
                Later::Fold => self.fold_later(),
                Later::Away => self.let_go(),
                Later::Menu => self.jumped(None, Jump::default()),
                Later::Spring => self.spring(),
                Later::Float => self.drop_float(),
                Later::Focus => {
                    if self.dresses.iter().any(Dress::docked) && bars::is_bar(unsafe { GetForegroundWindow() }) {
                        let mouth = self.ears.mouth.clone();
                        std::thread::spawn(move || unsafe {
                            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                            mouth.say(Event::Focused(parts::focused()));
                            CoUninitialize();
                        });
                        // from one button to the next the bar says nothing to us: ask while the keyboard is on it
                        self.after(Later::Focus, 140);
                    } else {
                        self.focused(None);
                    }
                }
                Later::Shed => self.leaving.clear(),
                Later::Scene => self.scene(),
                Later::Paper => self.ask_paper(),
                Later::Tuck => self.tuck(),
                Later::Dressed => self.change(),
                Later::Trying => {
                    if self.config.preview {
                        if preview::read().is_none() { self.reload() } else { self.after(Later::Trying, 1500) }
                    }
                }
                Later::Again => {
                    self.cut_again();
                    self.nudge();
                    // a bar may give up hiding halfway, and says nothing: while it can hide and is here, look now and then
                    if self.desk.hides && self.dresses.iter().any(|d| d.docked() && !d.covered) {
                        self.after(Later::Again, 1000);
                    }
                }
                Later::Order => self.order(),
                Later::Tap => self.ask_piece(),
                Later::Glass => self.glass(),
                Later::Proven => {
                    if self.wants() && !self.config.proven.contains(&self.build) {
                        self.config.proven.push(self.build.clone());
                        self.config.save();
                    }
                }
            }
            if from.elapsed() > SLOW {
                log(&format!("{what:?} took {} ms", from.elapsed().as_millis()));
            }
        }
    }

    pub fn run(&mut self) {
        let mut last = Instant::now();
        let mut ticking = false;
        let mut told = Instant::now();
        loop {
            let moving = self.dresses.iter().any(|d| d.moving() && !d.covered) || self.desk.sheet_moving();
            if moving && !ticking {
                last = Instant::now();
            }
            if moving {
                let whole = self.dresses.iter().any(|d| d.moving() && !d.fading && !d.covered) || self.desk.sheet_moving();
                let hertz = if whole { self.dresses.iter().filter(|d| d.moving()).map(|d| d.monitor.hertz).fold(60.0, f32::max) } else { FADE };
                let _ = unsafe { SetWaitableTimer(self.timer, &(-(1e7 / hertz.min(250.0)) as i64), 0, None, None, false) };
            }
            ticking = moving;

            let mut handles = vec![];
            handles.extend(self.signals[..3].iter().copied());
            handles.push(self.timer);
            handles.extend(self.explorer.map(|e| e.1));
            handles.extend(self.dresses.iter().flat_map(Dress::bells));
            let now = Instant::now();
            let wait = self.later.iter().map(|x| x.1.saturating_duration_since(now)).chain(self.dresses.iter().filter_map(Dress::doubt_in)).min();
            let ms = wait.map_or(INFINITE, |w| w.as_millis() as u32 + 1);
            let woke = unsafe { MsgWaitForMultipleObjectsEx(Some(&handles), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE) }.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
            let turn = Instant::now();

            // the wait takes the ring away: whoever rang must be told now
            match woke {
                0 => return,
                1 => {
                    self.reload();
                }
                2 => {
                    if !self.config.on {
                        self.start(true);
                    }
                }
                _ => {}
            }
            if let Some(h) = handles.get(woke) {
                self.dresses.iter_mut().for_each(|d| d.rang(*h));
                if self.explorer.is_some_and(|e| e.1 == *h) {
                    self.leave_explorer();
                    self.after(Later::Refresh, 300);
                }
            }
            for e in self.ears.all() {
                let (kind, from) = (std::mem::discriminant(&e), Instant::now());
                if !self.hear(e) {
                    return;
                }
                if from.elapsed() > SLOW {
                    log(&format!("the event {kind:?} took {} ms", from.elapsed().as_millis()));
                }
            }
            let heard = turn.elapsed();
            self.touches();
            let touched = turn.elapsed();
            self.due();
            let done = turn.elapsed();

            let dt = last.elapsed().as_secs_f32();
            if ticking && dt > 0.0005 {
                last = Instant::now();
                for d in &mut self.dresses {
                    if let Err(e) = d.step(dt.min(0.05), self.calm, &mut self.desk.shop) {
                        log(&format!("the compositor refused: {e}"));
                    }
                }
                self.desk.step(dt.min(0.05), self.calm);
                if !self.dresses.iter().any(|d| d.moving() && !d.covered) {
                    self.after(Later::Glass, 0);
                    if crate::noisy() {
                        for d in self.dresses.iter().filter(|d| d.docked()) {
                            if let Some(x) = d.dock.as_ref().filter(|x| x.asleep()) {
                                let a = d.place();
                                log(&format!("seats from {},{}: {}", a.left, a.top, x.seats()));
                            }
                        }
                    }
                    if self.dresses.iter().any(|d| d.gone() != d.covered) {
                        self.after(Later::Order, 0);
                    }
                }
            }
            self.draw();
            if turn.elapsed() > SLOW {
                let of = [heard, touched - heard, done - touched, turn.elapsed() - done].map(|d| d.as_millis());
                log(&format!("a slow turn{}: {} ms, {of:?} hearing, touching, doing, drawing", if moving { " while moving" } else { "" }, turn.elapsed().as_millis()));
            }
            if crate::noisy() && told.elapsed() > Duration::from_secs(5) {
                told = Instant::now();
                for d in &mut self.dresses {
                    log(&format!("{}: {} frames", d.monitor.name, std::mem::take(&mut d.frames)));
                }
            }
        }
    }

    fn draw(&mut self) {
        let mut dead = None;
        let mut fell = false;
        let lose = crate::noisy() && unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, LOSE).is_ok_and(|e| { let rang = WaitForSingleObject(e, 0) == WAIT_OBJECT_0; let _ = CloseHandle(e); rang }) };
        for d in &mut self.dresses {
            let Some(gpu) = self.cards.iter().map(|c| &c.gpu).find(|g| g.luid == d.monitor.luid) else { continue };
            let drawn = if lose && d.has_glass() { Err(windows::Win32::Graphics::Dxgi::DXGI_ERROR_DEVICE_REMOVED.into()) } else { d.draw(gpu) };
            if let Err(e) = drawn {
                log(&format!("the glass of {} fell: {e}", d.monitor.name));
                if lost(e.code()) || unsafe { gpu.device.GetDeviceRemovedReason() }.is_err() {
                    dead = Some(gpu.luid);
                }
                d.break_glass();
                fell = true;
            }
        }
        if let Some(luid) = dead {
            // everything made with that card is gone with it
            for d in self.dresses.iter_mut().filter(|d| d.monitor.luid == luid && d.has_glass()) {
                d.break_glass();
            }
            self.cards.retain(|c| c.gpu.luid != luid);
            // the driver may have left another list of cards
            self.after(Later::Refresh, 900);
        }
        if fell {
            self.after(Later::Glass, 200);
        }
    }

    pub fn finish(&mut self) {
        self.undress();
        self.desk.dismiss();
    }
}
