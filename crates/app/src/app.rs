//! The program: listens, decides, moves what has to move, and sleeps the rest of the time.
use crate::around;
use crate::card;
use crate::config::{Brake, Config, name_of};
use crate::dress::Dress;
use crate::ears::{Ears, Event};
use crate::guard;
use crate::style::{Around, Color, Style};
use crate::tray::{Choice, Facts, Seat, Tray};
use crate::words::Lang;
use soleira_glass::card::Card;
use soleira_glass::gpu::lost;
use soleira_glass::monitor::{self, Monitor};
use soleira_shell::bars;
use soleira_shell::parts::Parts;
use soleira_shell::tap::{BARE, SCAN, Tap};
use std::time::{Duration, Instant};
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Display::DisplayInformation;
use windows::System::DispatcherQueueController;
use windows::UI::Composition::Compositor;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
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

/// Things to look at soon, but not at once: Windows changes many things together and says each one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Later {
    Refresh,
    Buttons,
    Order,
    Tap,
    Proven,
    Glass,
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
    config: Config,
    lang: Lang,
    ears: Ears,
    comp: Compositor,
    _queue: DispatcherQueueController,
    tray: Tray,
    tap: Tap,
    piece: Piece,
    /// how many times in a row the bar was not what is known
    strange: u32,
    explorer: Option<(u32, HANDLE)>,
    guard: Option<std::process::Child>,
    dresses: Vec<Dress>,
    monitors: Vec<Monitor>,
    colors: Vec<DisplayInformation>,
    cards: Vec<Card>,
    /// the ones that a thread is making ready
    coming: Vec<LUID>,
    around: Around,
    calm: bool,
    awake: bool,
    later: Vec<(Later, Instant)>,
    /// readings of the bars that did not come back yet, when the last ones left, and how long to wait for the next
    reading: usize,
    read: Instant,
    lull: u64,
    signals: [HANDLE; 4],
    timer: HANDLE,
    build: String,
}

fn log(what: &str) {
    crate::log(what)
}

impl App {
    pub fn new(config: Config) -> Result<App> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE })?;
            let ears = Ears::new()?;
            let lang = Lang::of(&config.lang);
            let mouth = ears.mouth.clone();
            let tray = Tray::new(Facts { lang, on: config.on, same: config.same, key: true, seats: vec![] }, move |c| mouth.say(Event::Pick(c)));
            Ok(App {
                lang,
                config,
                ears,
                comp: Compositor::new()?,
                _queue: queue,
                tray,
                tap: Tap::new()?,
                piece: Piece::Out,
                strange: 0,
                explorer: None,
                guard: None,
                dresses: vec![],
                monitors: vec![],
                colors: vec![],
                cards: vec![],
                coming: vec![],
                around: around::look(),
                calm: around::calm(),
                awake: true,
                later: vec![],
                reading: 0,
                read: Instant::now(),
                lull: LULL,
                signals: [CreateEventW(None, false, false, QUIT)?, CreateEventW(None, false, false, RELOAD)?, CreateEventW(None, false, false, SHOW)?, CreateEventW(None, false, false, guard::NO_KEY)?],
                timer: CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0)?,
                build: around::build(),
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
    /// The bar of Windows comes back, and only then what was behind it goes away.
    fn undress(&mut self) {
        if self.piece != Piece::Out {
            let turn = self.tap.ask(0);
            let back = self.tap.answer(turn, Duration::from_millis(1500));
            log(&format!("given back: {back:?}"));
            self.piece = Piece::Out;
        }
        self.dresses.clear();
        self.cards.clear();
        self.later.clear();
        if let Some(mut g) = self.guard.take() {
            let _ = g.kill();
        }
    }

    // ------------------------------------------------------------------------------------- what there is to wear

    fn after(&mut self, what: Later, ms: u64) {
        let at = Instant::now() + Duration::from_millis(ms);
        match self.later.iter_mut().find(|x| x.0 == what) {
            // the glass is asked for as soon as the first one can have it; the others wait for the noise to end
            Some(x) if matches!(what, Later::Glass | Later::Buttons) => x.1 = x.1.min(at),
            Some(x) => x.1 = at,
            None => self.later.push((what, at)),
        }
    }

    /// Looks at everything again: monitors, bars, theme, choices. Safe to call at any time.
    fn refresh(&mut self) {
        self.around = around::look();
        self.calm = around::calm();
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
        self.follow_colors();
        let mut old = std::mem::take(&mut self.dresses);
        let mut fresh = false;
        for bar in bars::all() {
            let Some(m) = self.monitors.iter().find(|m| m.handle == bar.monitor).cloned() else { continue };
            let look = self.config.look_of(&m, &self.monitors);
            let (style, adjust) = (look.style, look.adjusted());
            let known = old.iter().position(|d| d.bar.hwnd == bar.hwnd);
            let mut dress = match known {
                Some(i) if old[i].fits(&bar, &m, &self.around) => {
                    let mut d = old.swap_remove(i);
                    if d.bar.rect != bar.rect {
                        d.follow(bar.rect);
                    }
                    d.wear(style, adjust, self.around);
                    d
                }
                _ => match Dress::new(&self.comp, bar, &m, style, adjust, self.around) {
                    Ok(mut d) => {
                        fresh = true;
                        log(&format!("dressed {m:?} side {:?} with {}", d.side, name_of(style)));
                        if let Some(i) = known {
                            // the parts are still right, or nearly: better than one block for an instant
                            if m.scale == old[i].monitor.scale && bar.rect == old[i].bar.rect {
                                d.know(old[i].parts.clone());
                                d.land();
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
        // only now, with the new ones on the screen
        drop(old);
        self.config.save();
        if self.dresses.is_empty() {
            self.after(Later::Refresh, 500);
        }
        if fresh || self.piece == Piece::Out {
            self.ask_piece();
        }
        self.ask_parts();
        self.after(Later::Order, 0);
        self.tell();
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
        }
        self.piece = Piece::Out;
    }

    /// Enters the Explorer, or asks the piece that is already there to look for the bars again.
    fn ask_piece(&mut self) {
        if matches!(self.piece, Piece::Asked(t) if t.elapsed() < Duration::from_secs(20)) {
            return self.after(Later::Tap, 700);
        }
        let Some((pid, _)) = self.explorer else { return };
        let (tap, mouth, inside) = (self.tap, self.ears.mouth.clone(), self.piece == Piece::In && self.tap.look().alive != 0);
        let dll = std::env::current_exe().unwrap_or_default().with_file_name("soleira_tap.dll").to_string_lossy().into_owned();
        self.piece = Piece::Asked(Instant::now());
        std::thread::spawn(move || {
            let turn = if inside {
                tap.ask(BARE | SCAN)
            } else {
                if let Err(e) = tap.enter(pid, &dll) {
                    return mouth.say(Event::Tap(Err(e.to_string())));
                }
                1
            };
            mouth.say(Event::Tap(tap.answer(turn, Duration::from_secs(8)).ok_or_else(|| "no answer".to_string())));
        });
    }
    fn piece_answered(&mut self, answer: std::result::Result<soleira_shell::tap::Page, String>) {
        if !matches!(self.piece, Piece::Asked(_)) {
            return;
        }
        // each bar has two backgrounds; one that was not found would be half a style
        let good = matches!(&answer, Ok(p) if p.bare as usize >= self.dresses.len().max(1) && p.bare == p.found);
        log(&format!("the piece: {answer:?}, good {good}"));
        if good {
            self.piece = Piece::In;
            self.strange = 0;
            for d in &mut self.dresses {
                if !d.bare {
                    d.bare = true;
                    d.aim();
                }
            }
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
    fn ask_parts(&mut self) {
        // a frozen Explorer keeps the ones that left; there is no use in sending more
        if self.reading > 0 && self.read.elapsed() < Duration::from_secs(15) {
            return self.after(Later::Buttons, 100);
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
        let mut broken = None;
        for d in &mut self.dresses {
            d.keep_place();
            let covered = !awake || bars::away(&d.bar.rect, &d.monitor.rect) || bars::covered(d.bar.hwnd);
            let secret = d.style.glass() && !covered && bars::secret_near(&d.place());
            if covered != d.covered {
                log(&format!("{}: {}", d.monitor.name, if covered { "covered, asleep" } else { "awake" }));
            }
            let gpu = self.cards.iter().map(|c| &c.gpu).find(|g| g.luid == d.monitor.luid);
            if let Err(e) = d.attend(gpu, covered, secret) {
                broken = Some(e);
                d.break_glass();
            }
        }
        if let Some(e) = broken {
            log(&format!("the glass did not wake: {e}"));
        }
        self.after(Later::Glass, 0);
    }

    /// Gives glass to who should have it, and lets the card go when nobody has.
    fn glass(&mut self) {
        let mut next: Option<Instant> = None;
        // opening the eyes takes tens of milliseconds, the length of many frames: never while something moves. The loop comes back
        // here when all is still.
        let still = !self.dresses.iter().any(|d| d.moving() && !d.covered);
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
                if let Err(e) = d.glaze(gpu) {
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
            Some((!m.main, Seat { id: m.id.clone(), label, style: l.style, color: a.color.unwrap_or(Color::Windows), changed: !a.untouched() }))
        }).collect::<Vec<_>>() };
        let mut seats = seats;
        seats.sort_by_key(|s| s.0);
        let key = unsafe { WaitForSingleObject(self.signals[3], 0) } != WAIT_OBJECT_0;
        if !key {
            let _ = unsafe { SetEvent(self.signals[3]) };
        }
        self.tray.know(Facts { lang: self.lang, on: self.config.on, same: self.config.same, key, seats: seats.into_iter().map(|s| s.1).collect() });
    }
    /// True to go on.
    fn choose(&mut self, c: Choice) -> bool {
        let look = |c: &mut Config, id: &str, f: &dyn Fn(&mut crate::config::Look)| {
            if let Some(l) = c.monitors.get_mut(id) {
                f(l);
            }
        };
        match c {
            Choice::Quit => return false,
            Choice::On(true) => {
                self.start(true);
                return true;
            }
            Choice::On(false) => self.config.on = false,
            Choice::Same(s) => self.config.same = s,
            Choice::Style(id, s) => look(&mut self.config, &id, &|l| l.style = s),
            Choice::Color(id, c) => look(&mut self.config, &id, &|l| {
                l.style = Style::Color;
                l.change(|a| a.color = (c != Color::Windows).then_some(c));
            }),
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
            // the bars come after the monitors, and move more than once
            Event::Display | Event::Resume => self.after(Later::Refresh, 250),
            Event::Setting => self.after(Later::Refresh, 60),
            Event::Bars => self.refresh(),
            Event::Awake(a) => {
                self.awake = a;
                self.after(Later::Order, 0);
            }
            Event::Windows => {
                self.lull = LULL;
                self.look_soon();
            }
            Event::Buttons => self.look_soon(),
            Event::Order => {
                self.dresses.iter().for_each(Dress::keep_place);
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
                        Some(b) if d.fits(b, &d.monitor, &self.around) && b.monitor == d.bar.monitor => {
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
                }
            }
            Event::Parts(bar, p) => {
                self.reading = self.reading.saturating_sub(1);
                self.lull = (self.lull * 3 / 2).min(1500);
                if let Some(d) = self.dresses.iter_mut().find(|d| d.bar.hwnd.0 as isize == bar)
                    && let Some(p) = p
                {
                    let first = d.parts == Parts::default();
                    let text = format!("{}: {p:?}", d.monitor.name);
                    if d.notice(p) {
                        log(&text);
                        // the buttons slide to their places: look again until they stop
                        self.lull = LULL;
                    }
                    if first && !d.bare {
                        d.land();
                    }
                    if self.lull == LULL {
                        self.look_soon();
                    }
                }
            }
            Event::Tap(a) => self.piece_answered(a),
            Event::Card(luid, made) => {
                self.coming.retain(|l| *l != luid);
                match made {
                    Ok(c) => self.cards.push(c),
                    Err(_) => self.dresses.iter_mut().filter(|d| d.monitor.luid == luid && d.lacks_glass()).for_each(Dress::break_glass),
                }
                self.after(Later::Glass, 0);
            }
        }
        true
    }

    fn due(&mut self) {
        let now = Instant::now();
        while let Some(i) = self.later.iter().position(|x| x.1 <= now) {
            match self.later.swap_remove(i).0 {
                Later::Refresh => self.refresh(),
                Later::Buttons => self.ask_parts(),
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
        }
    }

    pub fn run(&mut self) {
        let mut last = Instant::now();
        let mut ticking = false;
        let mut told = Instant::now();
        loop {
            let moving = self.dresses.iter().any(|d| d.moving() && !d.covered);
            if moving && !ticking {
                last = Instant::now();
            }
            if moving {
                let hertz = self.dresses.iter().filter(|d| d.moving()).map(|d| d.monitor.hertz).fold(60.0, f32::max);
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
                    self.config = Config::load();
                    self.lang = Lang::of(&self.config.lang);
                    self.refresh();
                }
                2 => {
                    if self.config.on {
                        self.tray.tell(self.lang.already(), self.lang.already_more());
                    } else {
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
                if !self.hear(e) {
                    return;
                }
            }
            self.due();

            let dt = last.elapsed().as_secs_f32();
            if ticking && dt > 0.0005 {
                last = Instant::now();
                for d in &mut self.dresses {
                    if let Err(e) = d.step(dt.min(0.05), self.calm) {
                        log(&format!("the compositor refused: {e}"));
                    }
                }
                if !self.dresses.iter().any(|d| d.moving() && !d.covered) {
                    self.after(Later::Glass, 0);
                }
            }
            self.draw();
            if turn.elapsed() > Duration::from_millis(50) {
                log(&format!("a slow turn{}: {} ms", if moving { " while moving" } else { "" }, turn.elapsed().as_millis()));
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
    }
}
