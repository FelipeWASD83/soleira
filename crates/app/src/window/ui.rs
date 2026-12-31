//! The small vocabulary of the window: buttons, switches, sliders and fields that are drawn and asked in the same line. There
//! is no tree of controls: each frame says everything again, and only what moves is remembered.
use super::canvas::*;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// The lit doorway at night, or the plaster of the wall by day; the light that comes in is the same.
#[derive(Clone, Copy)]
pub struct Theme {
    pub base: Rgb,
    pub stage: Rgb,
    pub panel: Rgb,
    /// a control at rest
    pub plate: Rgb,
    pub ink: Rgb,
    pub dim: Rgb,
    /// the outline of what can be touched
    pub edge: Rgb,
    /// between two places
    pub thin: Rgb,
    pub warm: Rgb,
    pub on_warm: Rgb,
    pub sill: [Rgb; 2],
    pub bad: Rgb,
    pub light: bool,
}
const fn hex(v: u32) -> Rgb {
    [(v >> 16 & 255) as f32 / 255.0, (v >> 8 & 255) as f32 / 255.0, (v & 255) as f32 / 255.0]
}
pub const NIGHT: Theme = Theme { base: hex(0x0f1a22), stage: hex(0x0a1218), panel: hex(0x15232d), plate: hex(0x20323e), ink: hex(0xeef4f6), dim: hex(0x9fb4be), edge: hex(0x668290), thin: hex(0x263a46), warm: hex(0xffb27a), on_warm: hex(0x2a1405), sill: [hex(0x9cc6d3), hex(0x3f6a7a)], bad: hex(0xff9a8c), light: false };
pub const DAY: Theme = Theme { base: hex(0xe9eef0), stage: hex(0xd6e0e4), panel: hex(0xf7f9fa), plate: hex(0xe3eaed), ink: hex(0x14232c), dim: hex(0x4a606b), edge: hex(0x6c838e), thin: hex(0xccd7dc), warm: hex(0xb04a12), on_warm: hex(0xffffff), sill: [hex(0xf4fafc), hex(0x8fb2be)], bad: hex(0xb3261e), light: true };

#[derive(Default)]
pub struct Input {
    pub at: Option<[f32; 2]>,
    pub down: bool,
    pub pressed: bool,
    pub released: bool,
    pub right: bool,
    pub wheel: f32,
    /// the key and the modifiers that were down with it
    pub keys: Vec<(VIRTUAL_KEY, u32)>,
    pub text: String,
}
#[derive(Clone, Copy, Default, Debug)]
pub struct Touch {
    pub hot: bool,
    pub held: bool,
    pub clicked: bool,
    pub right: bool,
    pub focused: bool,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Main,
    Plain,
    /// only the words, until somebody comes near
    Quiet,
}

pub struct Ui {
    pub t: Theme,
    pub i: Input,
    pub calm: bool,
    pub dt: f32,
    /// something is still on its way: there will be another frame
    pub moving: bool,
    pub active: Option<u64>,
    pub focus: Option<u64>,
    /// the keyboard is being used, so the focus shows
    pub ring: bool,
    order: Vec<u64>,
    old_order: Vec<u64>,
    /// where the thing that has the focus is
    pub focused_at: Option<Box>,
    ease: HashMap<u64, f32>,
    clip: Vec<Box>,
    /// a menu is open: only what is inside it hears
    pub modal: Option<Box>,
    pub over: bool,
}

pub fn id(what: &str, n: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    (what, n).hash(&mut h);
    h.finish()
}
pub fn has(b: Box, p: [f32; 2]) -> bool {
    p[0] >= b[0] && p[0] < b[0] + b[2] && p[1] >= b[1] && p[1] < b[1] + b[3]
}
pub fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}
pub fn grow(b: Box, e: f32) -> Box {
    [b[0] - e, b[1] - e, b[2] + 2.0 * e, b[3] + 2.0 * e]
}

impl Ui {
    pub fn new(t: Theme) -> Ui {
        Ui { t, i: Input::default(), calm: false, dt: 0.0, moving: false, active: None, focus: None, ring: false, order: vec![], old_order: vec![], focused_at: None, ease: HashMap::new(), clip: vec![], modal: None, over: false }
    }
    pub fn begin(&mut self, dt: f32) {
        self.dt = dt;
        self.moving = false;
        self.old_order = std::mem::take(&mut self.order);
        self.focused_at = None;
        if self.i.pressed {
            (self.ring, self.active, self.focus) = (false, None, None);
        }
        let tab = self.i.keys.iter().find(|k| k.0 == VK_TAB).map(|k| k.1 & crate::keys::SHIFT != 0);
        // in a menu the arrows go from one to the next
        let tab = tab.or_else(|| self.modal.and_then(|_| if self.key(VK_DOWN) { Some(false) } else if self.key(VK_UP) { Some(true) } else { None }));
        if let Some(back) = tab
            && !self.old_order.is_empty()
        {
            let n = self.old_order.len();
            let now = self.focus.and_then(|f| self.old_order.iter().position(|x| *x == f));
            let to = match (now, back) {
                (Some(i), false) => (i + 1) % n,
                (Some(i), true) => (i + n - 1) % n,
                (None, false) => 0,
                (None, true) => n - 1,
            };
            (self.focus, self.ring) = (Some(self.old_order[to]), true);
        }
    }
    pub fn end(&mut self) {
        if self.i.released {
            self.active = None;
        }
        let (at, down) = (self.i.at, self.i.down);
        self.i = Input { at, down, ..Default::default() };
    }
    pub fn key(&self, k: VIRTUAL_KEY) -> bool {
        self.i.keys.iter().any(|x| x.0 == k)
    }
    pub fn clip(&mut self, c: &Canvas, b: Box) {
        c.cut(b);
        self.clip.push(b);
    }
    pub fn unclip(&mut self, c: &Canvas) {
        c.uncut();
        self.clip.pop();
    }
    /// A value that goes to another in about a sixth of a second.
    pub fn ease(&mut self, id: u64, to: f32) -> f32 {
        let v = self.ease.entry(id).or_insert(to);
        if self.calm {
            *v = to;
        } else if *v != to {
            *v += (to - *v) * (1.0 - (-self.dt * 20.0).exp());
            if (*v - to).abs() < 0.004 * to.abs().max(1.0) { *v = to } else { self.moving = true }
        }
        *v
    }
    fn hears(&self, b: Box) -> bool {
        self.i.at.is_some_and(|p| has(b, p) && self.clip.iter().all(|c| has(*c, p)))
    }

    pub fn touch(&mut self, id: u64, b: Box) -> Touch {
        let closed = self.modal.is_some() && !self.over;
        if !closed {
            self.order.push(id);
        }
        let hot = !closed && self.hears(b) && self.active.is_none_or(|a| a == id);
        if hot && self.i.pressed {
            (self.active, self.focus) = (Some(id), Some(id));
        }
        let focused = self.focus == Some(id);
        if focused {
            self.focused_at = Some(b);
        }
        let enter = focused && self.ring && !closed && (self.key(VK_RETURN) || self.key(VK_SPACE));
        Touch { hot, held: self.active == Some(id) && self.i.down, clicked: enter || hot && self.i.released && self.active == Some(id), right: hot && self.i.right, focused: focused && self.ring }
    }
    fn halo(&self, c: &Canvas, on: bool, b: Box, r: f32) {
        if on {
            c.line(grow(b, 3.0), r + 3.0, self.t.ink, 1.0, 2.0);
        }
    }

    pub fn button(&mut self, c: &Canvas, id: u64, b: Box, text: &str, kind: Kind, on: bool) -> bool {
        let t = if on { self.touch(id, b) } else { Touch::default() };
        let near = self.ease(id, t.hot as u8 as f32);
        let press = t.held as u8 as f32;
        let th = self.t;
        let (back, ink) = match kind {
            Kind::Main => (mix(th.warm, if th.light { [0.0; 3] } else { [1.0; 3] }, 0.14 * near - 0.10 * press), th.on_warm),
            _ => (mix(th.plate, th.ink, 0.09 * near + 0.05 * press), th.ink),
        };
        let a = if kind == Kind::Quiet { near } else { 1.0 };
        c.fill(b, 8.0, back, if on { a } else { 0.45 * a });
        let font = if kind == Kind::Main { Font::Strong } else { Font::Text };
        c.write_in(text, font, 13.0, if kind == Kind::Quiet { mix(th.warm, th.ink, 0.0) } else { ink }, if on { 1.0 } else { 0.5 }, [b[0] + 8.0, b[1] + press * 0.5, b[2] - 16.0, b[3]], At::Middle);
        self.halo(c, t.focused, b, 8.0);
        t.clicked
    }
    /// How wide a button has to be.
    pub fn wide(&self, c: &Canvas, text: &str) -> f32 {
        c.size(text, Font::Strong, 13.0)[0].ceil() + 28.0
    }
    pub fn glyph(&mut self, c: &Canvas, id: u64, b: Box, glyph: &str, ink: Rgb) -> bool {
        let t = self.touch(id, b);
        let near = self.ease(id, t.hot as u8 as f32);
        c.fill(b, 7.0, self.t.ink, 0.10 * near + 0.06 * t.held as u8 as f32);
        c.text(glyph, Font::Icon, 14.0, ink, b, At::Middle);
        self.halo(c, t.focused, b, 7.0);
        t.clicked
    }
    /// A line with a switch at its end. True when it was turned.
    pub fn switch(&mut self, c: &Canvas, id: u64, b: Box, text: &str, on: bool) -> bool {
        let t = self.touch(id, b);
        let (th, k) = (self.t, self.ease(id, on as u8 as f32));
        c.text(text, Font::Text, 13.5, th.ink, [b[0], b[1], b[2] - 56.0, b[3]], At::Left);
        let s = [b[0] + b[2] - 42.0, b[1] + b[3] / 2.0 - 11.0, 42.0, 22.0];
        c.fill(s, 11.0, mix(th.plate, th.warm, k), 1.0);
        if k < 1.0 {
            c.line(s, 11.0, if t.hot { th.ink } else { th.edge }, 1.0 - k, 1.5);
        }
        let r = 6.5 + 1.5 * k;
        c.dot(s[0] + 11.0 + 20.0 * k, s[1] + 11.0, r, mix(th.dim, th.on_warm, k), 1.0);
        self.halo(c, t.focused, s, 11.0);
        t.clicked
    }
    /// The new value while it is held, and whether it was let go. Arrows move it when it has the focus.
    pub fn slider(&mut self, c: &Canvas, id: u64, b: Box, now: f32, lo: f32, hi: f32, track: Option<&[(f32, Rgb, f32)]>) -> (Option<f32>, bool) {
        let t = self.touch(id, b);
        let th = self.t;
        let (x, w, y) = (b[0] + 9.0, b[2] - 18.0, b[1] + b[3] / 2.0);
        let mut to = None;
        let mut done = false;
        if (t.held || self.active == Some(id) && self.i.released)
            && let Some(p) = self.i.at
        {
            to = Some(lo + (hi - lo) * ((p[0] - x) / w).clamp(0.0, 1.0));
            done = self.i.released;
        }
        if t.focused {
            let way = self.key(VK_RIGHT) as i32 + self.key(VK_UP) as i32 - self.key(VK_LEFT) as i32 - self.key(VK_DOWN) as i32;
            if way != 0 {
                (to, done) = (Some((now + (hi - lo) * 0.02 * way as f32).clamp(lo, hi)), true);
            }
        }
        let k = ((to.unwrap_or(now) - lo) / (hi - lo)).clamp(0.0, 1.0);
        match track {
            Some(stops) => {
                if let Ok(g) = c.blend(stops, [x, 0.0], [x + w, 0.0]) {
                    unsafe { c.c.FillRoundedRectangle(&round([x - 4.0, y - 5.0, w + 8.0, 10.0], 5.0), &g) };
                }
            }
            None => {
                c.fill([x, y - 2.0, w, 4.0], 2.0, mix(th.plate, th.edge, 0.55), 1.0);
                c.fill([x, y - 2.0, w * k, 4.0], 2.0, th.warm, 1.0);
            }
        }
        let near = self.ease(id, (t.hot || t.held) as u8 as f32);
        let r = 7.5 + near;
        c.dot(x + w * k, y, r + 2.0, th.panel, 1.0);
        c.dot(x + w * k, y, r, if track.is_some() { th.ink } else { th.warm }, 1.0);
        self.halo(c, t.focused, [x + w * k - r, y - r, 2.0 * r, 2.0 * r], r);
        (to, done)
    }
    /// One of a few. The one that was picked, when it is another.
    pub fn choice(&mut self, c: &Canvas, what: &str, b: Box, all: &[&str], now: usize) -> Option<usize> {
        let th = self.t;
        c.fill(b, 9.0, th.plate, 1.0);
        let w = (b[2] - 6.0) / all.len() as f32;
        let at = self.ease(id(what, "at"), now as f32);
        c.fill([b[0] + 3.0 + at * w, b[1] + 3.0, w, b[3] - 6.0], 7.0, th.warm, 1.0);
        let mut to = None;
        for (i, s) in all.iter().enumerate() {
            let one = [b[0] + 3.0 + i as f32 * w, b[1] + 3.0, w, b[3] - 6.0];
            let t = self.touch(id(what, i), one);
            c.text(s, if i == now { Font::Strong } else { Font::Text }, 12.5, if i == now { th.on_warm } else { th.ink }, one, At::Middle);
            self.halo(c, t.focused, one, 7.0);
            if t.clicked && i != now {
                to = Some(i);
            }
        }
        to
    }
    /// A line that opens a list.
    pub fn list(&mut self, c: &Canvas, id: u64, b: Box, text: &str) -> bool {
        let t = self.touch(id, b);
        let near = self.ease(id, t.hot as u8 as f32);
        c.fill(b, 8.0, mix(self.t.plate, self.t.ink, 0.07 * near), 1.0);
        c.text(text, Font::Text, 13.0, self.t.ink, [b[0] + 12.0, b[1], b[2] - 40.0, b[3]], At::Left);
        c.text("\u{e70d}", Font::Icon, 10.0, self.t.dim, [b[0] + b[2] - 30.0, b[1], 20.0, b[3]], At::Middle);
        self.halo(c, t.focused, b, 8.0);
        t.clicked
    }
    /// One line that is being written. Enter is `Some(true)`, and Escape or a click outside `Some(false)`.
    pub fn field(&mut self, c: &Canvas, b: Box, text: &mut Field) -> Option<bool> {
        let th = self.t;
        for (k, mods) in self.i.keys.iter().copied() {
            let ctrl = mods & crate::keys::CTRL != 0;
            match k {
                VK_BACK if !text.all => {
                    text.s.pop();
                }
                VK_BACK | VK_DELETE if text.all => text.s.clear(),
                VK_A if ctrl => {
                    text.all = true;
                    continue;
                }
                VK_LEFT | VK_RIGHT | VK_HOME | VK_END | VK_BACK => {}
                _ => continue,
            }
            text.all = false;
        }
        let new: String = self.i.text.chars().filter(|c| !c.is_control()).collect();
        if !new.is_empty() {
            if std::mem::take(&mut text.all) {
                text.s.clear();
            }
            text.s.extend(new.chars());
            text.s = text.s.chars().take(text.most).collect();
        }
        c.fill(b, 7.0, th.plate, 1.0);
        c.line(b, 7.0, th.warm, 1.0, 1.5);
        let inside = [b[0] + 8.0, b[1], b[2] - 16.0, b[3]];
        let w = c.size(&text.s, Font::Text, 13.0)[0];
        // the end is what is being written: it stays in sight
        let shift = (w - inside[2] + 2.0).max(0.0);
        c.cut(inside);
        if text.all && !text.s.is_empty() {
            c.fill([inside[0], b[1] + 5.0, w, b[3] - 10.0], 3.0, th.warm, 0.35);
        }
        c.text(&text.s, Font::Text, 13.0, th.ink, [inside[0] - shift, b[1], w + 40.0, b[3]], At::Left);
        if !text.all {
            c.fill([inside[0] + w - shift, b[1] + 6.0, 1.2, b[3] - 12.0], 0.0, th.ink, 1.0);
        }
        c.uncut();
        if self.key(VK_RETURN) {
            return Some(true);
        }
        (self.key(VK_ESCAPE) || self.i.pressed && self.i.at.is_some_and(|p| !has(b, p))).then_some(false)
    }
}

/// What is being written. Its end is where it goes on.
#[derive(Clone, Debug, Default)]
pub struct Field {
    pub s: String,
    /// all of it is selected: the next letter takes its place
    pub all: bool,
    pub most: usize,
}
