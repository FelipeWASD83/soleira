//! One taskbar and what it wears: where its pieces are now, where they are going, and the glass when it has one.
use crate::pane::{Pane, Picture};
use crate::style::*;
use soleira_glass::eye::Eye;
use soleira_glass::gpu::Gpu;
use soleira_glass::material::{Behind, Look, Material, Piece};
use soleira_glass::monitor::Monitor;
use soleira_glass::spring::Spring;
use soleira_glass::surface::Chain;
use soleira_shell::bars::{Bar, Side};
use soleira_shell::parts::Parts;
use std::time::{Duration, Instant};
use windows::UI::Composition::Compositor;
use windows::Win32::Foundation::*;
use windows::core::Result;

/// room for the shadow, on the side of the desktop
const ABOVE: f32 = 40.0;
/// how far from a piece something still changes what is seen in it
const REACH: f32 = 48.0;
/// how often what is behind the glass is renewed; the movement of the pieces follows the monitor
const RENEW: f32 = 60.0;

/// The glass of one bar: what it sees and the frames it draws.
struct Glazing {
    material: Material,
    chain: Chain,
    eye: Option<Eye>,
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
    /// frost, veil, tint, line, shadow, the two colors, and the soft support
    levels: [Spring; 12],
    glass: Spring,
    pale: Spring,
    refraction: Spring,
    haze: Spring,
    stain: [Spring; 4],
    glazing: Option<Glazing>,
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
}

fn px(v: f32) -> Spring {
    Spring::new(v, 0.40, 0.80).eps(0.05)
}
fn part(v: f32) -> Spring {
    Spring::new(v, 0.32, 1.0).eps(0.002)
}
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
        let pane = Pane::new(comp, Dress::area(&bar.rect, side, monitor.scale), monitor.scale, around.light, side.upright())?;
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
            levels: [part(0.0); 12],
            glass: part(0.0),
            pale: part(0.0),
            refraction: part(1.0),
            haze: part(9.0),
            stain: [part(0.0); 4],
            glazing: None,
            bare: false,
            covered: false,
            secret: false,
            retry: None,
            fails: 0,
            frames: 0,
            moving: true,
        };
        d.aim();
        d.land();
        d.paint()?;
        d.pane.show(bar.hwnd);
        Ok(d)
    }

    fn area(bar: &RECT, side: Side, scale: f32) -> RECT {
        let more = (ABOVE * scale).round() as i32;
        match side {
            Side::Bottom => RECT { top: bar.top - more, ..*bar },
            Side::Top => RECT { bottom: bar.bottom + more, ..*bar },
            Side::Left => RECT { right: bar.right + more, ..*bar },
            Side::Right => RECT { left: bar.left - more, ..*bar },
        }
    }
    /// Whether this dress still fits a bar, or another one has to be made.
    pub fn fits(&self, bar: &Bar, m: &Monitor, around: &Around) -> bool {
        let size = |r: &RECT| (r.right - r.left, r.bottom - r.top);
        let same = m.scale == self.monitor.scale && m.hdr == self.monitor.hdr && m.white == self.monitor.white && m.handle == self.monitor.handle && m.rect == self.monitor.rect && m.luid == self.monitor.luid;
        bar.hwnd == self.bar.hwnd && same && size(&bar.rect) == size(&self.bar.rect) && Side::of(&bar.rect, &m.rect) == self.side && around.light == self.around.light
    }

    pub fn wear(&mut self, style: Style, adjust: Adjust, around: Around) {
        if (style, adjust, around) != (self.style, self.adjust, self.around) {
            (self.style, self.adjust, self.around) = (style, adjust, around);
            self.aim();
        }
    }
    pub fn know(&mut self, parts: Parts) {
        if parts != self.parts {
            self.parts = parts;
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
        self.pane.slide(Dress::area(&rect, self.side, self.monitor.scale));
    }

    fn room(&self) -> Room {
        let (a, k) = (&self.pane.area, self.monitor.scale);
        let at = |r: &RECT| [r.left - a.left, r.top - a.top, r.right - a.left, r.bottom - a.top].map(|v| v as f32 / k);
        let b = &self.bar.rect;
        let part = |r: &RECT| at(&RECT { left: b.left + r.left, top: b.top + r.top, right: b.left + r.right, bottom: b.top + r.bottom });
        Room { bar: at(b), side: self.side, programs: self.parts.programs.iter().map(part).collect(), tray: self.parts.tray.as_ref().map(part) }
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
        self.radius.to = plan.radius * k;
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
            self.stain.iter_mut().zip(g.tint).for_each(|(s, v)| s.to = v);
        }
        self.moving = true;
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

    fn springs(&mut self) -> impl Iterator<Item = &mut Spring> {
        self.edges.iter_mut().flatten().chain(&mut self.levels).chain(&mut self.stain).chain([&mut self.radius, &mut self.glass, &mut self.pale, &mut self.refraction, &mut self.haze])
    }
    /// Goes there at once.
    pub fn land(&mut self) {
        self.springs().for_each(|s| s.jump(s.to));
    }
    pub fn moving(&self) -> bool {
        self.moving
    }

    /// Moves on. `calm`: the person asked Windows for less movement.
    pub fn step(&mut self, dt: f32, calm: bool) -> Result<()> {
        if !self.moving {
            return Ok(());
        }
        if calm {
            self.land();
        }
        let mut going = false;
        for s in self.springs() {
            going |= s.step(dt, false);
        }
        self.moving = going;
        if !going {
            let plan = plan(self.style, &self.adjust, &self.around, &self.room());
            for i in 0..MOST {
                self.here[i] = plan.pieces[i].is_some();
            }
            if self.glass.x == 0.0 && !self.wants_glass() && self.glazing.is_some() {
                self.pane.leave()?;
                self.glazing = None;
            }
        }
        if let Some(g) = &mut self.glazing {
            g.owed = true;
        }
        self.paint()
    }

    fn pieces(&self) -> [Option<[f32; 4]>; MOST] {
        std::array::from_fn(|i| self.here[i].then(|| self.edges[i].map(|s| s.x)))
    }
    fn paint(&mut self) -> Result<()> {
        let l = self.levels.map(|s| s.x);
        let levels = Levels { frost: l[0], veil: l[1], tint: l[2], line: l[3], shadow: l[4], from: [l[5], l[6], l[7]], to: [l[8], l[9], l[10]], soft: l[11] };
        let pieces = self.pieces();
        let free = free(&pieces);
        let p = Picture { pieces, free, radius: self.radius.x, levels, glass: self.glass.x };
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
    pub fn glaze(&mut self, gpu: &Gpu) -> Result<()> {
        self.retry = None;
        let size = self.pane.size();
        let chain = Chain::new(gpu, size.Width as u32, size.Height as u32, false)?;
        self.pane.take(&chain)?;
        let mut g = Glazing { material: Material::new(gpu)?, chain, eye: None, busy: false, owed: false, ready: false, since: Instant::now() };
        g.eye = Some(self.look(gpu)?);
        self.glazing = Some(g);
        Ok(())
    }
    /// Where the drawing is when the bar is in its place. The glass always sees what is there, also while it slides: past
    /// the end of the monitor there is nothing to see.
    fn rest(&self) -> RECT {
        let (m, b) = (&self.monitor.rect, &self.bar.rect);
        let (dx, dy) = ((m.left - b.left).max(0) + (m.right - b.right).min(0), (m.top - b.top).max(0) + (m.bottom - b.bottom).min(0));
        Dress::area(&RECT { left: b.left + dx, top: b.top + dy, right: b.right + dx, bottom: b.bottom + dy }, self.side, self.monitor.scale)
    }
    fn look(&self, gpu: &Gpu) -> Result<Eye> {
        let eye = Eye::open(gpu, &self.monitor, self.rest(), RENEW)?;
        eye.leave_out(&[self.pane.hwnd, self.bar.hwnd])?;
        eye.start()?;
        Ok(eye)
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
    pub fn attend(&mut self, gpu: Option<&Gpu>, covered: bool, secret: bool) -> Result<()> {
        if secret != self.secret {
            self.secret = secret;
            self.weigh();
        }
        self.covered = covered;
        let awake = !covered;
        if let (Some(g), Some(gpu)) = (&self.glazing, gpu)
            && g.eye.is_some() != awake
        {
            let eye = if awake { Some(self.look(gpu)?) } else { None };
            self.glazing.as_mut().unwrap().eye = eye;
        }
        Ok(())
    }
    /// What wakes it: a picture that came, a frame that Windows took.
    pub fn bells(&self) -> impl Iterator<Item = HANDLE> {
        let g = self.glazing.as_ref();
        [g.and_then(|g| g.eye.as_ref()).map(Eye::bell), g.filter(|g| g.busy).map(|g| g.chain.ready())].into_iter().flatten()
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
        let (area, pieces) = (self.rest(), self.pieces());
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
            // nothing was seen yet: a frame now would be black
            if eye.came.get() == 0 {
                return Ok(());
            }
        } else {
            return Ok(());
        }
        if !g.owed || g.busy {
            return Ok(());
        }
        let eye = g.eye.as_mut().unwrap();
        let thick = if self.side.upright() { self.bar.rect.right - self.bar.rect.left } else { self.bar.rect.bottom - self.bar.rect.top } as f32 / k;
        let mut look = Look::bar(self.adjust.height.unwrap_or(thick - 6.0).min(thick - 2.0));
        look.depth *= self.refraction.x;
        look.frost = self.haze.x;
        look.tint = self.stain.map(|s| s.x);
        look.pale = self.pale.x;
        let round = self.radius.x;
        // what is already inside another piece would swell its outline
        let free = free(&pieces);
        let slim = |(r, free): (&Option<[f32; 4]>, f32)| r.map(|r| (r, look.melt * k * (1.0 - free).powi(3))).map(|(r, e)| [r[0] + e, r[1] + e, r[2] - e, r[3] - e]);
        let shapes: Vec<Piece> = pieces.iter().zip(free).filter_map(slim).filter(|r| r[2] - r[0] > 0.5 && r[3] - r[1] > 0.5).map(|r| Piece::new(r, round.max(1.0))).collect();
        if shapes.is_empty() {
            return Ok(());
        }
        let to = g.chain.target(gpu)?;
        let behind = Behind { strip: &eye.strip, from: [(area.left - eye.area.left) as f32, (area.top - eye.area.top) as f32], linear: self.monitor.hdr.then_some(self.monitor.white) };
        g.material.draw(gpu, &to, (g.chain.width, g.chain.height), k, &behind, &shapes, &look, None, &[], 1.0, true)?;
        g.chain.present().ok()?;
        eye.drawn();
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
    }
    pub fn place(&self) -> RECT {
        self.pane.area
    }
}
