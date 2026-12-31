//! The dock: what is on it, where each thing is now and where it goes. Lengths are units (1 at 100% scale). Everything is
//! told along the edge of the monitor and in from it, so one arithmetic serves the four sides.
use crate::ink::{Ink, Tile, margin};
use crate::style::Adjust;
use soleira_glass::material::{Lens, Piece};
use soleira_glass::spring::Spring;
use soleira_shell::art::{Looks, named};
use soleira_shell::bars::Side;
use std::collections::HashMap;
use std::f32::consts::PI;
use std::time::{Duration, Instant};
use windows::Foundation::Numerics::{Vector2, Vector3};
use windows::UI::Color;
use windows::UI::Composition::*;
use windows::core::{Interface, Result};

/// how far from the pointer an icon still grows
const REACH: f32 = 150.0;
const MOST: f32 = 1.55;
/// icons never get smaller than this: past it, the last ones go into one button
pub const LEAST: f32 = 28.0;
/// between the dock and the tray
const APART: f32 = 12.0;
/// a program that takes longer than this to show a window stops hopping
const PATIENCE: Duration = Duration::from_secs(6);

/// The sizes of a dock whose icons are `side` wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    pub side: f32,
    pub gap: f32,
    pub pad: f32,
    pub top: f32,
    pub under: f32,
    pub height: f32,
}
impl Sizes {
    pub fn of(side: f32, height: Option<f32>) -> Sizes {
        let f = side / 44.0;
        let (top, under) = (12.0 * f, (16.0 * f).max(12.5));
        // more height goes to both sides of the icons
        let more = height.map_or(0.0, |h| ((h - side - top - under) / 2.0).max(-top.min(under - 12.5)));
        let (top, under) = (top + more, under + more);
        Sizes { side, gap: 15.0 * f, pad: 15.0 * f, top, under, height: side + top + under }
    }
    /// How far from the edge of the monitor a dock with these choices is, and how tall, while there is room for all of it.
    pub fn stands(a: &Adjust) -> [f32; 2] {
        [a.gap.unwrap_or(6.0).min(60.0), Sizes::of(a.icons.unwrap_or(44.0), a.height).height]
    }
    pub fn step(&self) -> f32 {
        self.side + self.gap
    }
    pub fn line(&self) -> f32 {
        self.gap + 4.0
    }
    pub fn width(&self, icons: usize, lines: usize) -> f32 {
        icons as f32 * self.step() + lines as f32 * self.line() - self.gap + 2.0 * self.pad
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum What {
    Start,
    App(String),
    /// the ones that do not fit
    More,
    Line,
    Trash,
}

/// What a program shows on the dock.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Told {
    pub windows: usize,
    pub count: Option<u32>,
    /// it wants to be looked at
    pub calls: bool,
}

/// The pictures of the dock, shared by the docks of all monitors: by name, side in pixels and theme.
#[derive(Default)]
pub struct Tiles {
    pub all: HashMap<(String, u32, bool), Tile>,
    /// which things of Windows wear a drawing of ours
    pub looks: Looks,
    badges: HashMap<(Option<u32>, u32), Tile>,
}
impl Tiles {
    /// The picture of something nearest to a size, whatever the theme.
    pub fn near(&self, name: &str, side: f32, light: bool) -> Option<(u32, Tile)> {
        let name = named(name, &self.looks);
        self.all.iter().filter(|(k, _)| k.0 == name && k.2 == light).min_by(|a, b| (a.0.1 as f32 - side).abs().total_cmp(&(b.0.1 as f32 - side).abs())).map(|(k, t)| (k.1, t.clone()))
    }
    fn badge(&mut self, ink: &Ink, n: Option<u32>, h: f32) -> Option<Tile> {
        let key = (n.map(|n| n.min(100)), h.round() as u32);
        if !self.badges.contains_key(&key) {
            self.badges.insert(key, ink.badge(n, h).ok()?);
        }
        self.badges.get(&key).cloned()
    }
}

/// What it takes to draw a dock. Without the ink there is none.
pub struct Shop {
    pub ink: Option<Ink>,
    pub tiles: Tiles,
    /// the Recycle Bin has something
    pub full: bool,
}

struct Art {
    root: ContainerVisual,
    picture: SpriteVisual,
    mark: ShapeVisual,
    pill: CompositionRoundedRectangleGeometry,
    badge: SpriteVisual,
    /// side in pixels of the tile that is on it, and whether it is there
    on: Option<u32>,
    badge_size: [f32; 2],
}
struct Item {
    what: What,
    /// 0 to 1: how much room it has
    here: Spring,
    /// how far it still is from its place, after the order changed
    slide: Spring,
    hop: Spring,
    press: Spring,
    /// the mark of an open program, and how long it is
    open: Spring,
    wide: Spring,
    badge: Spring,
    told: Told,
    opening: Option<Instant>,
    art: Art,
}

/// An item held by the pointer.
#[derive(Clone, Debug)]
pub struct Drag {
    pub id: String,
    /// from the pointer to the middle of the icon
    grab: [f32; 2],
    pub off: bool,
}

/// Where things are, along the edge (0 at the middle of the dock) and in from it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Wave {
    at: f32,
    much: f32,
}
impl Wave {
    /// Places are the integral of the size, counted from the pointer: what is under the mouse never slides away from it,
    /// however slowly it moves.
    fn place(&self, u: f32) -> f32 {
        let d = (u - self.at).clamp(-REACH, REACH);
        u + self.much * 0.5 * (d + REACH / PI * (PI * d / REACH).sin())
    }
    fn size(&self, u: f32) -> f32 {
        let d = (u - self.at).abs() / REACH;
        1.0 + if d < 1.0 { self.much * 0.5 * (1.0 + (PI * d).cos()) } else { 0.0 }
    }
    /// The rest place that is under a point now.
    fn undo(&self, x: f32) -> f32 {
        let (mut a, mut b) = (x - 2.0 * REACH, x + 2.0 * REACH);
        for _ in 0..40 {
            let m = (a + b) / 2.0;
            if self.place(m) < x { a = m } else { b = m }
        }
        (a + b) / 2.0
    }
}

/// How big the icons are, how many of the programs show, and whether the rest goes into a button.
pub fn fit(programs: usize, room: f32, side: f32, height: Option<f32>) -> (f32, usize) {
    // Start and the trash are always there
    let long = |side: f32, n: usize| Sizes::of(side, height).width(n + 2, 2);
    let mut s = side;
    while s > LEAST && long(s, programs) > room {
        s -= 1.0;
    }
    let s = s.max(LEAST.min(side));
    let mut n = programs;
    // the button takes the place of one more
    while n > 0 && long(s, n + (n < programs) as usize) > room {
        n -= 1;
    }
    (s, n)
}

/// What there is to show, as the program knows it.
pub struct Shelf<'a> {
    /// the programs, in their order
    pub row: &'a [String],
    pub told: &'a HashMap<String, Told>,
    pub active: Option<&'a str>,
}

pub struct Dock {
    comp: Compositor,
    top: ContainerVisual,
    side: Side,
    k: f32,
    light: bool,
    /// pixels of the drawing
    area: [f32; 2],
    adjust: Adjust,
    calm: bool,
    items: Vec<Item>,
    /// the ones that are in the button of the rest
    pub rest: Vec<String>,
    /// side of the icons, middle of the dock, how much the wave is awake, and where it is
    icon: Spring,
    center: Spring,
    wave: Spring,
    at: Spring,
    /// 0 on the screen, 1 behind the edge
    out: Spring,
    lens: [Spring; 2],
    lensed: Spring,
    hue: [Spring; 3],
    /// the wave stays where the keyboard is
    pub focus: Option<What>,
    /// the outline of what has the keyboard, made the first time it is needed
    ring: Option<(ShapeVisual, CompositionRoundedRectangleGeometry)>,
    pointer: Option<[f32; 2]>,
    pressed: Option<What>,
    pub drag: Option<Drag>,
    active: Option<String>,
    /// where along the monitor the dock may be
    room: [f32; 2],
    middle: f32,
    /// 0 to 1: how much of the dock there is while a bar becomes it
    rise: f32,
    painted: bool,
}

fn unit(v: f32) -> Spring {
    Spring::new(v, 0.34, 0.86).eps(0.002)
}
fn far(v: f32, response: f32) -> Spring {
    Spring::new(v, response, 0.86).eps(0.02)
}
fn shade(c: [f32; 3], a: f32) -> Color {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color { A: b(a), R: b(c[0]), G: b(c[1]), B: b(c[2]) }
}

impl Item {
    fn new(comp: &Compositor, top: &ContainerVisual, what: What, light: bool) -> Result<Item> {
        let root = comp.CreateContainerVisual()?;
        let mark = comp.CreateShapeVisual()?;
        let pill = comp.CreateRoundedRectangleGeometry()?;
        let fill = comp.CreateSpriteShapeWithGeometry(&pill)?;
        let ink = if light { [0.1; 3] } else { [1.0; 3] };
        fill.SetFillBrush(&comp.CreateColorBrushWithColor(shade(ink, if what == What::Line { 0.26 } else { 0.9 }))?)?;
        mark.Shapes()?.Append(&fill)?;
        let (picture, badge) = (comp.CreateSpriteVisual()?, comp.CreateSpriteVisual()?);
        for v in [mark.cast::<Visual>()?, picture.cast()?, badge.cast()?] {
            root.Children()?.InsertAtTop(&v)?;
        }
        top.Children()?.InsertAtTop(&root)?;
        let art = Art { root, picture, mark, pill, badge, on: None, badge_size: [0.0; 2] };
        let here = Spring::new(0.0, 0.38, 0.80).eps(0.002);
        Ok(Item { what, here, slide: far(0.0, 0.34), hop: Spring::new(0.0, 0.46, 0.42).eps(0.04), press: Spring::new(0.0, 0.16, 0.8).eps(0.004), open: unit(0.0), wide: unit(0.0), badge: Spring::new(0.0, 0.32, 0.62).eps(0.004), told: Told::default(), opening: None, art })
    }
    fn springs(&mut self) -> [&mut Spring; 7] {
        [&mut self.here, &mut self.slide, &mut self.hop, &mut self.press, &mut self.open, &mut self.wide, &mut self.badge]
    }
    fn width(&self, s: &Sizes) -> f32 {
        self.here.x.max(0.0) * if self.what == What::Line { s.line() } else { s.step() }
    }
    pub fn key(&self, full: bool) -> Option<String> {
        Some(match &self.what {
            What::Start => ":start".into(),
            What::More => ":more".into(),
            What::Trash => if full { ":trash-full" } else { ":trash" }.into(),
            What::App(id) => id.clone(),
            What::Line => return None,
        })
    }
}

impl Dock {
    pub fn new(comp: &Compositor, top: &ContainerVisual, side: Side, k: f32, area: [f32; 2], light: bool) -> Dock {
        let one = |v| Spring::new(v, 0.30, 0.9).eps(0.002);
        Dock {
            comp: comp.clone(),
            top: top.clone(),
            side,
            k,
            light,
            area,
            adjust: Adjust::default(),
            calm: false,
            items: vec![],
            rest: vec![],
            icon: far(44.0, 0.36),
            center: far(0.0, 0.40),
            wave: one(0.0),
            at: Spring::new(0.0, 0.07, 1.0).eps(0.01),
            out: Spring::new(0.0, 0.42, 0.92).eps(0.001),
            lens: [far(0.0, 0.34), far(0.0, 0.34)],
            lensed: one(0.0),
            hue: [one(1.0); 3],
            focus: None,
            ring: None,
            pointer: None,
            pressed: None,
            drag: None,
            active: None,
            room: [0.0, 1000.0],
            middle: 500.0,
            rise: 0.0,
            painted: false,
        }
    }

    // -------------------------------------------------------------------------------------------- where things are

    fn sizes(&self) -> Sizes {
        Sizes::of(self.icon.x, self.adjust.height.map(|h| h * self.icon.x / self.adjust.icons.unwrap_or(44.0)))
    }
    fn lift(&self) -> f32 {
        self.adjust.gap.unwrap_or(6.0).min(60.0)
    }
    fn wave(&self) -> Wave {
        Wave { at: self.at.x, much: self.wave.x * if self.calm { 0.0 } else { MOST - 1.0 } }
    }
    fn long(&self) -> f32 {
        let s = self.sizes();
        self.items.iter().map(|i| i.width(&s)).sum::<f32>() - s.gap + 2.0 * s.pad
    }
    /// Middle of each item at rest, from the middle of the dock.
    fn places(&self) -> Vec<f32> {
        let s = self.sizes();
        let mut from = -self.long() / 2.0 + s.pad - s.gap / 2.0;
        self.items
            .iter()
            .map(|i| {
                let w = i.width(&s);
                from += w;
                from - w / 2.0 + i.slide.x
            })
            .collect()
    }
    /// How far in the dock is: less while it goes away.
    fn deep(&self) -> f32 {
        self.lift() - self.out.x * (self.sizes().height + self.lift() + 30.0)
    }
    /// A box given along (from the start of the monitor) and in from the edge, in pixels of the drawing.
    fn turn(&self, along: [f32; 2], deep: [f32; 2]) -> [f32; 4] {
        let (a, d) = (along.map(|v| v * self.k), deep.map(|v| v * self.k));
        let [w, h] = self.area;
        match self.side {
            Side::Bottom => [a[0], h - d[1], a[1], h - d[0]],
            Side::Top => [a[0], d[0], a[1], d[1]],
            Side::Left => [d[0], a[0], d[1], a[1]],
            Side::Right => [w - d[1], a[0], w - d[0], a[1]],
        }
    }
    /// A point of the drawing, along and in.
    fn from(&self, p: [f32; 2]) -> [f32; 2] {
        let [w, h] = self.area;
        let (a, d) = match self.side {
            Side::Bottom => (p[0], h - p[1]),
            Side::Top => (p[0], p[1]),
            Side::Left => (p[1], p[0]),
            Side::Right => (p[1], w - p[0]),
        };
        [a / self.k, d / self.k]
    }
    pub fn panel(&self) -> [f32; 4] {
        let (w, half, s) = (self.wave(), self.long() / 2.0, self.sizes());
        let d = self.deep();
        self.turn([self.center.x + w.place(-half), self.center.x + w.place(half)], [d, d + s.height])
    }
    /// The same with nothing moving and nobody on it: where a bar should go to become the dock.
    pub fn home(&self) -> [f32; 4] {
        let s = Sizes::of(self.icon.to, self.adjust.height.map(|h| h * self.icon.to / self.adjust.icons.unwrap_or(44.0)));
        let icons = self.items.iter().filter(|i| i.here.to > 0.5 && i.what != What::Line).count();
        let half = s.width(icons, self.items.iter().filter(|i| i.here.to > 0.5 && i.what == What::Line).count()) / 2.0;
        self.turn([self.center.to - half, self.center.to + half], [self.lift(), self.lift() + s.height])
    }
    pub fn radius(&self) -> f32 {
        self.adjust.corners.unwrap_or(26.0 * (self.icon.x / 44.0).sqrt()).min(self.sizes().height / 2.0) * self.k
    }
    /// From the edge of the monitor to past everything it may draw, in units.
    pub fn reach(&self) -> f32 {
        let s = self.sizes();
        self.lift() + if self.calm { s.height } else { s.height.max(s.under + s.side * MOST) } + 9.0
    }
    pub fn height(&self) -> f32 {
        self.sizes().height
    }
    /// Middle along, size, and how far in its base is.
    fn icon_at(&self, i: usize, places: &[f32]) -> (f32, f32, f32) {
        let (s, w, item) = (self.sizes(), self.wave(), &self.items[i]);
        let u = places[i];
        let (a, b) = (w.place(u - s.side / 2.0), w.place(u + s.side / 2.0));
        let size = s.side * w.size(u).min((b - a) / s.side + 0.02);
        (self.center.x + (a + b) / 2.0, size * item.here.x.clamp(0.0, 1.1) * (1.0 - 0.09 * item.press.x), self.deep() + s.under + item.hop.x + size * 0.045 * item.press.x)
    }
    /// The box of an item on the drawing, in pixels.
    pub fn box_of(&self, what: &What) -> Option<[f32; 4]> {
        let i = self.items.iter().position(|i| i.what == *what)?;
        let (c, s, d) = self.icon_at(i, &self.places());
        Some(self.turn([c - s / 2.0, c + s / 2.0], [d, d + s]))
    }
    /// The drop of glass under the program in front.
    fn drop_box(&self) -> [f32; 4] {
        let (s, w) = (self.sizes(), self.wave());
        let (a, b) = (self.lens[0].x, self.lens[1].x);
        let size = s.side * w.size((a + b) / 2.0);
        let m = 6.0 * s.side / 44.0;
        let d = self.deep();
        // it stays inside the panel even when the icon grows out of it
        self.turn([self.center.x + w.place(a), self.center.x + w.place(b)], [d + s.under - m + 1.5, d + s.under + size.min(s.height - s.under - s.top) + m])
    }
    fn round_drop(&self) -> f32 {
        17.0 * self.icon.x / 44.0 * self.k
    }
    pub fn lens(&self) -> Option<Lens> {
        let much = self.lensed.x * ((self.rise - 0.6) / 0.4).clamp(0.0, 1.0);
        (much > 0.004).then(|| {
            let h = self.hue.map(|s| s.x);
            Lens { piece: Piece::new(self.drop_box(), self.round_drop()), bevel: 11.0, depth: 15.0, veil: 0.15, color: [h[0], h[1], h[2], 0.72], presence: much }
        })
    }
    /// Box, corners and strength of the plate that takes the place of the drop where there is no glass.
    pub fn plate(&self) -> ([f32; 4], f32, f32) {
        (self.drop_box(), self.round_drop(), self.lensed.x * ((self.rise - 0.6) / 0.4).clamp(0.0, 1.0))
    }
    /// What takes the mouse: the panel and the icons that grow out of it, with their corners. In pixels of the drawing.
    pub fn hot(&self) -> Vec<([f32; 4], f32)> {
        if self.rise < 0.5 || self.out.x > 0.6 {
            return vec![];
        }
        let p = self.panel();
        let mut out = vec![(p, self.radius())];
        let places = self.places();
        for i in 0..self.items.len() {
            let (c, s, d) = self.icon_at(i, &places);
            let b = self.turn([c - s / 2.0, c + s / 2.0], [d, d + s]);
            if self.items[i].what != What::Line && (b[0] < p[0] || b[1] < p[1] || b[2] > p[2] || b[3] > p[3]) {
                out.push((b, 9.0 * self.k));
            }
        }
        out
    }
    /// Where everything is, for the diary of the batteries.
    pub fn seats(&self) -> String {
        self.items.iter().filter(|i| i.what != What::Line).filter_map(|i| Some((i, self.box_of(&i.what)?))).map(|(i, b)| format!("{:?}={},{}", i.what, ((b[0] + b[2]) / 2.0) as i32, ((b[1] + b[3]) / 2.0) as i32)).collect::<Vec<_>>().join(" ; ")
    }
    pub fn asleep(&self) -> bool {
        self.wave.x == 0.0
    }
    pub fn hit(&self, p: [f32; 2]) -> Option<What> {
        let [a, _] = self.from(p);
        let u = self.wave().undo(a - self.center.x);
        let s = self.sizes();
        let places = self.places();
        self.items.iter().zip(places).filter(|(i, _)| i.what != What::Line && i.here.to > 0.5).map(|(i, m)| (i, (m - u).abs())).filter(|(_, d)| *d <= s.step() / 2.0 + 0.5).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i.what.clone())
    }

    // --------------------------------------------------------------------------------------------- what it is told

    /// `room`: from where to where along the monitor, in units; `middle`: where it would rather be.
    pub fn wear(&mut self, adjust: Adjust, room: [f32; 2], middle: f32, calm: bool) {
        self.adjust = adjust;
        self.calm = calm;
        (self.room, self.middle) = (room, middle);
    }
    pub fn tell(&mut self, shelf: &Shelf) -> Result<()> {
        let side = self.adjust.icons.unwrap_or(44.0);
        // the wave makes it longer on both sides, and it must not reach the tray
        let grow = if self.calm { 0.0 } else { (MOST - 1.0) * REACH / 2.0 };
        let left = self.room[1] - self.room[0] - 2.0 * APART - 2.0 * grow;
        let (side, shown) = fit(shelf.row.len(), left, side, self.adjust.height);
        self.rest = shelf.row[shown..].to_vec();
        self.icon.to = side;
        let mut want = vec![What::Start, What::Line];
        want.extend(shelf.row[..shown].iter().cloned().map(What::App));
        if !self.rest.is_empty() {
            want.push(What::More);
        }
        if want.len() == 2 {
            want.pop();
        }
        want.extend([What::Line, What::Trash]);

        // who leaves stays where it was until it has no room left
        let before: HashMap<What, f32> = self.items.iter().zip(self.places()).map(|(i, p)| (i.what.clone(), p)).filter(|x| x.0 != What::Line).collect();
        let mut old: Vec<Option<Item>> = std::mem::take(&mut self.items).into_iter().map(Some).collect();
        let first = old.is_empty();
        let mut lines = 0;
        for w in &want {
            let nth = if *w == What::Line { lines += 1; lines - 1 } else { 0 };
            let found = old.iter().enumerate().filter(|(_, i)| i.as_ref().is_some_and(|i| i.what == *w)).map(|x| x.0).nth(if *w == What::Line { 0 } else { nth });
            let mut item = match found.and_then(|i| old[i].take()) {
                Some(i) => i,
                None => Item::new(&self.comp, &self.top, w.clone(), self.light)?,
            };
            item.here.to = 1.0;
            self.items.push(item);
        }
        for (n, i) in old.into_iter().enumerate() {
            if let Some(mut i) = i
                && i.here.x > 0.01
            {
                i.here.to = 0.0;
                self.items.insert(n.min(self.items.len()), i);
            }
        }
        if first {
            self.items.iter_mut().for_each(|i| i.here.jump(1.0));
            self.icon.jump(side);
        }
        self.settle_places(&before);

        self.active = shelf.active.map(String::from);
        for i in &mut self.items {
            let t = match &i.what {
                What::App(id) => shelf.told.get(id).copied().unwrap_or_default(),
                What::More => Told { windows: 0, count: None, calls: self.rest.iter().any(|r| shelf.told.get(r).is_some_and(|t| t.calls || t.count.is_some())) },
                _ => continue,
            };
            if t.windows > i.told.windows {
                i.opening = None;
            }
            if t.calls && !i.told.calls {
                i.hop.v += 150.0;
            }
            let front = matches!(&i.what, What::App(id) if Some(id) == self.active.as_ref());
            i.told = t;
            i.open.to = (t.windows > 0) as u8 as f32;
            i.wide.to = front as u8 as f32;
            i.badge.to = (t.calls || t.count.is_some()) as u8 as f32;
        }
        self.aim();
        if first {
            self.land();
        }
        self.painted = false;
        Ok(())
    }
    /// Things that changed their place start from where they were seen.
    fn settle_places(&mut self, before: &HashMap<What, f32>) {
        self.items.iter_mut().for_each(|i| {
            i.slide.x = 0.0;
        });
        let now = self.places();
        for (i, p) in self.items.iter_mut().zip(now) {
            if let Some(b) = before.get(&i.what) {
                i.slide.x = if (b - p).abs() < 0.02 { 0.0 } else { b - p };
            }
            i.slide.to = 0.0;
        }
    }
    /// The programs in another order, while one of them is held.
    pub fn reorder(&mut self, row: &[String]) {
        let before: HashMap<What, f32> = self.items.iter().zip(self.places()).map(|(i, p)| (i.what.clone(), p)).collect();
        let rank = |w: &What| match w {
            What::App(id) => row.iter().position(|r| r == id),
            _ => None,
        };
        let slots: Vec<usize> = (0..self.items.len()).filter(|i| rank(&self.items[*i].what).is_some()).collect();
        let mut apps: Vec<Item> = vec![];
        for i in slots.iter().rev() {
            apps.push(self.items.remove(*i));
        }
        apps.sort_by_key(|i| rank(&i.what));
        for (slot, i) in slots.into_iter().zip(apps) {
            self.items.insert(slot, i);
        }
        self.settle_places(&before);
        self.aim();
    }
    pub fn color(&mut self, c: [f32; 3]) {
        self.hue.iter_mut().zip(c).for_each(|(s, v)| s.to = v);
        if self.lensed.x < 0.01 {
            self.hue.iter_mut().for_each(|s| s.jump(s.to));
        }
    }
    /// Points everything to where it should be going.
    fn aim(&mut self) {
        let s = Sizes::of(self.icon.to, None);
        let half = {
            let long: f32 = self.items.iter().filter(|i| i.here.to > 0.5).map(|i| if i.what == What::Line { s.line() } else { s.step() }).sum();
            (long - s.gap + 2.0 * s.pad) / 2.0
        };
        let grow = if self.calm { 0.0 } else { (MOST - 1.0) * REACH / 2.0 };
        let (lo, hi) = (self.room[0] + APART + half + grow, self.room[1] - APART - half - grow);
        self.center.to = if lo > hi { (lo + hi) / 2.0 } else { self.middle.clamp(lo, hi) };
        // the drop goes to where its icon will be, not to where it passes
        let mut from = -half + s.pad - s.gap / 2.0;
        let mut under = None;
        for i in self.items.iter().filter(|i| i.here.to > 0.5) {
            let w = if i.what == What::Line { s.line() } else { s.step() };
            let on = match (&i.what, &self.active) {
                (What::App(id), Some(a)) => id == a,
                (What::More, Some(a)) => self.rest.contains(a),
                _ => false,
            };
            if on {
                under = Some(from + w / 2.0);
            }
            from += w;
        }
        if let Some(u) = under {
            let reach = s.side / 2.0 + 6.0 * s.side / 44.0;
            let to = [u - reach, u + reach];
            if self.lensed.x < 0.01 {
                self.lens = [far(to[0], 0.34), far(to[1], 0.34)];
            } else if (to[0] - self.lens[0].to).abs() > 1.0 {
                // the end in front leaves first and the other follows: a drop, not a box
                let right = to[0] > self.lens[0].x;
                let make = |old: &Spring, to: f32, quick: bool| {
                    let mut n = Spring::new(old.x, if quick { 0.26 } else { 0.40 }, 0.84).eps(0.02);
                    (n.v, n.to) = (old.v, to);
                    n
                };
                self.lens = [make(&self.lens[0], to[0], !right), make(&self.lens[1], to[1], right)];
            } else {
                (self.lens[0].to, self.lens[1].to) = (to[0], to[1]);
            }
        }
        self.lensed.to = under.is_some() as u8 as f32;
    }

    // -------------------------------------------------------------------------------------------- the hand on it

    /// The pointer, in pixels of the drawing; none when it left.
    pub fn point(&mut self, p: Option<[f32; 2]>) {
        self.pointer = p.map(|p| self.from(p));
        self.focus = None;
        match self.pointer {
            Some([a, _]) => {
                let at = a - self.center.x;
                if self.wave.x < 0.02 {
                    self.at.jump(at);
                }
                self.at.to = at;
                self.wave.to = 1.0;
            }
            None if self.drag.is_none() => self.wave.to = 0.0,
            None => {}
        }
    }
    /// The keyboard is on an item, as if the pointer were.
    pub fn attend(&mut self, w: Option<What>) {
        if self.pointer.is_some() || self.focus == w {
            return;
        }
        let at = w.as_ref().and_then(|w| self.items.iter().position(|i| i.what == *w)).map(|i| self.places()[i]);
        if let Some(at) = at {
            if self.wave.x < 0.02 {
                self.at.jump(at);
            }
            self.at.to = at;
        }
        self.wave.to = at.is_some() as u8 as f32;
        self.focus = w;
    }
    pub fn press(&mut self, w: Option<What>) {
        self.pressed = w;
        for i in &mut self.items {
            i.press.to = (self.pressed.as_ref() == Some(&i.what)) as u8 as f32;
        }
    }
    /// It is opening something: hops until there is a window.
    pub fn opens(&mut self, w: &What) {
        if let Some(i) = self.items.iter_mut().find(|i| i.what == *w) {
            i.opening = Some(Instant::now());
            i.hop.v += 170.0;
        }
    }
    pub fn grab(&mut self, id: &str, p: [f32; 2]) {
        let w = What::App(id.into());
        let Some(i) = self.items.iter().position(|i| i.what == w) else { return };
        let (c, s, d) = self.icon_at(i, &self.places());
        let [a, deep] = self.from(p);
        self.drag = Some(Drag { id: id.into(), grab: [c - a, d + s / 2.0 - deep], off: false });
        self.press(None);
    }
    /// Where the held program would fall among the others, or none when it was taken out of the dock.
    pub fn over(&mut self, p: [f32; 2]) -> Option<usize> {
        self.point(Some(p));
        let [_, deep] = self.pointer?;
        let off = deep > self.lift() + self.sizes().height + 46.0;
        let d = self.drag.as_mut()?;
        d.off = off;
        let id = d.id.clone();
        self.wave.to = if off { 0.0 } else { 1.0 };
        let u = self.wave().undo(self.pointer?[0] - self.center.x);
        let places = self.places();
        let others: Vec<f32> = self.items.iter().zip(&places).filter(|(i, _)| i.here.to > 0.5 || matches!(&i.what, What::App(x) if *x == id)).filter(|(i, _)| matches!(&i.what, What::App(x) if *x != id)).map(|(i, p)| p - i.slide.x).collect();
        if let Some(i) = self.items.iter_mut().find(|i| matches!(&i.what, What::App(x) if *x == id)) {
            i.here.to = if off { 0.0 } else { 1.0 };
        }
        self.aim();
        (!off).then(|| others.iter().filter(|o| **o < u).count())
    }
    /// Side in pixels of what is held, and from the pointer to its middle.
    pub fn held(&self) -> Option<(f32, [f32; 2])> {
        let g = self.drag.as_ref()?.grab.map(|v| v * self.k);
        let by = match self.side {
            Side::Bottom => [g[0], -g[1]],
            Side::Top => g,
            Side::Left => [g[1], g[0]],
            Side::Right => [-g[1], g[0]],
        };
        Some((self.sizes().side * 1.18 * self.k, by))
    }
    pub fn release(&mut self) -> Option<Drag> {
        let d = self.drag.take()?;
        // from the hand to its place
        if let Some(i) = self.items.iter().position(|i| matches!(&i.what, What::App(x) if *x == d.id))
            && !d.off
            && let Some([a, _]) = self.pointer
        {
            let now = self.wave().undo(a + d.grab[0] - self.center.x);
            let place = self.places()[i] - self.items[i].slide.x;
            self.items[i].slide.x = now - place;
            self.items[i].slide.to = 0.0;
            self.items[i].here.to = 1.0;
        }
        Some(d)
    }
    pub fn hide(&mut self, on: bool) {
        self.out.to = on as u8 as f32;
    }
    pub fn rise(&mut self, much: f32) {
        self.painted &= much == self.rise;
        self.rise = much;
    }
    pub fn hidden(&self) -> bool {
        self.out.x > 0.99
    }

    // ---------------------------------------------------------------------------------------------------- movement

    fn springs(&mut self) -> impl Iterator<Item = &mut Spring> {
        self.items.iter_mut().flat_map(Item::springs).chain([&mut self.icon, &mut self.center, &mut self.wave, &mut self.at, &mut self.out, &mut self.lensed]).chain(&mut self.lens).chain(&mut self.hue)
    }
    pub fn land(&mut self) {
        self.springs().for_each(|s| s.jump(s.to));
    }
    /// True while something still moves.
    pub fn step(&mut self, dt: f32) -> bool {
        if self.calm {
            self.springs().for_each(|s| s.jump(s.to));
        }
        let mut going = false;
        let now = Instant::now();
        for i in &mut self.items {
            if let Some(t) = i.opening {
                if now - t > PATIENCE || self.calm {
                    i.opening = None;
                } else if i.hop.resting() || (i.hop.x <= 0.4 && i.hop.v.abs() < 20.0 && now - t > Duration::from_millis(700)) {
                    i.hop.v = 105.0;
                }
                going = true;
            }
        }
        // the middle of the dock moves under a pointer that stays
        let center = self.center.x;
        for s in self.springs() {
            going |= s.step(dt, false);
        }
        if let Some([a, _]) = self.pointer
            && self.center.x != center
        {
            self.at.to = a - self.center.x;
        }
        for i in &mut self.items {
            // the edge is hard: it may touch it, not go through
            if i.hop.x < 0.0 && i.opening.is_some() {
                i.hop.x = 0.0;
                i.hop.v = -i.hop.v * 0.3;
            }
        }
        if !going {
            let gone: Vec<usize> = (0..self.items.len()).rev().filter(|i| self.items[*i].here.to == 0.0 && self.drag.is_none()).collect();
            for i in gone {
                let i = self.items.remove(i);
                let _ = self.top.Children().and_then(|t| t.Remove(&i.art.root));
            }
        }
        self.painted &= !going;
        going
    }

    /// Sides, in pixels, that each picture is needed in.
    pub fn needs(&self) -> [u32; 2] {
        let s = (self.icon.to * self.k).round();
        [s as u32, (s * MOST).round() as u32]
    }
    pub fn light(&self) -> bool {
        self.light
    }
    /// Every icon has its picture: only then the dock may take the place of the buttons of Windows.
    pub fn drawn(&self, tiles: &Tiles, full: bool) -> bool {
        !self.items.is_empty() && self.items.iter().filter_map(|i| i.key(full)).all(|n| tiles.all.contains_key(&(named(&n, &tiles.looks), self.needs()[0], self.light)))
    }

    pub fn paint(&mut self, tiles: &mut Tiles, ink: &Ink, full: bool) -> Result<()> {
        if self.painted {
            return Ok(());
        }
        self.painted = true;
        let (k, s) = (self.k, self.sizes());
        let places = self.places();
        let [small, big] = self.needs();
        // they come when the panel is nearly there
        let seen = ((self.rise - 0.45) / 0.5).clamp(0.0, 1.0);
        let up = self.side.upright();
        for n in 0..self.items.len() {
            let (c, size, d) = self.icon_at(n, &places);
            let deep = self.deep();
            let i = &self.items[n];
            let held = self.drag.as_ref().is_some_and(|g| matches!(&i.what, What::App(x) if *x == g.id));
            let at = self.turn([c - size / 2.0, c + size / 2.0], [d, d + size]);
            let still = self.wave.x == 0.0 && i.hop.x == 0.0;
            let i = &mut self.items[n];
            let a = &mut i.art;
            a.root.SetOpacity(seen)?;
            // while it is held it is in a window of its own, that can go anywhere
            a.root.SetIsVisible(seen > 0.0 && i.here.x > 0.02 && !held)?;
            if i.what == What::Line {
                let (long, wide) = (s.side * 0.62 * k, (1.25 * k).round().max(1.0));
                let mid = self.center.x + self.wave().place(places[n]);
                let r = self.turn([mid - wide / k / 2.0, mid + wide / k / 2.0], [deep + s.under + (s.side - long / k) / 2.0, deep + s.under + (s.side + long / k) / 2.0]);
                let i = &self.items[n];
                shape(&i.art, r.map(f32::round), wide / 2.0, i.here.x)?;
                continue;
            }
            let want = if size * k > small as f32 * 1.004 { big } else { small };
            let name = i.key(full).map(|n| named(&n, &tiles.looks));
            let a = &mut i.art;
            if let Some(name) = name {
                let find = |px: u32| tiles.all.get(&(name.clone(), px, self.light)).map(|t| (px, t));
                // any size is better than none while the right one is made
                let best = find(want).or_else(|| find(big)).or_else(|| find(small)).or_else(|| tiles.all.iter().find(|(key, _)| key.0 == name).map(|(key, t)| (key.1, t)));
                // and what it had stays until there is something else
                if let Some((px, t)) = best {
                    a.picture.SetBrush(&t.brush)?;
                    a.on = Some(px);
                }
            }
            a.picture.SetIsVisible(a.on.is_some())?;
            if let Some(px) = a.on {
                let ratio = 1.0 + 2.0 * margin(px) as f32 / px as f32;
                let shown = (at[2] - at[0]) * ratio;
                let (cx, cy) = ((at[0] + at[2]) / 2.0, (at[1] + at[3]) / 2.0);
                let exact = px as f32 * ratio;
                let (mut x, mut y, mut w) = (cx - shown / 2.0, cy - shown / 2.0, shown);
                // at rest every pixel of the picture falls on one of the screen, and it leaves that place little by little
                if px == small && (shown - exact).abs() < 1.0 {
                    let loose = if still { 0.0 } else { ((size * k / small as f32 - 1.0) * 240.0).clamp(0.0, 1.0) };
                    w = exact;
                    (x, y) = (cx - w / 2.0, cy - w / 2.0);
                    x += (x.round() - x) * (1.0 - loose);
                    y += (y.round() - y) * (1.0 - loose);
                }
                a.picture.SetOffset(Vector3 { x, y, z: 0.0 })?;
                a.picture.SetSize(Vector2 { x: w, y: w })?;
                a.picture.SetOpacity(1.0 - 0.18 * i.press.x)?;
            }
            // the mark of an open program lies between the icon and the edge
            let long = (3.6 + 8.4 * i.wide.x) * i.open.x.max(0.0);
            let r = self.turn([c - long / 2.0, c + long / 2.0], [deep + 3.9, deep + 7.5]);
            let i = &mut self.items[n];
            let r = if still { let mut q = r; let j = up as usize; (q[1 - j], q[3 - j]) = (r[1 - j].round(), r[3 - j].round()); q } else { r };
            shape(&i.art, r, 1.8 * k, i.open.x)?;
            // and the badge on the corner that is always the same, whatever side the dock is on
            let much = i.badge.x.max(0.0);
            i.art.badge.SetIsVisible(much > 0.02)?;
            if much > 0.02 {
                if let Some(t) = tiles.badge(ink, i.told.count, 18.0 * k * (s.side / 44.0).max(0.8)) {
                    i.art.badge.SetBrush(&t.brush)?;
                    i.art.badge_size = t.size;
                }
                let grow = (size / s.side).max(0.6) * much;
                let [w, h] = i.art.badge_size.map(|v| v * grow);
                let (x, y) = (at[2] - w * 0.5 - size * k * 0.06, at[1] - h * 0.5 + size * k * 0.08);
                i.art.badge.SetSize(Vector2 { x: w, y: h })?;
                i.art.badge.SetOffset(Vector3 { x: if still { x.round() } else { x }, y: if still { y.round() } else { y }, z: 0.0 })?;
            }
        }
        self.outline()
    }
    fn outline(&mut self) -> Result<()> {
        let at = self.focus.as_ref().filter(|_| self.rise > 0.9).and_then(|w| self.box_of(w));
        if self.ring.is_none() && at.is_some() {
            let (v, g) = (self.comp.CreateShapeVisual()?, self.comp.CreateRoundedRectangleGeometry()?);
            let line = self.comp.CreateSpriteShapeWithGeometry(&g)?;
            line.SetStrokeThickness((2.0 * self.k).round())?;
            line.SetStrokeBrush(&self.comp.CreateColorBrushWithColor(shade(if self.light { [0.08; 3] } else { [1.0; 3] }, 0.92))?)?;
            v.Shapes()?.Append(&line)?;
            v.SetSize(Vector2 { x: self.area[0], y: self.area[1] })?;
            self.top.Children()?.InsertAtTop(&v)?;
            self.ring = Some((v, g));
        }
        let Some((v, g)) = &self.ring else { return Ok(()) };
        v.SetIsVisible(at.is_some())?;
        if let Some(b) = at {
            let m = 4.0 * self.k;
            g.SetOffset(Vector2 { x: (b[0] - m).round(), y: (b[1] - m).round() })?;
            g.SetSize(Vector2 { x: (b[2] - b[0] + 2.0 * m).round(), y: (b[3] - b[1] + 2.0 * m).round() })?;
            g.SetCornerRadius(Vector2 { x: 11.0 * self.k, y: 11.0 * self.k })?;
        }
        Ok(())
    }
    pub fn dirty(&mut self) {
        self.painted = false;
    }
}

fn shape(a: &Art, r: [f32; 4], round: f32, much: f32) -> Result<()> {
    let (w, h) = (r[2] - r[0], r[3] - r[1]);
    a.mark.SetIsVisible(much > 0.02 && w > 0.1 && h > 0.1)?;
    a.mark.SetOpacity(much.clamp(0.0, 1.0))?;
    a.mark.SetOffset(Vector3 { x: r[0], y: r[1], z: 0.0 })?;
    a.mark.SetSize(Vector2 { x: w.ceil() + 1.0, y: h.ceil() + 1.0 })?;
    a.pill.SetSize(Vector2 { x: w, y: h })?;
    let c = round.min(w / 2.0).min(h / 2.0).max(0.0);
    a.pill.SetCornerRadius(Vector2 { x: c, y: c })
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn what_is_under_the_pointer_stays_there() {
        for at in [-200.0f32, 0.0, 37.5, 180.0] {
            for much in [0.0, 0.2, 0.55] {
                let w = Wave { at, much };
                assert!((w.place(at) - at).abs() < 1e-3);
                // and nothing changes place with its neighbour
                let p: Vec<f32> = (-40..40).map(|i| w.place(i as f32 * 10.0)).collect();
                assert!(p.windows(2).all(|x| x[1] > x[0] + 9.9));
                assert!((w.undo(w.place(63.0)) - 63.0).abs() < 0.01);
            }
        }
        // a pointer that moves one hundredth moves everything by about as much
        let (a, b) = (Wave { at: 50.0, much: 0.55 }, Wave { at: 50.01, much: 0.55 });
        assert!((-30..30).all(|i| (a.place(i as f32 * 10.0) - b.place(i as f32 * 10.0)).abs() < 0.02));
    }

    #[test]
    fn it_gets_smaller_and_then_puts_the_rest_in_a_button() {
        assert_eq!(fit(6, 2000.0, 44.0, None), (44.0, 6));
        let (s, n) = fit(12, 700.0, 44.0, None);
        assert!(s < 44.0 && s >= LEAST && n == 12, "{s} {n}");
        let (s, n) = fit(50, 700.0, 44.0, None);
        assert!(s == LEAST && n > 8 && n < 20, "{s} {n}");
        assert!(Sizes::of(s, None).width(n + 3, 2) <= 700.0);
        // there is always something
        assert_eq!(fit(50, 10.0, 44.0, None).1, 0);
    }

    #[test]
    fn a_dock_with_another_height_keeps_the_icons() {
        assert_eq!(Sizes::of(44.0, None).height, 72.0);
        assert_eq!(Sizes::of(44.0, Some(90.0)).height, 90.0);
        assert!(Sizes::of(44.0, Some(40.0)).under >= 12.5);
    }
}
