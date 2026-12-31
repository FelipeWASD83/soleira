//! One taskbar and what it wears: where its pieces are now, where they are going, and the glass when it has one.
use crate::dock::{Dock, Shelf, Shop, What};
use crate::ears::Mouth;
use crate::hand::Hand;
use crate::pane::{Pane, Picture};
use crate::style::*;
use soleira_glass::eye::{self, Eye};
use soleira_glass::gpu::{Gpu, Tex};
use soleira_glass::material::{Behind, Look, Material, Own, Piece};
use soleira_glass::monitor::Monitor;
use soleira_glass::spring::Spring;
use soleira_glass::surface::Chain;
use soleira_shell::bars::{home, Bar, Side};
use soleira_shell::parts::Parts;
use soleira_shell::tap;
use std::time::{Duration, Instant};
use windows::UI::Composition::Compositor;
use windows::Win32::Foundation::*;
use windows::core::Result;

/// room for the shadow, on the side of the desktop
const ABOVE: f32 = 40.0;
/// and for icons that grow and hop out of a dock
const ABOVE_DOCK: f32 = 116.0;
/// how far from a piece something still changes what is seen in it
const REACH: f32 = 48.0;
/// the corner of the clock stops this far from the programs
const NEAR: f32 = 36.0;
/// how often what is behind the glass is renewed; the movement of the pieces follows the monitor
const RENEW: f32 = 60.0;

/// The glass of one bar: what it sees and the frames it draws.
struct Glazing {
    material: Material,
    chain: Chain,
    eye: Option<Box<Eye>>,
    /// somebody is opening one: which of the times it was asked
    coming: Option<u32>,
    /// what the eye before this one saw last, and the corner of it: the glass goes on moving while the new one opens
    memory: Option<(Tex, [i32; 2])>,
    /// a frame was given and Windows did not take it yet
    busy: bool,
    /// something changed since the last frame
    owed: bool,
    /// a real picture is on it: only then it may show
    ready: bool,
    since: Instant,
}

pub struct Dress {
    pub bar: Bar,
    pub monitor: Monitor,
    pub side: Side,
    pub style: Style,
    adjust: Adjust,
    around: Around,
    pub parts: Parts,
    /// the last reading, as it came
    seen: Parts,
    pane: Pane,
    edges: [[Spring; 4]; MOST],
    here: [bool; MOST],
    radius: Spring,
    /// of the piece of the clock
    corner: Spring,
    /// 0 to 1: how much of the drawing behind the clock went away
    hollow: Spring,
    halo: Spring,
    /// how far from its end the corner of the bar really is, in units, and what is hidden in it
    shift: f32,
    deep: f32,
    /// frost, veil, tint, line, shadow, the two colors, and the soft support
    levels: [Spring; 12],
    glass: Spring,
    pale: Spring,
    refraction: Spring,
    haze: Spring,
    stain: [Spring; 7],
    /// what the piece of the clock is made of: bend, frost, shine, color, how much of it, whether it is its own, and how clear
    tray: [Spring; 9],
    glazing: Option<Glazing>,
    looks: u32,
    /// the background of Windows is out of the way
    pub bare: bool,
    /// something hides the bar, or nobody is looking
    pub covered: bool,
    /// what is behind may not be captured
    pub secret: bool,
    /// when to try the glass again after it failed
    pub retry: Option<Instant>,
    fails: u32,
    pub frames: u32,
    moving: bool,
    pub dock: Option<Dock>,
    /// takes the mouse for the dock
    pub hand: Option<Hand>,
    /// 0 to 1: how much of the bar became the dock
    rise: Spring,
    /// the buttons of Windows are out of the way
    pub cut: bool,
    /// how far the bar is from its place, in pixels, when it hides itself and the drawing does not go with it
    slip: [f32; 2],
    /// somebody is using the dock: it does not hide
    held: bool,
    /// windows go under it, and it is this program that takes the bar away
    pub over: bool,
    /// 0 to 1: how much of the bar is out of the monitor, by our hand
    tuck: Spring,
    /// only the colors are changing, and slowly
    pub fading: bool,
    slow: bool,
}

fn px(v: f32) -> Spring {
    Spring::new(v, 0.40, 0.80).eps(0.05)
}
fn part(v: f32) -> Spring {
    Spring::new(v, QUICK, 1.0).eps(0.002)
}
const QUICK: f32 = 0.32;
/// A color that follows something takes some seconds: nobody asked for it now.
const SLOW: f32 = 3.0;
fn flat(l: &Levels) -> [f32; 12] {
    [l.frost, l.veil, l.tint, l.line, l.shadow, l.from[0], l.from[1], l.from[2], l.to[0], l.to[1], l.to[2], l.soft]
}

/// How much of each piece is not inside a bigger one.
fn free(pieces: &[Option<[f32; 4]>; MOST]) -> [f32; MOST] {
    let size = |r: &[f32; 4]| (r[2] - r[0]).max(0.0) * (r[3] - r[1]).max(0.0);
    std::array::from_fn(|i| {
        let Some(r) = pieces[i] else { return 0.0 };
        let common = |o: [f32; 4]| size(&[r[0].max(o[0]), r[1].max(o[1]), r[2].min(o[2]), r[3].min(o[3])]) / size(&r).max(1.0);
        let inside = pieces.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, o)| *o).filter(|o| size(o) > size(&r)).map(common).fold(0.0, f32::max);
        1.0 - inside.min(1.0)
    })
}

impl Dress {
    pub fn new(comp: &Compositor, bar: Bar, monitor: &Monitor, style: Style, adjust: Adjust, around: Around) -> Result<Dress> {
        let side = Side::of(&bar.rect, &monitor.rect);
        let pane = Pane::new(comp, Dress::area(&home(&bar.rect, &monitor.rect), side, monitor.scale, style.dock()), monitor.scale, around.light, side.upright(), MOST)?;
        let mut d = Dress {
            bar,
            monitor: monitor.clone(),
            side,
            style,
            adjust,
            around,
            parts: Parts::default(),
            seen: Parts::default(),
            pane,
            edges: [[px(0.0); 4]; MOST],
            here: [false; MOST],
            radius: px(0.0),
            corner: px(0.0),
            hollow: part(0.0),
            halo: part(1.0),
            shift: 0.0,
            deep: deep(side, true),
            levels: [part(0.0); 12],
            glass: part(0.0),
            pale: part(0.0),
            refraction: part(1.0),
            haze: part(9.0),
            stain: [part(0.0); 7],
            tray: [part(1.0), part(9.0), part(1.0), part(0.0), part(0.0), part(0.0), part(0.0), part(0.0), part(0.0)],
            glazing: None,
            looks: 0,
            bare: false,
            covered: false,
            secret: false,
            retry: None,
            fails: 0,
            frames: 0,
            moving: true,
            dock: None,
            hand: None,
            rise: Spring::new(0.0, 0.46, 0.86).eps(0.002),
            cut: false,
            slip: [0.0; 2],
            held: false,
            over: false,
            tuck: Spring::new(0.0, 0.42, 0.92).eps(0.002),
            fading: false,
            slow: false,
        };
        d.follow(bar.rect);
        d.aim();
        d.land();
        d.paint()?;
        d.pane.show(bar.hwnd);
        Ok(d)
    }

    fn area(bar: &RECT, side: Side, scale: f32, dock: bool) -> RECT {
        let more = (if dock { ABOVE_DOCK } else { ABOVE } * scale).round() as i32;
        match side {
            Side::Bottom => RECT { top: bar.top - more, ..*bar },
            Side::Top => RECT { bottom: bar.bottom + more, ..*bar },
            Side::Left => RECT { right: bar.right + more, ..*bar },
            Side::Right => RECT { left: bar.left - more, ..*bar },
        }
    }
    /// Whether this dress still fits a bar, or another one has to be made.
    pub fn fits(&self, bar: &Bar, m: &Monitor, around: &Around, style: Style) -> bool {
        let size = |r: &RECT| (r.right - r.left, r.bottom - r.top);
        let same = m.scale == self.monitor.scale && m.hdr == self.monitor.hdr && m.white == self.monitor.white && m.handle == self.monitor.handle && m.rect == self.monitor.rect && m.luid == self.monitor.luid;
        bar.hwnd == self.bar.hwnd && same && size(&bar.rect) == size(&self.bar.rect) && Side::of(&bar.rect, &m.rect) == self.side && around.light == self.around.light && style.dock() == self.style.dock()
    }
    /// Starts looking like the one it takes the place of, so that one becomes the other.
    pub fn inherit(&mut self, old: &Dress) {
        let by = [(old.pane.area.left - self.pane.area.left) as f32, (old.pane.area.top - self.pane.area.top) as f32];
        self.parts = old.parts.clone();
        self.seen = old.seen.clone();
        self.bare = old.bare;
        self.here = old.here;
        for (i, p) in old.pieces().into_iter().enumerate() {
            if let Some(p) = p {
                self.edges[i].iter_mut().enumerate().for_each(|(n, s)| s.jump(p[n] + by[n % 2]));
            }
        }
        self.radius.jump(old.radius.x);
        self.corner.jump(old.corner.x);
        self.hollow.jump(old.hollow.x);
        self.halo.jump(old.halo.x);
        (self.shift, self.deep) = (old.shift, old.deep);
        self.levels = old.levels;
        (self.pale, self.refraction, self.haze, self.stain, self.tray) = (old.pale, old.refraction, old.haze, old.stain, old.tray);
        self.aim();
        let _ = self.paint();
    }

    pub fn wear(&mut self, style: Style, adjust: Adjust, around: Around) {
        if (style, adjust, around) != (self.style, self.adjust, self.around) {
            let old = self.around;
            // the first color of the wallpaper is only late, and not a change
            let follows = (style, adjust) == (self.style, self.adjust) && Around { paper: old.paper, song: old.song, ..around } == old && (old.paper.is_some() || around.song != old.song);
            (self.style, self.adjust, self.around) = (style, adjust, around);
            let still = !self.moving || self.fading;
            self.aim();
            self.pace(if follows { SLOW } else { QUICK });
            self.fading = follows && still;
        }
    }
    fn pace(&mut self, response: f32) {
        self.slow = response == SLOW;
        self.levels.iter_mut().chain(&mut self.stain).for_each(|s| s.pace(response));
    }
    pub fn know(&mut self, parts: Parts) {
        if parts != self.parts {
            self.parts = parts;
            self.aim();
        }
    }
    /// What the corner of the clock should be: the answer goes to the piece in the Explorer. `two`: the time and the date are
    /// both in it.
    pub fn corner(&mut self, two: bool) -> tap::Corner {
        let (r, k) = (home(&self.bar.rect, &self.monitor.rect), self.monitor.scale);
        let (wide, tall, up) = (r.right - r.left, r.bottom - r.top, self.side.upright());
        self.deep = deep(self.side, two);
        // it goes until the programs, wherever they are, and never over them
        let room = self.room();
        let c = corner(self.style, &self.adjust, if up { wide } else { tall } as f32 / k, self.deep, room.stands());
        let end = room.bar[up as usize + 2];
        let stop = room.dock.into_iter().chain(room.programs.iter().skip(room.dock.is_some() as usize).copied()).map(|p| p[up as usize + 2]).fold(room.bar[up as usize].midpoint(end), f32::max);
        tap::Corner { wide: wide as u32, tall: tall as u32, scale: c.scale, along: c.along, across: c.lift * self.side.inward(), space: self.adjust.tray_space.unwrap_or(0.0), room: if c.along > 0.0 { (end - stop - NEAR).max(1.0) } else { 0.0 }, ..Default::default() }
    }
    /// How far from the end it really is.
    pub fn shifted(&mut self, by: f32) {
        if by != self.shift {
            self.shift = by;
            self.aim();
        }
    }
    /// A reading of the bar. True when it is not what it was.
    pub fn notice(&mut self, now: Parts) -> bool {
        let same = now == self.seen;
        self.know(if same { now.clone() } else { now.settled(&self.parts, &RECT { left: 0, top: 0, right: self.bar.rect.right - self.bar.rect.left, bottom: self.bar.rect.bottom - self.bar.rect.top }) });
        self.seen = now;
        !same
    }
    /// The bar moved without changing its size.
    pub fn follow(&mut self, rect: RECT) {
        self.bar.rect = rect;
        if self.style.dock() {
            // the drawing stays, since the dock comes and goes by itself, and only the tray goes with the bar
            let at = home(&rect, &self.monitor.rect);
            self.slip = [(rect.left - at.left) as f32, (rect.top - at.top) as f32];
            (self.moving, self.fading) = (true, false);
            self.hold(self.held);
        } else {
            self.pane.slide(Dress::area(&rect, self.side, self.monitor.scale, false));
        }
    }
    fn away(&self) -> bool {
        soleira_shell::bars::away(&self.bar.rect, &self.monitor.rect)
    }
    /// Nothing of it is on the screen.
    pub fn gone(&self) -> bool {
        self.away() && (!self.over || self.tucked()) && (self.rise.x < 0.5 || self.dock.as_ref().is_none_or(Dock::hidden))
    }

    // ------------------------------------------------------------------------------------------------ the dock

    /// The programs are out of the bar and on the dock.
    pub fn docked(&self) -> bool {
        self.style.dock() && self.cut && self.bare && self.dock.is_some()
    }
    /// Out of the way, or going there.
    pub fn tucked(&self) -> bool {
        self.tuck.to > 0.5
    }
    /// Goes past the end of the monitor, or comes back. The drawing follows what the bar really does.
    pub fn put_away(&mut self, on: bool) {
        self.tuck.to = on as u8 as f32;
        self.hold(self.held);
    }
    /// It is not ours to move any more.
    pub fn leave_it(&mut self) {
        self.tuck.jump(0.0);
    }
    /// The bar is not where it was left: the Explorer put it somewhere else.
    pub fn astray(&self) -> bool {
        self.over && self.tuck.resting() && self.bar.rect != self.left_at()
    }
    pub fn insist(&self) {
        soleira_shell::room::put(self.bar.hwnd, &self.left_at());
    }
    fn left_at(&self) -> RECT {
        soleira_shell::room::slid(&home(&self.bar.rect, &self.monitor.rect), self.side, self.tuck.x)
    }
    /// The same bar in another dress: it is as far as it was.
    pub fn stays(&mut self, old: &Dress) {
        (self.over, self.tuck) = (old.over && self.style.dock(), old.tuck);
        if self.over {
            self.follow(old.bar.rect);
        }
    }
    /// Somebody is on it, or a menu of it is open.
    pub fn hold(&mut self, on: bool) {
        self.held = on;
        let hide = if self.over { self.tucked() } else { self.away() && !on };
        if let Some(d) = &mut self.dock {
            d.hide(hide);
            (self.moving, self.fading) = (true, false);
        }
    }
    /// What there is to show on it.
    pub fn serve(&mut self, comp: &Compositor, shelf: &Shelf, calm: bool) -> Result<()> {
        if !self.style.dock() {
            return Ok(());
        }
        let k = self.monitor.scale;
        if self.dock.is_none() {
            let size = self.pane.size();
            self.dock = Some(Dock::new(comp, &self.pane.over, self.side, k, [size.Width as f32, size.Height as f32], self.around.light));
        }
        if self.hand.is_none() {
            self.hand = Some(Hand::new("Soleira")?);
        }
        let r = self.room();
        let up = self.side.upright() as usize;
        let (first, last) = (r.bar[up], r.bar[up + 2]);
        let middle = (first + last) / 2.0;
        let from = r.programs.iter().skip(1).filter(|p| p[up + 2] < middle).map(|p| p[up + 2]).fold(first, f32::max);
        let to = r.programs.iter().skip(1).chain(&r.tray).filter(|p| p[up] > middle).map(|p| p[up]).fold(last, f32::min);
        let d = self.dock.as_mut().unwrap();
        d.wear(self.adjust, [from, to], middle, calm);
        d.tell(shelf)?;
        self.aim();
        Ok(())
    }
    /// What must stay of the bar of Windows for the dock to take the place of the rest, in pixels from its corner.
    pub fn keeps(&self, lines: bool) -> Option<Vec<RECT>> {
        if !self.style.dock() || !self.bare || self.dock.is_none() || self.parts.programs.is_empty() {
            return None;
        }
        let (home, area) = (home(&self.bar.rect, &self.monitor.rect), self.pane.area);
        let (w, h) = (home.right - home.left, home.bottom - home.top);
        let plan = plan(self.style, &self.adjust, &self.around, &Room { dock: Some([0.0; 4]), ..self.room() });
        let k = self.monitor.scale;
        let mut out: Vec<RECT> = plan.pieces[1..]
            .iter()
            .flatten()
            .map(|p| {
                let p = [p[0] * k + (area.left - home.left) as f32, p[1] * k + (area.top - home.top) as f32, p[2] * k + (area.left - home.left) as f32, p[3] * k + (area.top - home.top) as f32].map(|v| v.round() as i32);
                // whole across, and until the end of the bar
                if self.side.upright() { RECT { left: 0, top: p[1].max(0), right: w, bottom: if h - p[3] < 24 { h } else { p[3] } } } else { RECT { left: p[0].max(0), top: 0, right: if w - p[2] < 24 { w } else { p[2] }, bottom: h } }
            })
            .collect();
        // the line that is left on the screen is what brings the bar back, and the opposite one is where the pointer is then.
        // Both stay all the time: cut while it comes or goes, what is in the bar stops halfway and never gets there
        if lines {
            out.extend(if self.side.upright() {
                [RECT { left: 0, top: 0, right: 2, bottom: h }, RECT { left: w - 2, top: 0, right: w, bottom: h }]
            } else {
                [RECT { left: 0, top: 0, right: w, bottom: 2 }, RECT { left: 0, top: h - 2, right: w, bottom: h }]
            });
        }
        Some(out)
    }
    /// The buttons of Windows went away, or came back.
    pub fn fade(&self, time: Duration) {
        let _ = self.pane.fade(time);
    }
    pub fn vanish(&self) {
        self.pane.hide();
    }
    pub fn trim(&mut self, on: bool) {
        if on != self.cut {
            self.cut = on;
            self.aim();
        }
    }
    /// A point of the screen on the drawing.
    pub fn at(&self, x: i32, y: i32) -> [f32; 2] {
        [(x - self.pane.area.left) as f32 + 0.5, (y - self.pane.area.top) as f32 + 0.5]
    }
    /// The box of something of the dock on the screen, in pixels.
    pub fn seat(&self, w: &What) -> Option<[f32; 4]> {
        let b = self.dock.as_ref()?.box_of(w)?;
        let a = &self.pane.area;
        Some([b[0] + a.left as f32, b[1] + a.top as f32, b[2] + a.left as f32, b[3] + a.top as f32])
    }
    /// The panel of the dock on the screen, in pixels.
    pub fn board(&self) -> Option<[f32; 4]> {
        let b = self.dock.as_ref()?.home();
        let a = &self.pane.area;
        Some([b[0] + a.left as f32, b[1] + a.top as f32, b[2] + a.left as f32, b[3] + a.top as f32])
    }
    /// Where its pieces are while it is there, whether it is or not.
    pub fn stands(&self) -> Vec<RECT> {
        let a = self.rest();
        let clock = self.here[TRAY].then(|| self.edges[TRAY].map(|s| s.to));
        let e = 3.0 * self.monitor.scale;
        [self.dock.as_ref().map(|d| d.home()), clock]
            .into_iter()
            .flatten()
            .map(|b| RECT { left: a.left + (b[0] - e) as i32, top: a.top + (b[1] - e) as i32, right: a.left + (b[2] + e) as i32, bottom: a.top + (b[3] + e) as i32 })
            .collect()
    }
    /// Something changed on the dock: there is movement to make.
    pub fn stir(&mut self) {
        (self.moving, self.fading) = (true, false);
        if let Some(d) = &mut self.dock {
            d.dirty();
        }
    }
    /// The hand gets the shape of what is drawn.
    fn reach(&mut self) {
        let docked = self.docked() && !self.covered;
        let (Some(hand), Some(d)) = (&mut self.hand, &self.dock) else { return };
        let hot = if docked { d.hot() } else { vec![] };
        if !hot.is_empty() {
            let a = self.pane.area;
            // in steps, or the wave would cut it again in every frame
            let low = |v: f32, o: i32| o + (v / 4.0).floor() as i32 * 4;
            let high = |v: f32, o: i32| o + (v / 4.0).ceil() as i32 * 4;
            let boxes: Vec<(RECT, i32)> = hot.iter().map(|(b, round)| (RECT { left: low(b[0], a.left), top: low(b[1], a.top), right: high(b[2], a.left), bottom: high(b[3], a.top) }, *round as i32)).collect();
            hand.shape(a, &boxes);
        }
        if hand.shown() == hot.is_empty() {
            hand.show(!hot.is_empty());
            self.keep_place();
        }
    }

    fn room(&self) -> Room {
        let (a, k, dock) = (&self.pane.area, self.monitor.scale, self.style.dock());
        let at = |r: &RECT| [r.left - a.left, r.top - a.top, r.right - a.left, r.bottom - a.top].map(|v| v as f32 / k);
        let b = &if dock { home(&self.bar.rect, &self.monitor.rect) } else { self.bar.rect };
        let part = |r: &RECT| at(&RECT { left: b.left + r.left, top: b.top + r.top, right: b.left + r.right, bottom: b.top + r.bottom });
        Room { bar: at(b), side: self.side, programs: self.parts.programs.iter().map(part).collect(), tray: self.parts.tray.as_ref().map(part), dock: self.docked().then(|| self.dock.as_ref().unwrap().home().map(|v| v / k)), shift: self.shift, deep: self.deep }
    }

    /// Points everything to where the style wants it.
    pub fn aim(&mut self) {
        let plan = plan(self.style, &self.adjust, &self.around, &self.room());
        let k = self.monitor.scale;
        let goals = plan.pieces.map(|p| p.map(|r| r.map(|v| v * k)));
        let up = self.side.upright() as usize;
        // A piece brought inside the one that is nearest to it: pieces are born whole out of each other and stay whole until
        // the other one takes them, so that the text on them always has something behind.
        let inside = |of: [f32; 4], among: &[[f32; 4]]| -> [f32; 4] {
            let mid = (of[up] + of[up + 2]) / 2.0;
            let far = |r: &[f32; 4]| (r[up] - mid).max(mid - r[up + 2]).max(0.0);
            let Some(r) = among.iter().min_by(|a, b| far(a).total_cmp(&far(b))) else { return of };
            let deep = (r[3 - up] - r[1 - up]) / 2.0;
            let (mut from, mut to) = (of[up].clamp(r[up], r[up + 2]), of[up + 2].clamp(r[up], r[up + 2]));
            let mut across = [of[1 - up].clamp(r[1 - up], r[3 - up]), of[3 - up].clamp(r[1 - up], r[3 - up])];
            if to - from < 2.0 * deep {
                // it is somewhere else: a drop in the end that is on its side
                let half = (r[up] + r[up + 2]) / 2.0;
                let at = mid.clamp((r[up] + deep).min(half), (r[up + 2] - deep).max(half));
                (from, to) = (at - 1.0, at + 1.0);
                across = [across[0].midpoint(across[1]) - 1.0, across[0].midpoint(across[1]) + 1.0];
            }
            if up == 1 { [across[0], from, across[1], to] } else { [from, across[0], to, across[1]] }
        };
        let now: Vec<[f32; 4]> = (0..MOST).filter(|i| self.here[*i]).map(|i| self.edges[i].map(|s| s.x)).collect();
        let next: Vec<[f32; 4]> = goals.iter().flatten().copied().collect();
        for (i, goal) in goals.iter().enumerate() {
            let to = match (goal, self.here[i]) {
                (Some(g), true) => *g,
                (Some(g), false) => {
                    let from = inside(*g, &now);
                    self.edges[i].iter_mut().zip(from).for_each(|(s, v)| s.jump(v));
                    self.here[i] = true;
                    *g
                }
                (None, true) => inside(self.edges[i].map(|s| s.x), &next),
                (None, false) => continue,
            };
            self.edges[i].iter_mut().zip(to).for_each(|(s, v)| s.to = v);
        }
        self.rise.to = self.docked() as u8 as f32;
        self.radius.to = plan.radius * k;
        self.corner.to = plan.round_of(TRAY) * k;
        self.hollow.to = plan.hollow as u8 as f32;
        self.halo.to = plan.halo;
        let mut l = plan.levels;
        if !self.bare {
            // the bar of Windows still covers everything but the shadow
            l.shadow = 0.0;
        }
        self.levels.iter_mut().zip(flat(&l)).for_each(|(s, v)| s.to = v);
        self.pale.to = self.around.light as u8 as f32;
        if let Some(g) = &plan.glass {
            self.refraction.to = g.refraction;
            self.haze.to = g.frost;
            self.stain.iter_mut().zip(g.tint.into_iter().chain(g.tint_to)).for_each(|(s, v)| s.to = v);
            let o = &g.tray;
            self.tray.iter_mut().zip([o.refraction, o.frost, o.shine, o.tint[0], o.tint[1], o.tint[2], o.tint[3], o.alone, o.clear]).for_each(|(s, v)| s.to = v);
        }
        (self.moving, self.fading) = (true, false);
        self.weigh();
    }
    /// The glass shows only when it is wanted, possible and has a picture.
    fn weigh(&mut self) {
        let shows = self.wants_glass() && self.glazing.as_ref().is_some_and(|g| g.ready);
        self.glass.to = shows as u8 as f32;
        self.moving |= !self.glass.resting();
    }
    fn wants_glass(&self) -> bool {
        self.style.glass() && !self.around.solid && self.bare && !self.secret
    }

    fn shapes(&mut self) -> impl Iterator<Item = &mut Spring> {
        self.edges.iter_mut().flatten().chain([&mut self.rise, &mut self.radius, &mut self.corner, &mut self.hollow, &mut self.halo, &mut self.glass, &mut self.pale, &mut self.refraction, &mut self.haze]).chain(&mut self.tray)
    }
    /// Goes there at once.
    pub fn land(&mut self) {
        self.shapes().for_each(|s| s.jump(s.to));
        self.levels.iter_mut().chain(&mut self.stain).for_each(|s| s.jump(s.to));
        if let Some(d) = &mut self.dock {
            d.land();
        }
    }
    pub fn moving(&self) -> bool {
        self.moving
    }

    /// Moves on. `calm`: the person asked Windows for less movement.
    pub fn step(&mut self, dt: f32, calm: bool, shop: &mut Shop) -> Result<()> {
        if !self.moving {
            return Ok(());
        }
        // a color that jumps is no calmer than one that changes slowly
        let (levels, stain) = (self.levels, self.stain);
        if calm {
            self.land();
            if self.slow {
                (self.levels, self.stain) = (levels, stain);
            }
        }
        let colors = self.levels.iter_mut().chain(&mut self.stain).fold(false, |on, s| s.step(dt, false) | on);
        let mut going = false;
        for s in self.shapes() {
            going |= s.step(dt, false);
        }
        if let Some(d) = &mut self.dock {
            d.rise(self.rise.x);
            going |= d.step(dt);
        }
        if self.over && !self.tuck.resting() {
            if calm {
                self.tuck.jump(self.tuck.to);
            }
            going |= self.tuck.step(dt, calm);
            self.insist();
        }
        self.fading = self.slow && !going;
        self.moving = going || colors;
        if !self.moving {
            self.fading = false;
            self.pace(QUICK);
            let plan = plan(self.style, &self.adjust, &self.around, &self.room());
            for i in 0..MOST {
                self.here[i] = plan.pieces[i].is_some();
            }
            if self.rise.x == 0.0 && !self.style.dock() && self.dock.is_some() {
                self.dock = None;
                self.hand = None;
            }
            if self.glass.x == 0.0 && !self.wants_glass() && self.glazing.is_some() {
                self.pane.leave()?;
                self.glazing = None;
            }
        }
        if let Some(g) = &mut self.glazing {
            g.owed = true;
        }
        self.reach();
        self.paint()?;
        match (&mut self.dock, &shop.ink) {
            (Some(d), Some(ink)) => d.paint(&mut shop.tiles, ink, shop.full),
            _ => Ok(()),
        }
    }

    /// How much more than the bar a piece has to go to be gone with it: more than once when it is taller.
    fn farther(&self, r: &[f32; 4]) -> f32 {
        if self.slip == [0.0; 2] {
            return 1.0;
        }
        let (b, a, up) = (home(&self.bar.rect, &self.monitor.rect), self.rest(), self.side.upright());
        let (from, to, off) = if up { (b.left, b.right, a.left) } else { (b.top, b.bottom, a.top) };
        let i = !up as usize;
        let reach = if self.side.inward() < 0.0 { (to - off) as f32 - r[i] } else { r[i + 2] - (from - off) as f32 };
        // its shadow goes too
        ((reach + 12.0 * self.monitor.scale) / (to - from).max(1) as f32).max(1.0)
    }
    fn pieces(&self) -> [Option<[f32; 4]>; MOST] {
        std::array::from_fn(|i| {
            let mut r = self.here[i].then(|| self.edges[i].map(|s| s.x))?;
            // when the bar hides, what stands behind it goes along
            let far = self.farther(&r);
            (0..4).for_each(|n| r[n] += self.slip[n % 2] * far);
            if i == PROGRAMS
                && let Some(d) = &self.dock
                && self.rise.x > 0.0
            {
                let to = d.panel();
                (0..4).for_each(|n| r[n] += (to[n] - r[n]) * self.rise.x);
            }
            Some(r)
        })
    }
    /// Two colors go from one end of the bar to the other, and on a dock from one end of it to the other.
    fn ends(&self) -> [f32; 2] {
        let (up, size) = (self.side.upright() as usize, self.pane.size());
        let whole = [0.0, [size.Width, size.Height][up] as f32];
        let Some(d) = &self.dock else { return whole };
        let p = d.home();
        std::array::from_fn(|i| whole[i] + (p[up + 2 * i] - whole[i]) * self.rise.x)
    }
    fn rounds(&self) -> [f32; MOST] {
        let mut r = [self.radius.x; MOST];
        r[TRAY] = self.corner.x;
        if let Some(d) = &self.dock {
            r[PROGRAMS] += (d.radius() - r[PROGRAMS]) * self.rise.x;
        }
        r
    }
    fn paint(&mut self) -> Result<()> {
        let l = self.levels.map(|s| s.x);
        let levels = Levels { frost: l[0], veil: l[1], tint: l[2], line: l[3], shadow: l[4], from: [l[5], l[6], l[7]], to: [l[8], l[9], l[10]], soft: l[11] };
        let pieces = self.pieces();
        let free = free(&pieces);
        let plate = self.dock.as_ref().map_or(([0.0; 4], 0.0, 0.0), Dock::plate);
        let p = Picture { pieces, free, radius: self.rounds(), levels, glass: self.glass.x, hollow: self.hollow.x, halo: self.halo.x, plate, ends: self.ends() };
        self.pane.paint(&p)
    }

    // ------------------------------------------------------------------------------------------------ the glass

    pub fn has_glass(&self) -> bool {
        self.glazing.is_some()
    }
    /// It should have glass and has none.
    pub fn lacks_glass(&self) -> bool {
        self.wants_glass() && self.glazing.is_none() && !self.covered && self.retry.is_none_or(|t| Instant::now() >= t)
    }
    pub fn glaze(&mut self, gpu: &Gpu, mouth: &Mouth) -> Result<()> {
        self.retry = None;
        let size = self.pane.size();
        let chain = Chain::new(gpu, size.Width as u32, size.Height as u32, false)?;
        self.pane.take(&chain)?;
        let g = Glazing { material: Material::new(gpu)?, chain, eye: None, coming: Some(self.look(gpu, mouth)), memory: None, busy: false, owed: false, ready: false, since: Instant::now() };
        self.glazing = Some(g);
        Ok(())
    }
    /// Where the drawing is when the bar is in its place. The glass always sees what is there, also while it slides: past
    /// the end of the monitor there is nothing to see.
    pub fn rest(&self) -> RECT {
        Dress::area(&home(&self.bar.rect, &self.monitor.rect), self.side, self.monitor.scale, self.style.dock())
    }
    fn look(&mut self, gpu: &Gpu, mouth: &Mouth) -> u32 {
        self.looks += 1;
        let order = eye::Order { gpu: gpu.clone(), monitor: self.monitor.clone(), area: self.rest(), per_second: RENEW, without: vec![self.pane.hwnd, self.bar.hwnd] };
        crate::card::look(order, self.bar.hwnd.0 as isize, self.looks, mouth.clone());
        self.looks
    }
    /// An eye that was asked for came. If it went to sleep meanwhile, or the glass is another, it goes away again.
    pub fn sees(&mut self, turn: u32, eye: std::result::Result<Box<Eye>, String>) -> std::result::Result<(), String> {
        let Some(g) = self.glazing.as_mut().filter(|g| g.coming == Some(turn)) else { return Ok(()) };
        g.coming = None;
        g.eye = Some(eye?);
        g.owed = true;
        Ok(())
    }
    /// The glass could not go on: the frost is already under it, and takes its place in the same frame.
    pub fn break_glass(&mut self) {
        self.glass.jump(0.0);
        let _ = self.paint();
        let _ = self.pane.leave();
        if self.glazing.take().is_some_and(|g| g.since.elapsed() > Duration::from_secs(30)) {
            self.fails = 0;
        }
        self.retry = Some(Instant::now() + Duration::from_millis(500 << self.fails.min(7)));
        self.fails += 1;
    }
    /// Closed or open eyes: behind a game nothing is captured and nothing is drawn, and the last picture stays.
    pub fn attend(&mut self, gpu: Option<&Gpu>, covered: bool, secret: bool, mouth: &Mouth) {
        if secret != self.secret {
            self.secret = secret;
            self.weigh();
        }
        self.covered = covered;
        let Some(g) = &mut self.glazing else { return };
        if covered {
            g.coming = None;
            if let Some(e) = g.eye.take()
                && e.came.get() > 0
            {
                g.memory = Some((e.strip.clone(), [e.area.left, e.area.top]));
            }
        } else if g.eye.is_none()
            && g.coming.is_none()
            && let Some(gpu) = gpu
        {
            let turn = self.look(gpu, mouth);
            self.glazing.as_mut().unwrap().coming = Some(turn);
        }
    }
    /// What wakes it: a picture that came, a frame that Windows took.
    pub fn bells(&self) -> impl Iterator<Item = HANDLE> {
        let g = self.glazing.as_ref();
        [g.and_then(|g| g.eye.as_ref()).map(|e| e.bell()), g.filter(|g| g.busy).map(|g| g.chain.ready())].into_iter().flatten()
    }
    pub fn rang(&mut self, bell: HANDLE) {
        if let Some(g) = &mut self.glazing
            && g.chain.ready() == bell
        {
            g.busy = false;
        }
    }
    pub fn doubt_in(&self) -> Option<Duration> {
        self.glazing.as_ref()?.eye.as_ref()?.doubt_in()
    }

    /// Looks at what came and draws, if there is a reason to.
    pub fn draw(&mut self, gpu: &Gpu) -> Result<()> {
        let k = self.monitor.scale;
        let (area, pieces, rounds, ends) = (self.rest(), self.pieces(), self.rounds(), self.ends());
        let Some(g) = &mut self.glazing else { return Ok(()) };
        let reach = REACH * k;
        let near: Vec<RECT> = pieces.iter().flatten().map(|r| RECT { left: area.left + (r[0] - reach) as i32, top: area.top + (r[1] - reach) as i32, right: area.left + (r[2] + reach) as i32, bottom: area.top + (r[3] + reach) as i32 }).collect();
        if let Some(eye) = &mut g.eye {
            if eye.gone() {
                return Err(soleira_glass::gpu::fail("the monitor went away"));
            }
            if eye.blink(gpu, &near, &area)? || eye.in_doubt() {
                g.owed = true;
            }
            if eye.came.get() > 0 {
                g.memory = None;
            }
        }
        if !g.owed || g.busy || self.covered {
            return Ok(());
        }
        // nothing was seen yet: a frame now would be black
        let seen = g.eye.as_ref().filter(|e| e.came.get() > 0).map(|e| (&e.strip, [e.area.left, e.area.top]));
        let Some((strip, corner)) = seen.or(g.memory.as_ref().map(|m| (&m.0, m.1))) else { return Ok(()) };
        let thick = if self.side.upright() { self.bar.rect.right - self.bar.rect.left } else { self.bar.rect.bottom - self.bar.rect.top } as f32 / k;
        let mut tall = if self.style.dock() { thick - 6.0 } else { self.adjust.height.unwrap_or(thick - 6.0).min(thick - 2.0) };
        if let Some(d) = &self.dock {
            tall += (d.height() - tall) * self.rise.x;
        }
        let lens = self.dock.as_ref().and_then(Dock::lens);
        let mut look = Look::bar(tall);
        look.frost = self.haze.x;
        look.tint = std::array::from_fn(|i| self.stain[i].x);
        look.tint_to = std::array::from_fn(|i| self.stain[4 + i].x);
        let common = Own { refraction: self.refraction.x, frost: look.frost, shine: 1.0, clear: look.clear, tint: look.tint, alone: 0.0 };
        let t = self.tray.map(|s| s.x);
        let of_clock = Own { refraction: t[0], frost: t[1], shine: t[2], tint: [t[3], t[4], t[5], t[6]], alone: t[7], clear: t[8] };
        (look.ends, look.upright) = (ends, self.side.upright());
        look.pale = self.pale.x;
        // what is already inside another piece would swell its outline
        let free = free(&pieces);
        let slim = |((r, free), round): ((&Option<[f32; 4]>, f32), f32)| r.map(|r| (r, look.melt * k * (1.0 - free).powi(3))).map(|(r, e)| ([r[0] + e, r[1] + e, r[2] - e, r[3] - e], round));
        // the one of the clock closes over its own middle
        let mut pieces = pieces;
        if let Some(r) = pieces[TRAY].as_mut().filter(|_| self.hollow.x > 0.0) {
            let e = (r[2] - r[0]).min(r[3] - r[1]) / 2.0 * self.hollow.x;
            *r = [r[0] + e, r[1] + e, r[2] - e, r[3] - e];
        }
        let shapes: Vec<Piece> = pieces.iter().zip(free).zip(rounds).enumerate().filter_map(|(i, x)| slim(x).map(|(r, round)| (i, r, round))).filter(|(_, r, _)| r[2] - r[0] > 0.5 && r[3] - r[1] > 0.5).map(|(i, r, round)| Piece::new(r, round.max(1.0)).made_of(if i == TRAY { of_clock } else { common })).collect();
        if shapes.is_empty() {
            return Ok(());
        }
        let to = g.chain.target(gpu)?;
        let behind = Behind { strip, from: [(area.left - corner[0]) as f32, (area.top - corner[1]) as f32], linear: self.monitor.hdr.then_some(self.monitor.white) };
        g.material.draw(gpu, &to, (g.chain.width, g.chain.height), k, &behind, &shapes, &look, lens.as_ref(), &[], 1.0, true)?;
        g.chain.present().ok()?;
        if let Some(e) = &mut g.eye {
            e.drawn();
        }
        (g.owed, g.busy) = (false, true);
        self.frames += 1;
        if !g.ready {
            g.ready = true;
            self.weigh();
        }
        Ok(())
    }

    /// Back to its place right behind the bar, if something came between them.
    pub fn keep_place(&self) {
        if !soleira_glass::surface::is_behind(self.pane.hwnd, self.bar.hwnd) {
            let _ = soleira_glass::surface::behind(self.pane.hwnd, self.bar.hwnd);
        }
        if let Some(h) = self.hand.as_ref().filter(|h| h.shown())
            && !soleira_glass::surface::is_behind(h.hwnd, self.pane.hwnd)
        {
            let _ = soleira_glass::surface::behind(h.hwnd, self.pane.hwnd);
        }
    }
    pub fn place(&self) -> RECT {
        self.pane.area
    }
}
