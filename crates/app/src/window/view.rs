//! What is in the window. On the left the monitors stand on the sill, with the styles under them; on the right is what the
//! chosen monitor wears, in numbers. Nothing here waits: whatever takes time is an `Order` for whoever holds the window.
use super::canvas::*;
use super::sample::{Painter, Row, Shot};
use super::ui::*;
use crate::config::{Brake, Config, Look};
use crate::keys::{self, Clash, Key};
use crate::mine::Pick;
use crate::palette::Palette;
use crate::preview;
use crate::scene::Scene;
use crate::style::{AS_THE_DOCK, Adjust, Around, Color, OWN, SCALES, SPACES, biggest, Style, corner, deep, readable};
use crate::tray::colors;
use crate::update::{Now, Release};
use crate::words::Lang;
use soleira_glass::monitor::Monitor;
use soleira_shell::art::Kind as Art;
use soleira_shell::bars::Side;
use soleira_shell::paper::Small;
use soleira_shell::tap::Thing;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::core::Result;

const SIDE: f32 = 352.0;
const STAGE: f32 = 292.0;
const SILL: f32 = 232.0;
/// How long a mistake can be taken back.
const REGRET: Duration = Duration::from_secs(15);

pub enum Order {
    /// tells the program that something changed
    Reload,
    Launch,
    Export(u32),
    Import,
    Startup(bool),
    LookForUpdate,
    Download(Release),
    Show(PathBuf),
    Page,
}

#[derive(Clone, Debug)]
enum Act {
    Everywhere(Pick),
    Rename(u32),
    Copy(u32),
    Renew(u32),
    Export(u32),
    Drop(u32),
    Key(String),
    NoKey(String),
    When(Scene, Option<Style>),
    Icon(Art, Option<&'static str>),
}
struct Menu {
    at: Box,
    items: Vec<(String, Act, bool)>,
}
struct Undo {
    before: Config,
    until: Instant,
    /// only what changes a lot is told; the rest is for Ctrl+Z
    text: Option<String>,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    Shape,
    Corner,
    Color,
    Scenes,
    Icons,
    Keys,
    Program,
}

pub struct View {
    pub c: Canvas,
    painter: Painter,
    pub ui: Ui,
    pub config: Config,
    /// while something is being dragged
    draft: Option<Config>,
    told: Instant,
    pub here: Vec<Monitor>,
    pub sel: usize,
    pub lang: Lang,
    pub around: Around,
    papers: Vec<(Option<ID2D1Bitmap1>, Option<Palette>)>,
    row: Row,
    /// changes when the wallpaper or the icons do
    stamp: u64,
    slots: HashMap<u64, (u64, ID2D1Bitmap1)>,
    wanted: Vec<(u64, u64, Shot, usize)>,
    mine: bool,
    scroll: [f32; 2],
    tall: [f32; 2],
    open: Option<Part>,
    hover: Option<(Pick, Instant)>,
    trying: Option<Pick>,
    left: Option<Instant>,
    undo: Option<Undo>,
    note: Option<(String, bool, Instant)>,
    menu: Option<Menu>,
    /// a name being written, and whether that is on the right side
    field: Option<(u32, bool, Field)>,
    capture: Option<String>,
    clash: Option<(String, Key, Clash)>,
    pub near: Vec<(&'static str, Key)>,
    pub refused: Vec<String>,
    pub news: Now,
    pub startup: bool,
    pub running: bool,
    second: bool,
    /// a gray has no hue: it is remembered while it is being mixed
    mixing: Option<(Rgb, [f32; 3])>,
    pub out: Vec<Order>,
    /// nothing is written nor asked: only for photos and tests
    pub fake: bool,
}

fn hsl(c: Rgb) -> [f32; 3] {
    let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let (l, d) = ((hi + lo) / 2.0, hi - lo);
    if d < 1e-4 {
        return [0.0, 0.0, l];
    }
    let h = if hi == c[0] { (c[1] - c[2]) / d } else if hi == c[1] { 2.0 + (c[2] - c[0]) / d } else { 4.0 + (c[0] - c[1]) / d };
    [(h / 6.0).rem_euclid(1.0), d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-4), l]
}
fn rgb(v: [f32; 3]) -> Rgb {
    let a = v[1] * v[2].min(1.0 - v[2]);
    [0.0, 8.0, 4.0].map(|n| {
        let k = (n + v[0] * 12.0) % 12.0;
        (v[2] - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)).clamp(0.0, 1.0)
    })
}

impl View {
    pub fn new(config: Config) -> Result<View> {
        let c = Canvas::new()?;
        let painter = Painter::new(&c)?;
        let lang = Lang::of(&config.lang);
        let around = crate::around::look();
        let ui = Ui::new(if crate::around::light_windows() { DAY } else { NIGHT });
        Ok(View {
            c, painter, ui, config, draft: None, told: Instant::now(), here: vec![], sel: 0, lang, around, papers: vec![], row: Row::default(), stamp: 0, slots: HashMap::new(), wanted: vec![],
            mine: false, scroll: [0.0; 2], tall: [0.0; 2], open: Some(Part::Shape), hover: None, trying: None, left: None, undo: None, note: None, menu: None, field: None, capture: None, clash: None,
            near: vec![], refused: vec![], news: Now::Quiet, startup: false, running: true, second: false, mixing: None, out: vec![], fake: false,
        })
    }

    // ------------------------------------------------------------------------------------------------ what it knows

    pub fn place(&mut self, here: Vec<Monitor>) {
        let old = self.here.get(self.sel).map(|m| m.id.clone());
        self.sel = here.iter().position(|m| Some(&m.id) == old.as_ref()).or_else(|| here.iter().position(|m| m.main)).unwrap_or(0);
        if here.len() != self.papers.len() {
            self.papers = vec![(None, None); here.len()];
        }
        for m in &here {
            self.config.look_of(m, &here);
        }
        self.config.adopt(&here, self.lang);
        self.here = here;
        self.stamp += 1;
    }
    pub fn hang(&mut self, papers: Vec<Option<Small>>) {
        for (to, p) in self.papers.iter_mut().zip(papers) {
            if let Some(p) = p {
                let points: Vec<Rgb> = p.bits.chunks_exact(4).step_by(7).map(|b| [b[2], b[1], b[0]].map(|v| v as f32 / 255.0)).collect();
                // the colors of a video change all the time, and the program has its own patience with them
                *to = (self.c.picture(p.w, p.h, &p.bits).ok(), Palette::of(&points).or(to.1));
            }
        }
        self.stamp += 1;
    }
    pub fn fill(&mut self, row: Row) {
        self.row = row;
        self.painter.forget_icons();
        self.stamp += 1;
    }
    pub fn reread(&mut self) {
        if self.draft.is_none() && !self.fake {
            self.config = Config::load();
            self.lang = Lang::of(&self.config.lang);
            for m in &self.here {
                self.config.look_of(m, &self.here);
            }
            self.config.adopt(&self.here, self.lang);
        }
    }
    pub fn dress(&mut self) {
        self.around = crate::around::look();
        self.ui.calm = crate::around::calm();
        self.ui.t = if crate::around::light_windows() { DAY } else { NIGHT };
    }
    /// Something on the screen changes with the clock.
    pub fn counts(&self) -> bool {
        self.undo.is_some() || self.note.is_some()
    }
    pub fn say(&mut self, text: String, bad: bool) {
        self.note = Some((text, bad, Instant::now() + Duration::from_secs(6)));
    }

    fn shown(&self) -> &Config {
        self.draft.as_ref().unwrap_or(&self.config)
    }
    /// The monitor whose look is being changed.
    fn target(&self) -> usize {
        if self.shown().same { self.here.iter().position(|m| m.main).unwrap_or(0) } else { self.sel }
    }
    fn look(&self) -> Look {
        self.here.get(self.target()).and_then(|m| self.shown().monitors.get(&m.id)).cloned().unwrap_or_default()
    }
    fn around_of(&self, i: usize) -> Around {
        Around { paper: self.papers.get(i).and_then(|p| p.1).map(|p| p.pair(self.around.light)), ..self.around }
    }

    // ------------------------------------------------------------------------------------------------- what it does

    fn unpreview(&mut self) {
        (self.hover, self.left) = (None, None);
        if self.trying.take().is_some() && !self.fake {
            preview::end();
            self.out.push(Order::Reload);
        }
    }
    /// Shown on the taskbar without being kept.
    fn show(&mut self, c: &Config) {
        if self.fake || !self.running || !c.on {
            return;
        }
        preview::ask(c);
        self.out.push(Order::Reload);
    }
    /// Changes and keeps, and it can be taken back.
    fn change(&mut self, text: Option<String>, f: impl FnOnce(&mut Config, &[Monitor], Lang)) {
        let before = self.config.clone();
        self.unpreview();
        if self.draft.take().is_some() && !self.fake {
            preview::end();
        }
        self.reread();
        f(&mut self.config, &self.here, self.lang);
        if self.config == before {
            return;
        }
        if !self.fake {
            self.config.save();
        }
        self.out.push(Order::Reload);
        if text.is_some() {
            self.note = None;
        }
        self.undo = Some(Undo { before, until: Instant::now() + REGRET, text });
    }
    fn regret(&mut self) {
        let Some(u) = self.undo.take() else { return };
        self.change(None, |c, _, _| {
            let b = u.before;
            // what the program itself wrote meanwhile, as the programs of the dock, is not of this
            (c.on, c.same, c.monitors, c.dock.looks, c.mine, c.worn, c.favorites, c.keys) = (b.on, b.same, b.monitors, b.dock.looks, b.mine, b.worn, b.favorites, b.keys);
            (c.corner, c.dock.glass) = (b.corner, b.dock.glass);
        });
        self.undo = None;
    }
    pub fn wear(&mut self, p: Pick) {
        let name = self.config.called(p, self.lang);
        let on = self.here.get(self.sel).map(|m| m.id.clone());
        let text = format!("{}: {name}", self.lang.t("Aplicado", "Applied"));
        self.change(Some(text), |c, here, _| c.wear(p, on.as_deref(), here));
    }
    fn with_look(&self, c: &mut Config, f: impl FnOnce(&mut Look)) {
        let Some(id) = self.here.get(self.target()).map(|m| m.id.clone()) else { return };
        c.tweak(&self.here, self.lang, |c| if let Some(l) = c.monitors.get_mut(&id) { f(l) });
    }
    /// A value of the style, while it is dragged and when it is let go.
    fn adjust(&mut self, done: bool, f: impl FnOnce(&mut Adjust)) {
        let mut c = self.draft.take().unwrap_or_else(|| self.config.clone());
        self.with_look(&mut c, |l| l.change(f));
        if done {
            self.draft = Some(c.clone());
            self.change(None, |to, _, _| (to.monitors, to.mine, to.worn) = (c.monitors, c.mine, c.worn));
        } else {
            if self.told.elapsed() > Duration::from_millis(90) {
                self.told = Instant::now();
                self.show(&c);
            }
            self.draft = Some(c);
        }
    }
    fn set_look(&mut self, f: impl FnOnce(&mut Look)) {
        let mut c = self.config.clone();
        self.with_look(&mut c, f);
        self.change(None, |to, _, _| (to.monitors, to.mine, to.worn) = (c.monitors, c.mine, c.worn));
    }
    fn act(&mut self, a: Act) {
        let t = |pt, en| self.lang.t(pt, en);
        match a {
            Act::Everywhere(p) => {
                let text = format!("{}: {}", t("Em todos os monitores", "On every monitor"), self.config.called(p, self.lang));
                self.change(Some(text), |c, here, _| c.wear(p, None, here));
            }
            Act::Rename(id) => self.rename(id, false),
            Act::Copy(id) => self.change(None, |c, _, l| {
                c.copy(id, l);
            }),
            Act::Renew(id) => {
                let text = t("Estilo atualizado", "Style updated").to_string();
                self.change(Some(text), |c, here, _| c.renew(id, here));
            }
            Act::Export(id) => self.out.push(Order::Export(id)),
            Act::Drop(id) => {
                let text = format!("{}: {}", t("Apagado", "Deleted"), self.config.called(Pick::Mine(id), self.lang));
                self.change(Some(text), |c, _, _| c.forget(id));
            }
            Act::Key(name) => {
                self.open = Some(Part::Keys);
                self.listen(name);
            }
            Act::NoKey(name) => self.change(None, |c, _, _| {
                c.keys.remove(&name);
            }),
            Act::When(s, to) => self.set_look(|l| l.choose(s, to)),
            Act::Icon(k, name) => self.change(None, |c, _, _| c.dock.wear(k, name)),
        }
    }
    fn rename(&mut self, id: u32, header: bool) {
        if let Some(m) = self.config.my(id) {
            self.field = Some((id, header, Field { s: m.name.clone(), all: true, most: 40 }));
        }
    }
    fn keep(&mut self) {
        let name = self.here.get(self.target()).map(|m| self.config.worn_on(m, &self.here).map_or(String::new(), |p| self.config.called(p, self.lang))).unwrap_or_default();
        let mut made = None;
        self.change(None, |c, here, l| made = c.keep(&name, here, l));
        if let Some(id) = made {
            self.rename(id, true);
        }
    }
    /// The next keys are the shortcut of this. Meanwhile ours are let go, so that they arrive here.
    fn listen(&mut self, name: String) {
        (self.capture, self.clash) = (Some(name), None);
        let mut c = self.config.clone();
        c.keys.clear();
        self.show(&c);
    }
    fn deaf(&mut self) {
        if self.capture.take().is_some() && !self.fake {
            preview::end();
            self.out.push(Order::Reload);
        }
    }
    pub fn bring(&mut self, text: Option<&str>) {
        match text.and_then(crate::mine::import) {
            Some(m) => {
                let mut name = None;
                self.change(None, |c, _, l| name = c.bring(m, l).map(|id| c.called(Pick::Mine(id), l)));
                (self.mine, self.scroll[0]) = (true, 0.0);
                match name {
                    Some(n) => self.say(format!("{}: {n}", self.lang.t("Importado", "Imported")), false),
                    None => self.say(self.lang.t("Já são 80 estilos. Apague algum antes.", "That is 80 styles. Delete one first.").into(), true),
                }
            }
            None => self.say(self.lang.t("Este arquivo não é um estilo da Soleira.", "This file is not a Soleira style.").into(), true),
        }
    }

    // ------------------------------------------------------------------------------------------------- the drawing

    /// Asks for a picture of a style. Until the new one is ready the old one stays.
    fn sample(&mut self, slot: u64, shot: Shot, paper: usize) -> Option<ID2D1Bitmap1> {
        let key = id(&format!("{shot:?}"), (self.stamp, paper));
        let have = self.slots.get(&slot);
        if have.is_none_or(|h| h.0 != key) {
            self.wanted.push((slot, key, shot, paper));
        }
        self.slots.get(&slot).map(|h| h.1.clone())
    }
    fn paint_samples(&mut self) {
        let from = Instant::now();
        let mut wanted = std::mem::take(&mut self.wanted).into_iter();
        for (slot, key, shot, paper) in wanted.by_ref() {
            if let Ok(b) = self.painter.draw(&self.c, self.papers.get(paper).and_then(|p| p.0.as_ref()), &self.row, &shot) {
                self.slots.insert(slot, (key, b));
            }
            self.ui.moving = true;
            // the rest waits for the next frame, and the window goes on answering
            if !self.fake && from.elapsed() > Duration::from_millis(12) {
                break;
            }
        }
        if self.slots.len() > 200 {
            self.slots.clear();
        }
    }

    pub fn frame(&mut self, target: &ID2D1Bitmap1, k: f32, size: [f32; 2], dt: f32) -> Result<()> {
        if self.menu.is_some() {
            if self.ui.key(VK_ESCAPE) || self.ui.i.pressed && self.ui.i.at.is_none_or(|p| !has(self.menu.as_ref().unwrap().at, p)) {
                self.menu = None;
                // this press was only to close it
                (self.ui.i.pressed, self.ui.i.right) = (false, false);
                self.ui.i.keys.clear();
            }
        }
        self.ui.modal = self.menu.as_ref().map(|m| m.at);
        self.hear_keys();
        self.ui.begin(dt);
        let c = self.c.c.clone();
        unsafe {
            c.SetTarget(target);
            c.SetDpi(96.0 * k, 96.0 * k);
            c.BeginDraw();
            c.SetTransform(&windows::Foundation::Numerics::Matrix3x2::identity());
            c.Clear(Some(&paint(self.ui.t.base, 1.0)));
        }
        let left = size[0] - SIDE;
        self.stage(k, left);
        self.gallery(k, [0.0, STAGE, left, size[1] - STAGE]);
        self.side([left, 0.0, SIDE, size[1]]);
        self.word(left, size[1]);
        self.popover(size);
        let done = unsafe { c.EndDraw(None, None) };
        unsafe { c.SetTarget(None) };
        self.ui.end();
        self.try_on();
        self.paint_samples();
        done
    }

    fn hear_keys(&mut self) {
        if let Some(name) = self.capture.clone() {
            let Some((vk, mods)) = self.ui.i.keys.iter().find(|k| !keys::is_modifier(k.0.0 as u32)).copied() else { return };
            self.ui.i.keys.clear();
            self.ui.i.text.clear();
            if vk == VK_ESCAPE && mods == 0 {
                return self.deaf();
            }
            if (vk == VK_BACK || vk == VK_DELETE) && mods == 0 {
                self.deaf();
                return self.act(Act::NoKey(name));
            }
            let k = Key { mods, vk: vk.0 as u32 };
            match keys::clash(k, &name, &self.config.keys, &self.near, |k| self.fake || keys::free(k)) {
                None | Some(Clash::Writes) => {
                    self.deaf();
                    self.clash = matches!(keys::clash(k, &name, &self.config.keys, &[], |_| true), Some(Clash::Writes)).then(|| (name.clone(), k, Clash::Writes));
                    self.refused.retain(|n| *n != name);
                    self.change(None, |c, _, _| {
                        c.keys.insert(name, k);
                    });
                }
                Some(why) => self.clash = Some((name, k, why)),
            }
            return;
        }
        if self.field.is_none() && self.ui.i.keys.iter().any(|k| *k == (VK_Z, keys::CTRL)) {
            self.regret();
        }
    }

    /// The mouse rested on a style: the bar wears it until the mouse goes away.
    fn try_on(&mut self) {
        let now = Instant::now();
        if self.left.is_some_and(|t| now >= t) {
            self.unpreview();
        } else if self.left.is_some() {
            self.ui.moving = true;
        }
        if let Some((p, since)) = self.hover
            && self.trying != Some(p)
        {
            if now - since < Duration::from_millis(350) {
                self.ui.moving = true;
            } else if self.running && self.config.on {
                let mut c = self.config.clone();
                let on = self.here.get(self.sel).map(|m| m.id.clone());
                c.wear(p, on.as_deref(), &self.here);
                self.show(&c);
                self.trying = Some(p);
            }
        }
    }

    fn stage(&mut self, k: f32, w: f32) {
        let th = self.ui.t;
        let lang = self.lang;
        unsafe { self.c.c.FillRectangle(&rect([0.0, 0.0, w, STAGE]), self.c.with(th.stage, 1.0)) };
        // all in the same scale, side by side as they are on the desk
        let mut order: Vec<usize> = (0..self.here.len()).collect();
        order.sort_by_key(|i| (self.here[*i].rect.left, self.here[*i].rect.top));
        let sizes: Vec<[f32; 2]> = self.here.iter().map(|m| [(m.rect.right - m.rect.left) as f32, (m.rect.bottom - m.rect.top) as f32]).collect();
        let gap = 44.0;
        let all: f32 = sizes.iter().map(|s| s[0]).sum();
        let high = sizes.iter().fold(1.0f32, |a, s| a.max(s[1]));
        let z = (194.0 / high).min((w - 80.0 - gap * sizes.len().saturating_sub(1) as f32) / all.max(1.0));
        let mut x = (w - all * z - gap * sizes.len().saturating_sub(1) as f32) / 2.0;
        let mut boxes = vec![[0.0; 4]; self.here.len()];
        for i in &order {
            let (mw, mh) = (sizes[*i][0] * z, sizes[*i][1] * z);
            boxes[*i] = [x, SILL - mh, mw, mh];
            x += mw + gap;
        }
        // the sill, and the light that stops under the one that is being dressed
        let at = boxes.get(self.sel).copied().unwrap_or([w / 2.0, 0.0, 0.0, 0.0]);
        let (mid, wide) = (self.ui.ease(id("light", 0), at[0] + at[2] / 2.0), self.ui.ease(id("light", 1), at[2] / 2.0 + 34.0));
        self.c.glow(mid, SILL + 4.0, wide * 1.5, 62.0, th.warm, if th.light { 0.30 } else { 0.34 });
        unsafe {
            if let Ok(b) = self.c.blend(&[(0.0, th.sill[0], 1.0), (1.0, th.sill[1], 1.0)], [0.0, SILL], [0.0, SILL + 7.0]) {
                self.c.c.FillRoundedRectangle(&round([28.0, SILL, w - 56.0, 7.0], 2.5), &b);
            }
            if let Ok(b) = self.c.blend(&[(0.0, th.warm, 0.0), (0.5, if th.light { [1.0, 0.72, 0.46] } else { [1.0, 0.86, 0.68] }, 1.0), (1.0, th.warm, 0.0)], [mid - wide, 0.0], [mid + wide, 0.0]) {
                self.c.c.FillRectangle(&rect([mid - wide, SILL, 2.0 * wide, 2.5]), &b);
            }
        }
        for i in order {
            let b = boxes[i];
            let t = self.ui.touch(id("monitor", i), b);
            if t.clicked {
                self.sel = i;
                self.unpreview();
            }
            let m = self.here[i].clone();
            let mut look = if self.shown().same { self.here.iter().find(|x| x.main) } else { Some(&m) }.and_then(|m| self.shown().monitors.get(&m.id)).cloned().unwrap_or_default();
            let on = i == self.sel || self.shown().same;
            if let Some(p) = self.trying.filter(|_| on) {
                let mut c = self.config.clone();
                let id = self.here[self.target()].id.clone();
                c.wear(p, Some(&id), &self.here);
                look = c.monitors.get(&if c.same { id } else { m.id.clone() }).cloned().unwrap_or(look);
            }
            // big enough to see the bar: only the end of the desktop is shown
            let zoom = (b[2] / 620.0).clamp(0.36, 0.52);
            let shot = Shot { style: look.style, adjust: look.adjusted(), around: self.around_of(i), units: [b[2] / zoom, b[3] / zoom], px: [(b[2] * k) as u32, (b[3] * k) as u32], programs: 6 };
            let s = self.sample(id("stage", i), shot, i);
            self.c.fill(grow(b, 4.0), 5.0, if th.light { [0.13, 0.17, 0.20] } else { [0.02, 0.03, 0.04] }, 1.0);
            if let Some(s) = &s {
                self.c.image(s, b, 1.0);
            }
            if !self.shown().on || !self.running {
                self.c.fill(b, 0.0, [0.0; 3], 0.35);
            }
            if t.hot && i != self.sel || t.focused {
                self.c.line(grow(b, 6.0), 7.0, th.ink, 0.8, 1.5);
            }
            let name = if m.main { lang.t("Principal", "Main") } else { m.label.as_str() };
            let more = format!("{} × {}", sizes[i][0], sizes[i][1]);
            let wide = b[2].max(130.0);
            let under = [b[0] + (b[2] - wide) / 2.0, SILL + 12.0, wide, 20.0];
            self.c.text(name, Font::Title, 13.5, if i == self.sel { th.ink } else { th.dim }, under, At::Middle);
            self.c.text(&more, Font::Text, 11.5, th.dim, [under[0], under[1] + 18.0, wide, 16.0], At::Middle);
        }
    }

    fn gallery(&mut self, k: f32, b: Box) {
        let th = self.ui.t;
        let lang = self.lang;
        let t = |pt, en| lang.t(pt, en);
        let head = b[1] + 14.0;
        // the two shelves
        let mut x = b[0] + 28.0;
        for (i, name) in [t("Prontos", "Ready-made"), t("Meus", "Mine")].iter().enumerate() {
            let on = self.mine == (i == 1);
            let w = self.c.size(name, Font::Title, 19.0)[0];
            let one = [x, head, w + 4.0, 32.0];
            let touch = self.ui.touch(id("shelf", i), one);
            self.c.text(name, Font::Title, 19.0, if on || touch.hot { th.ink } else { th.dim }, one, At::Left);
            if on {
                self.c.fill([x, head + 31.0, w, 2.5], 1.0, th.warm, 1.0);
            }
            if touch.focused {
                self.c.line(grow(one, 3.0), 6.0, th.ink, 1.0, 2.0);
            }
            if touch.clicked {
                (self.mine, self.scroll[0]) = (i == 1, 0.0);
                self.unpreview();
            }
            x += w + 26.0;
        }
        let text = t("Importar um arquivo", "Import a file");
        let w = self.ui.wide(&self.c, text);
        if self.ui.button(&self.c, id("import", 0), [b[0] + b[2] - 28.0 - w, head, w, 30.0], text, Kind::Plain, true) {
            self.out.push(Order::Import);
        }

        let area = [b[0], b[1] + 58.0, b[2], b[3] - 58.0];
        let picks: Vec<Pick> = if self.mine { self.config.mine.iter().map(|m| Pick::Mine(m.id)).collect() } else { Style::ALL.iter().map(|s| Pick::Ready(*s)).collect() };
        if picks.is_empty() {
            let text = t("Nenhum estilo seu ainda. Mexa em qualquer estilo pronto e a sua cópia aparece aqui, ou salve o que está usando agora no botão ao lado.", "No styles of yours yet. Change anything in a ready-made one and your copy shows up here, or save what you are wearing with the button on the right.");
            self.c.lines(text, 14.0, Some(th.dim), area[0] + 28.0, area[1] + 24.0, 460f32.min(area[2] - 56.0));
            return;
        }
        let room = area[2] - 56.0;
        let gap = 18.0;
        let n = ((room + gap) / (216.0 + gap)).floor().max(1.0);
        let w = ((room + gap) / n - gap).min(330.0);
        let pic = (w * 0.41).round();
        let step = [w + gap, pic + 34.0 + 16.0];
        self.tall[0] = (picks.len() as f32 / n).ceil() * step[1] + 12.0;
        let y0 = self.slide(0, area);
        self.ui.clip(&self.c, area);
        let worn = self.here.get(self.sel).and_then(|m| self.config.worn_on(m, &self.here));
        let mut near = None;
        for (i, p) in picks.into_iter().enumerate() {
            let (cx, cy) = (area[0] + 28.0 + (i as f32 % n) * step[0], y0 + 4.0 + (i as f32 / n).floor() * step[1]);
            if cy > area[1] + area[3] || cy + step[1] < area[1] {
                // still a stop for the keyboard
                self.ui.touch(id("card", p), [cx, cy, w, pic]);
                continue;
            }
            let picture = [cx, cy, w, pic];
            let bar = [cx, cy + pic + 3.0, w, 30.0];
            let star = [cx + w - 58.0, bar[1], 28.0, 28.0];
            let dots = [cx + w - 28.0, bar[1], 28.0, 28.0];
            let naming = matches!(&self.field, Some((id, false, _)) if p == Pick::Mine(*id));
            let main = self.ui.touch(id("card", p), picture);
            if main.hot {
                near = Some(p);
            }
            let (style, adjust) = match p {
                Pick::Ready(s) => (s, Adjust::default()),
                Pick::Mine(m) => self.config.my(m).and_then(|m| self.here.get(self.sel).and_then(|h| m.of(h))).map(|l| (l.style, l.adjusted())).unwrap_or_default(),
            };
            let shot = Shot { style, adjust, around: self.around_of(self.sel), units: [460.0, 460.0 * pic / w], px: [(w * k) as u32, (pic * k) as u32], programs: 3 };
            let s = self.sample(id("sample", p), shot, self.sel);
            let up = self.ui.ease(id("up", p), main.hot as u8 as f32);
            self.c.fill(picture, 9.0, th.plate, 1.0);
            if let Some(s) = &s
                && self.c.inside(picture, 9.0).is_ok()
            {
                // it comes a little closer
                let e = 5.0 * up;
                self.c.image(s, [cx - e, cy - e * pic / w, w + 2.0 * e, pic + 2.0 * e * pic / w], 1.0);
                self.c.free();
            }
            let on = worn == Some(p);
            if on {
                self.c.line(grow(picture, 3.0), 12.0, th.warm, 1.0, 2.0);
            } else if up > 0.0 {
                self.c.line(grow(picture, 3.0), 12.0, th.edge, up, 1.5);
            }
            if main.focused {
                self.c.line(grow(picture, 5.0), 14.0, th.ink, 1.0, 2.0);
            }
            if naming {
                let (id, _, mut f) = self.field.take().unwrap();
                match self.ui.field(&self.c, [cx, bar[1] + 1.0, w - 4.0, 28.0], &mut f) {
                    None => self.field = Some((id, false, f)),
                    Some(ok) if ok || f.s != self.config.called(p, lang) && !self.ui.key(VK_ESCAPE) => self.change(None, |c, _, l| c.rename(id, &f.s, l)),
                    Some(_) => {}
                }
                continue;
            }
            let name = self.config.called(p, lang);
            self.c.text(&name, if on { Font::Strong } else { Font::Text }, 13.5, th.ink, [cx + 2.0, bar[1], w - 64.0, 28.0], At::Left);
            let liked = self.config.is_favorite(p);
            if self.ui.glyph(&self.c, id("star", p), star, if liked { "\u{e735}" } else { "\u{e734}" }, if liked { th.warm } else { th.dim }) {
                self.change(None, |c, _, _| c.favor(p, !liked));
            }
            if self.ui.glyph(&self.c, id("dots", p), dots, "\u{e712}", th.dim) || main.right {
                self.menu = Some(self.menu_of(p, dots));
            }
            if main.clicked {
                self.wear(p);
            }
        }
        self.ui.unclip(&self.c);
        self.rest(near);
    }
    fn rest(&mut self, near: Option<Pick>) {
        let near = near.filter(|_| self.menu.is_none() && self.field.is_none() && self.draft.is_none() && self.capture.is_none());
        match near {
            Some(p) => {
                self.left = None;
                if self.hover.is_none_or(|h| h.0 != p) {
                    // from one to another it is quicker: the person is already comparing
                    let head = if self.trying.is_some() { Duration::from_millis(200) } else { Duration::ZERO };
                    self.hover = Some((p, Instant::now() - head));
                }
            }
            None => {
                self.hover = None;
                if self.trying.is_some() && self.left.is_none() {
                    self.left = Some(Instant::now() + Duration::from_millis(250));
                }
            }
        }
    }
    fn menu_of(&self, p: Pick, at: Box) -> Menu {
        let t = |pt, en| self.lang.t(pt, en).to_string();
        let mut items = vec![];
        if let Pick::Mine(id) = p {
            if self.config.worn == Some(id) && self.config.changed(&self.here) {
                items.push((t("Atualizar com o que estou usando", "Update with what I am wearing"), Act::Renew(id), false));
            }
            items.push((t("Renomear", "Rename"), Act::Rename(id), false));
            items.push((t("Duplicar", "Duplicate"), Act::Copy(id), false));
            items.push((t("Exportar para um arquivo", "Export to a file"), Act::Export(id), false));
        } else if self.here.len() > 1 && !self.config.same {
            items.push((t("Aplicar em todos os monitores", "Apply to every monitor"), Act::Everywhere(p), false));
        }
        items.push((t("Definir um atalho", "Set a shortcut"), Act::Key(p.to_string()), false));
        if self.config.keys.contains_key(&p.to_string()) {
            items.push((t("Tirar o atalho", "Remove the shortcut"), Act::NoKey(p.to_string()), false));
        }
        if let Pick::Mine(id) = p {
            items.push((t("Apagar", "Delete"), Act::Drop(id), false));
        }
        Menu { at, items }
    }

    /// The wheel moves a column, and it never passes its end. Returns where its top is.
    fn slide(&mut self, i: usize, area: Box) -> f32 {
        let most = (self.tall[i] - area[3]).max(0.0);
        if self.menu.is_none() && self.ui.i.at.is_some_and(|p| has(area, p)) {
            self.scroll[i] -= self.ui.i.wheel * 90.0;
        }
        self.scroll[i] = self.scroll[i].clamp(0.0, most);
        let at = self.ui.ease(id("scroll", i), self.scroll[i]);
        if most > 0.0 {
            let (h, x) = ((area[3] * area[3] / self.tall[i]).max(36.0), area[0] + area[2] - 7.0);
            self.c.fill([x, area[1] + (area[3] - h) * at / most, 4.0, h], 2.0, self.ui.t.edge, 0.55);
        }
        area[1] - at
    }

    fn title(&mut self, b: Box) -> f32 {
        let th = self.ui.t;
        let lang = self.lang;
        let t = |pt, en| lang.t(pt, en);
        let look = self.look();
        let mine = self.shown().worn.and_then(|id| self.shown().my(id)).cloned();
        let changed = self.shown().changed(&self.here);
        let mut y = b[1];
        if let Some((id, true, mut f)) = self.field.take() {
            match self.ui.field(&self.c, [b[0], y, b[2], 34.0], &mut f) {
                None => self.field = Some((id, true, f)),
                Some(_) if self.ui.key(VK_ESCAPE) => {}
                Some(_) => self.change(None, |c, _, l| c.rename(id, &f.s, l)),
            }
        } else {
            let name = mine.as_ref().map_or(lang.style(look.style).to_string(), |m| m.name.clone());
            self.c.text(&name, Font::Title, 23.0, th.ink, [b[0], y, b[2], 34.0], At::Left);
        }
        y += 36.0;
        let state = match &mine {
            None => t("Estilo pronto", "Ready-made style").to_string(),
            Some(m) if m.draft => format!("{} {}", t("Sua cópia de", "Your copy of"), lang.style(look.style)),
            Some(_) if changed => t("Seu estilo, com mudanças que ainda não foram salvas", "Your style, with changes not saved yet").to_string(),
            Some(_) => t("Seu estilo", "Your style").to_string(),
        };
        y += self.c.lines(&state, 13.0, Some(th.dim), b[0], y, b[2]) + 12.0;
        match &mine {
            Some(m) if m.draft => {
                let text = t("Dar um nome e salvar", "Name it and save");
                let w = self.ui.wide(&self.c, text);
                if self.ui.button(&self.c, id("name", 0), [b[0], y, w, 32.0], text, Kind::Main, true) {
                    self.rename(m.id, true);
                }
                y += 44.0;
            }
            Some(m) if changed => {
                let (a, n) = (t("Atualizar", "Update"), t("Salvar como novo", "Save as new"));
                let (wa, wn) = (self.ui.wide(&self.c, a), self.ui.wide(&self.c, n));
                if self.ui.button(&self.c, id("renew", 0), [b[0], y, wa, 32.0], a, Kind::Main, true) {
                    self.act(Act::Renew(m.id));
                }
                if self.ui.button(&self.c, id("keep", 0), [b[0] + wa + 8.0, y, wn, 32.0], n, Kind::Plain, true) {
                    self.keep();
                }
                y += 44.0;
            }
            Some(_) => {}
            None => {
                let text = t("Salvar nos meus", "Save to mine");
                let w = self.ui.wide(&self.c, text);
                if self.ui.button(&self.c, id("keep", 0), [b[0], y, w, 32.0], text, Kind::Plain, true) {
                    self.keep();
                }
                y += 44.0;
            }
        }
        y
    }

    fn side(&mut self, b: Box) {
        let th = self.ui.t;
        let lang = self.lang;
        let t = |pt, en| lang.t(pt, en);
        unsafe { self.c.c.FillRectangle(&rect(b), self.c.with(th.panel, 1.0)) };
        let y0 = self.slide(1, b);
        self.ui.clip(&self.c, b);
        let (x, w) = (b[0] + 22.0, b[2] - 44.0);
        let mut y = y0 + 20.0;

        // the bar is not wearing anything, and why
        let trouble = if !self.running {
            Some((t("A Soleira está fechada, e a barra é a do Windows.", "Soleira is closed, and the taskbar is the one of Windows."), t("Abrir e vestir a barra", "Open and dress the taskbar")))
        } else if !self.config.on {
            let why = match self.config.brake {
                Some(Brake::Falls) => t("O Explorer caiu duas vezes em poucos minutos, então a Soleira se desligou e devolveu a barra.", "Explorer fell twice in a few minutes, so Soleira turned itself off and gave the taskbar back."),
                Some(Brake::NewWindows) => t("Este Windows é novo para a Soleira e o Explorer caiu ao vestir a barra, então ela se desligou.", "This build of Windows is new to Soleira and Explorer fell when the taskbar was dressed, so it turned itself off."),
                None => t("Pausada. A barra é a do Windows, e o que você mudar aqui aparece quando ela voltar.", "Paused. The taskbar is the one of Windows, and what you change here shows when it is back."),
            };
            Some((why, t("Vestir a barra", "Dress the taskbar")))
        } else {
            None
        };
        if let Some((why, what)) = trouble {
            y += self.c.lines(why, 13.0, Some(th.ink), x, y, w) + 10.0;
            let wide = self.ui.wide(&self.c, what);
            if self.ui.button(&self.c, id("dress", 0), [x, y, wide, 32.0], what, Kind::Main, true) {
                let closed = !self.running;
                self.change(None, |c, _, _| c.on = true);
                if closed {
                    self.out.push(Order::Launch);
                }
            }
            y += 46.0;
            self.c.fill([x, y, w, 1.0], 0.0, th.thin, 1.0);
            y += 16.0;
        }

        y = self.title([x, y, w, 0.0]);
        if self.here.len() > 1 {
            let same = self.config.same;
            if self.ui.switch(&self.c, id("same", 0), [x, y, w, 32.0], lang.same(), same) {
                self.change(None, |c, here, l| c.tweak(here, l, |c| c.same = !same));
            }
            y += 42.0;
        }
        let dock = self.look().style.dock();
        for part in [Part::Shape, Part::Corner, Part::Color, Part::Scenes, Part::Icons, Part::Keys, Part::Program] {
            let name = match part {
                Part::Shape => t("Ajustes", "Adjustments"),
                Part::Corner => t("Canto do relógio", "Clock corner"),
                Part::Color => t("Cor", "Color"),
                Part::Scenes => lang.scenes(),
                Part::Icons => t("Ícones da doca", "Dock icons"),
                Part::Keys => t("Atalhos", "Shortcuts"),
                Part::Program => t("Programa", "Program"),
            };
            if part == Part::Icons && !dock {
                continue;
            }
            self.c.fill([x, y, w, 1.0], 0.0, th.thin, 1.0);
            let head = [x - 10.0, y + 4.0, w + 20.0, 38.0];
            let touch = self.ui.touch(id("part", part), head);
            let near = self.ui.ease(id("part near", part), touch.hot as u8 as f32);
            self.c.fill(head, 8.0, th.ink, 0.06 * near);
            let open = self.open == Some(part);
            self.c.text(name, Font::Title, 15.5, th.ink, [x, head[1], w - 30.0, 38.0], At::Left);
            self.c.text(if open { "\u{e70e}" } else { "\u{e70d}" }, Font::Icon, 11.0, th.dim, [x + w - 22.0, head[1], 22.0, 38.0], At::Middle);
            if touch.focused {
                self.c.line(head, 8.0, th.ink, 1.0, 2.0);
            }
            if touch.clicked {
                self.open = (!open).then_some(part);
                self.deaf();
            }
            y += 46.0;
            if open {
                y = match part {
                    Part::Shape => self.shape(x, y, w),
                    Part::Corner => self.corner(x, y, w),
                    Part::Color => self.color(x, y, w),
                    Part::Scenes => self.scenes(x, y, w),
                    Part::Icons => self.icons(x, y, w),
                    Part::Keys => self.shortcuts(x, y, w),
                    Part::Program => self.program(x, y, w),
                } + 14.0;
            }
        }
        self.tall[1] = y - y0 + 20.0;
        self.ui.unclip(&self.c);
        // the keyboard went to something that is out of sight
        if self.ui.key(VK_TAB)
            && let Some(f) = self.ui.focused_at.filter(|f| f[0] >= b[0])
        {
            if f[1] < b[1] + 10.0 {
                self.scroll[1] += f[1] - b[1] - 60.0;
            } else if f[1] + f[3] > b[1] + b[3] - 10.0 {
                self.scroll[1] += f[1] + f[3] - b[1] - b[3] + 60.0;
            }
        }
    }

    /// A value with its name and its number. True while it is where the style made it.
    #[allow(clippy::too_many_arguments)]
    fn value(&mut self, name: &str, unit: &str, x: f32, y: f32, w: f32, now: Option<f32>, own: f32, range: [f32; 2], set: fn(&mut Adjust, Option<f32>)) -> f32 {
        let th = self.ui.t;
        let v = now.unwrap_or(own);
        let k = if unit == "%" { 100.0 } else { 1.0 };
        self.c.text(name, Font::Text, 13.5, th.ink, [x, y, w - 90.0, 20.0], At::Left);
        self.c.text(&format!("{}{unit}", (v * k).round()), Font::Text, 13.0, if now.is_some() { th.warm } else { th.dim }, [x + w - 90.0, y, 90.0, 20.0], At::Right);
        let (to, done) = self.ui.slider(&self.c, id("value", name), [x - 9.0, y + 19.0, w + 18.0, 24.0], v, range[0], range[1], None);
        if let Some(to) = to {
            let to = if k > 1.0 { (to * 100.0).round() / 100.0 } else { to.round() };
            // back on the mark of the style it is nothing that was changed
            let same = (to - own).abs() <= (range[1] - range[0]) * 0.012;
            self.adjust(done, |a| set(a, (!same).then_some(to)));
        }
        y + 50.0
    }

    fn shape(&mut self, x: f32, mut y: f32, w: f32) -> f32 {
        let lang = self.lang;
        let t = |pt, en| lang.t(pt, en);
        let l = self.look();
        let (s, a) = (l.style, l.adjusted());
        if s.glass() {
            y = self.value(t("Força do vidro", "Glass refraction"), "%", x, y, w, a.refraction, 1.0, [0.0, 2.0], |a, v| a.refraction = v);
            y = self.value(t("Desfoque", "Blur"), "", x, y, w, a.blur, 9.0, [0.0, 30.0], |a, v| a.blur = v);
        }
        if s.dock() {
            let side = a.icons.unwrap_or(44.0);
            let own = crate::dock::Sizes::of(side, None).height.round();
            y = self.value(t("Tamanho dos ícones", "Icon size"), " px", x, y, w, a.icons, 44.0, [32.0, 64.0], |a, v| a.icons = v);
            y = self.value(t("Altura", "Height"), " px", x, y, w, a.height, own, [56.0, 110.0], |a, v| a.height = v);
            y = self.value(t("Cantos", "Corners"), " px", x, y, w, a.corners, (26.0 * (side / 44.0).sqrt()).round(), [0.0, 40.0], |a, v| a.corners = v);
            y = self.value(t("Distância da borda", "Distance from the edge"), " px", x, y, w, a.gap, 6.0, [0.0, 60.0], |a, v| a.gap = v);
        } else if s.loose() {
            y = self.value(t("Altura", "Height"), " px", x, y, w, a.height, 42.0, [34.0, 46.0], |a, v| a.height = v);
            y = self.value(t("Cantos", "Corners"), " px", x, y, w, a.corners, 19.0, [0.0, 23.0], |a, v| a.corners = v);
            y = self.value(t("Distância das pontas", "Distance from the ends"), " px", x, y, w, a.gap, 5.0, [0.0, 200.0], |a, v| a.gap = v);
        }
        if s.dock() {
            let over = self.config.dock.over();
            if self.ui.switch(&self.c, id("over", 0), [x, y, w, 30.0], lang.over_windows(), over) {
                self.change(None, |c, _, _| {
                    c.dock.over = Some(!over);
                    if !over {
                        c.dock.hide = c.dock.hide.map(|_| false);
                    }
                });
            }
            y += 34.0;
            let only = self.config.dock.only_covering;
            if over {
                if self.ui.switch(&self.c, id("covering", 0), [x, y, w, 30.0], lang.only_covering(), only) {
                    self.change(None, |c, _, _| c.dock.only_covering = !only);
                }
                y += 34.0;
            }
            let text = match (over, only) {
                (false, _) => t("As janelas param antes da doca, como na barra do Windows.", "Windows stop before the dock, as with the taskbar of Windows."),
                (_, false) => t("Não tira espaço da tela, e se esconde quando uma janela ocupa tudo. O mouse na borda chama de volta.", "Takes no room of the screen, and goes away when a window fills it. The mouse on the edge brings it back."),
                _ => t("Com uma janela na tela toda, a doca olha o que está embaixo dela: vazio, continua ali; texto, botão ou imagem, sai da frente. O mouse na borda chama de volta.", "With a window over the whole screen, the dock looks at what is under it: nothing there, it stays; text, a button or a picture, it gets out of the way. The mouse on the edge brings it back."),
            };
            y += self.c.lines(text, 12.5, Some(self.ui.t.dim), x, y, w) + 14.0;
        }
        if !s.loose() {
            let th = self.ui.t;
            y += self.c.lines(t("Este estilo ocupa a barra inteira, então aqui só a cor muda.", "This style fills the whole taskbar, so only its color changes."), 13.0, Some(th.dim), x, y, w) + 12.0;
        }
        let text = t("Voltar ao padrão", "Back to the default");
        let wide = self.ui.wide(&self.c, text);
        if self.ui.button(&self.c, id("default", 0), [x, y, wide, 32.0], text, Kind::Plain, !a.untouched()) {
            let text = t("Voltou ao padrão", "Back to the default").to_string();
            let mut c = self.config.clone();
            self.with_look(&mut c, |l| l.change(|a| *a = Adjust::default()));
            self.change(Some(text), |to, _, _| (to.monitors, to.mine, to.worn) = (c.monitors, c.mine, c.worn));
        }
        y + 38.0
    }

    /// The piece of the clock and of the icons beside it.
    fn corner(&mut self, x: f32, mut y: f32, w: f32) -> f32 {
        let lang = self.lang;
        let t = |pt, en| lang.t(pt, en);
        let l = self.look();
        let a = l.adjusted();
        let (corners, gap) = if l.style.dock() { (19.0, 5.0) } else if l.style.loose() { (a.corners.unwrap_or(19.0).round(), a.gap.unwrap_or(5.0).round()) } else { (19.0, 0.0) };
        let deep = deep(Side::Bottom, self.config.corner.two());
        let dock = l.style.dock().then(|| crate::dock::Sizes::stands(&a));
        let now = corner(l.style, &a, 48.0, deep, dock);
        let own = corner(l.style, &Adjust { tray_height: None, ..a }, 48.0, deep, dock);
        let tallest = dock.map_or(46.0, |d| d[1].max(46.0).round());
        let alone = l.style.islands();
        let head = |v: &mut Self, name: &str, y: f32| {
            v.c.text(name, Font::Title, 14.0, v.ui.t.ink, [x, y + 4.0, w, 24.0], At::Left);
            y + 34.0
        };
        y = head(self, t("Tamanho e lugar", "Size and place"), y - 4.0);
        y = self.value(t("Tamanho", "Size"), "%", x, y, w, a.tray_scale.map(|_| now.scale), 1.0, [SCALES[0], (biggest(48.0, deep) * 100.0).floor() / 100.0], |a, v| a.tray_scale = v);
        y = self.value(t("Espaço entre as partes", "Room between the parts"), " px", x, y, w, a.tray_space, 0.0, SPACES, |a, v| a.tray_space = v);
        // as far as the programs in the middle, on the monitor that is being changed
        let far = self.here.get(self.target()).map_or(1000.0, |m| (m.rect.right - m.rect.left) as f32 / m.scale / 2.0 - 250.0).clamp(200.0, 1200.0);
        y = self.value(t("Distância da ponta", "Distance from the end"), " px", x, y, w, a.tray_gap, gap, [0.0, far], |a, v| a.tray_gap = v);
        y = self.value(t("Subir ou descer", "Up or down"), " px", x, y, w, a.tray_lift.map(|_| now.moved), 0.0, now.lifts, |a, v| a.tray_lift = v);
        if self.config.corner.two() {
            let th = self.ui.t;
            y += self.c.lines(t("Relógio com data, ou o teclado, têm duas linhas e enchem a barra antes. Sem eles o tamanho vai até 200%.", "The clock with its date, or the keyboard, have two lines and fill the bar sooner. Without them the size goes up to 200%."), 12.5, Some(th.dim), x, y - 6.0, w) + 8.0;
        }
        if alone {
            let glass = l.style.glass();
            y = head(self, if glass { t("Vidro", "Glass") } else { t("Fundo", "Background") }, y);
            let text = if glass { t("Vidro atrás dele", "Glass behind it") } else { t("Fundo atrás dele", "Background behind it") };
            if self.ui.switch(&self.c, id("tray glass", 0), [x, y, w, 30.0], text, now.glass) {
                self.adjust(true, |a| a.tray_glass = now.glass.then_some(false));
            }
            y += 38.0;
            if now.glass {
                y = self.value(t("Altura", "Height"), " px", x, y, w, a.tray_height.map(|_| now.height.round()), own.height.round(), [20.0, tallest], |a, v| a.tray_height = v.map(|v| if v > 46.0 && v >= crate::dock::Sizes::stands(a)[1].round() { AS_THE_DOCK } else { v }));
                if dock.is_some() {
                    let th = self.ui.t;
                    y += self.c.lines(t("No fim, fica da altura da doca e acompanha ela.", "All the way, it is as tall as the dock and follows it."), 12.5, Some(th.dim), x, y - 6.0, w) + 6.0;
                }
                y = self.value(t("Cantos", "Corners"), " px", x, y, w, a.tray_corners.map(|v| v.min(now.height / 2.0)), if dock.is_some() { now.round.round() } else { corners.min(23.0) }, [0.0, (now.height / 2.0).round().max(23.0)], |a, v| a.tray_corners = v);
                y = self.value(t("Folga antes dos ícones", "Room before the icons"), " px", x, y, w, a.tray_pad, 9.0, [0.0, 40.0], |a, v| a.tray_pad = v);
                y = self.value(t("Folga depois dos ícones", "Room after the icons"), " px", x, y, w, a.tray_tail, 0.0, [0.0, 40.0], |a, v| a.tray_tail = v);
            }
            if now.glass && glass {
                y = self.value(t("Transparência", "Transparency"), "%", x, y, w, a.tray_clear, 0.0, [0.0, 1.0], |a, v| a.tray_clear = v);
                y = self.value(t("Força do vidro", "Glass refraction"), "%", x, y, w, a.tray_refraction, a.refraction.unwrap_or(1.0), [0.0, 2.0], |a, v| a.tray_refraction = v);
                y = self.value(t("Desfoque", "Blur"), "", x, y, w, a.tray_blur, a.blur.unwrap_or(9.0), [0.0, 30.0], |a, v| a.tray_blur = v);
                y = self.value(t("Luz da borda", "Light on the edge"), "%", x, y, w, a.tray_shine, 1.0, [0.0, 2.0], |a, v| a.tray_shine = v);
                let th = self.ui.t;
                self.c.text(t("Cor", "Color"), Font::Text, 13.5, th.ink, [x, y, w, 20.0], At::Left);
                let all: Vec<Option<Color>> = [None].into_iter().chain(colors().into_iter().map(Some)).collect();
                let (picked, named) = self.swatches("tray swatch", &all, a.tray_color, t("A mesma da doca", "The same as the dock"), x, y + 24.0, w);
                if let Some(c) = picked {
                    self.adjust(true, |a| a.tray_color = c);
                }
                self.c.text(named.unwrap_or(""), Font::Text, 13.0, th.dim, [x, y + 62.0, w, 20.0], At::Left);
                y += 90.0;
                if a.tray_color.or(a.color).is_some() {
                    y = self.value(t("Força da cor", "Strength of the color"), "%", x, y, w, a.tray_opacity, a.opacity.unwrap_or(0.35), [0.1, 1.0], |a, v| a.tray_opacity = v);
                }
            }
            if !now.glass {
                y = self.value(t("Névoa que segura a leitura", "Haze that keeps it readable"), "%", x, y, w, a.tray_halo, 1.0, [0.0, 1.0], |a, v| a.tray_halo = v);
            }
        }
        let text = t("Canto como veio", "Corner as it came");
        let wide = self.ui.wide(&self.c, text);
        if self.ui.button(&self.c, id("default corner", 0), [x, y, wide, 32.0], text, Kind::Plain, a.without_corner() != a) {
            self.adjust(true, |a| *a = a.without_corner());
        }
        y += 44.0;
        let th = self.ui.t;
        self.c.text(t("O que aparece", "What it shows"), Font::Title, 14.0, th.ink, [x, y + 4.0, w, 24.0], At::Left);
        y += 34.0;
        for thing in Thing::ALL {
            let name = match thing {
                Thing::Arrow => t("Seta dos ícones ocultos", "Arrow of the hidden icons"),
                Thing::Icons => t("Ícones de programas", "Icons of programs"),
                Thing::Notices => t("Microfone, câmera e caneta em uso", "Microphone, camera and pen in use"),
                Thing::Keyboard => t("Teclado", "Keyboard"),
                Thing::Network => t("Internet", "Internet"),
                Thing::Sound => t("Som", "Sound"),
                Thing::Battery => t("Bateria", "Battery"),
                Thing::Clock => t("Relógio", "Clock"),
                Thing::Date => t("Data", "Date"),
                Thing::Bell => t("Sino de notificações", "Notification bell"),
                Thing::Desktop => t("Mostrar área de trabalho, na ponta", "Show desktop, at the end"),
            };
            let on = self.config.corner.shows(thing);
            if self.ui.switch(&self.c, id("thing", thing), [x, y, w, 28.0], name, on) {
                self.change(None, |c, _, _| c.corner.show(thing, !on));
            }
            y += 32.0;
        }
        y + 4.0 + self.c.lines(t("Vale para todos os monitores e estilos. O que você desliga continua funcionando pelos atalhos do Windows: Win+A, Win+N.", "It is the same on every monitor and style. What you turn off still works with the shortcuts of Windows: Win+A, Win+N."), 12.5, Some(th.dim), x, y + 4.0, w)
    }

    /// A row of colors: the one that was picked now, and the name to say under it.
    #[allow(clippy::too_many_arguments)]
    fn swatches(&mut self, key: &str, all: &[Option<Color>], now: Option<Color>, none: &'static str, x: f32, y: f32, w: f32) -> (Option<Option<Color>>, Option<&'static str>) {
        let (th, lang) = (self.ui.t, self.lang);
        let around = self.around_of(self.target());
        let pitch = w / all.len() as f32;
        let r = (pitch / 2.0 - 3.0).min(14.0);
        let (mut named, mut picked) = (None, None);
        // as the bar shows it: dark or light enough for the text over it
        let pair = |c: Color| match c {
            Color::Windows => (around.accent, around.accent),
            Color::Wallpaper => around.paper.unwrap_or((th.plate, th.edge)),
            Color::Plain(a) => (a, a),
            Color::Blend(a, b) => (a, b),
        };
        for (i, c) in all.iter().enumerate() {
            let (cx, cy) = (x + pitch * (i as f32 + 0.5), y + 16.0);
            let touch = self.ui.touch(id(key, i), [cx - pitch / 2.0, y, pitch, 32.0]);
            match c {
                Some(c) => {
                    let (a, b) = pair(*c);
                    let (a, b) = (readable(a, around.light), readable(b, around.light));
                    if let Ok(g) = self.c.blend(&[(0.0, a, 1.0), (1.0, b, 1.0)], [cx - r, cy - r], [cx + r, cy + r]) {
                        unsafe { self.c.c.FillRoundedRectangle(&round([cx - r, cy - r, 2.0 * r, 2.0 * r], r), &g) };
                    }
                    self.c.line([cx - r, cy - r, 2.0 * r, 2.0 * r], r, th.edge, 1.0, 1.0);
                }
                None => {
                    self.c.line([cx - r, cy - r, 2.0 * r, 2.0 * r], r, th.edge, 1.0, 1.5);
                    self.c.text("\u{e711}", Font::Icon, 10.0, th.dim, [cx - r, cy - r, 2.0 * r, 2.0 * r], At::Middle);
                }
            }
            let name = if c.is_none() { none } else { lang.color(i - all[0].is_none() as usize) };
            if *c == now {
                self.c.line([cx - r - 3.0, cy - r - 3.0, 2.0 * r + 6.0, 2.0 * r + 6.0], r + 3.0, th.warm, 1.0, 2.0);
                named = named.or(Some(name));
            }
            if touch.hot || touch.focused {
                named = Some(name);
            }
            if touch.focused {
                self.c.line([cx - r - 5.0, cy - r - 5.0, 2.0 * r + 10.0, 2.0 * r + 10.0], r + 5.0, th.ink, 1.0, 2.0);
            }
            if touch.clicked && *c != now {
                picked = Some(*c);
            }
        }
        (picked, named)
    }
    fn color(&mut self, x: f32, mut y: f32, w: f32) -> f32 {
        let th = self.ui.t;
        let lang = self.lang;
        let t = |pt, en| lang.t(pt, en);
        let l = self.look();
        let a = l.adjusted();
        let around = self.around_of(self.target());
        let own = l.style == Style::Color;
        let now = a.color.or(own.then_some(OWN));
        let all: Vec<Option<Color>> = (!own).then_some(None).into_iter().chain(colors().into_iter().map(Some)).collect();
        // as the bar shows it: dark or light enough for the text over it
        let pair = |c: Color| match c {
            Color::Windows => (around.accent, around.accent),
            Color::Wallpaper => around.paper.unwrap_or((th.plate, th.edge)),
            Color::Plain(a) => (a, a),
            Color::Blend(a, b) => (a, b),
        };
        let (picked, named) = self.swatches("swatch", &all, now, t("Sem cor", "No color"), x, y, w);
        if let Some(c) = picked {
            let c = c.filter(|c| !(own && *c == OWN));
            self.adjust(true, |a| a.color = c);
        }
        y += 38.0;
        self.c.text(named.unwrap_or(t("Sua mistura", "Your own mix")), Font::Text, 13.0, th.dim, [x, y, w, 20.0], At::Left);
        y += 30.0;

        // its own mix
        let (first, last) = now.map_or((th.plate, th.plate), pair);
        let two = matches!(now, Some(Color::Blend(..)));
        if self.ui.switch(&self.c, id("two", 0), [x, y, w, 30.0], t("Duas cores", "Two colors"), two) {
            let to = if two { Color::Plain(first) } else { Color::Blend(first, rgb({ let h = hsl(first); [(h[0] + 0.08) % 1.0, h[1], (h[2] + 0.12).min(0.9)] })) };
            (self.second, self.mixing) = (false, None);
            self.adjust(true, |a| a.color = Some(to));
        }
        y += 38.0;
        if two {
            let names = [t("Na esquerda", "On the left"), t("Na direita", "On the right")];
            if let Some(i) = self.ui.choice(&self.c, "which", [x, y, w, 32.0], &names, self.second as usize) {
                (self.second, self.mixing) = (i == 1, None);
            }
            y += 42.0;
        }
        let edited = if two && self.second { last } else { first };
        let mut v = self.mixing.filter(|m| (0..3).all(|i| (m.0[i] - edited[i]).abs() < 0.006)).map_or_else(|| hsl(edited), |m| m.1);
        let rainbow: Vec<(f32, Rgb, f32)> = (0..=6).map(|i| (i as f32 / 6.0, rgb([i as f32 / 6.0, 0.75, 0.5]), 1.0)).collect();
        let tracks = [
            (t("Matiz", "Hue"), rainbow),
            (t("Saturação", "Saturation"), vec![(0.0, rgb([v[0], 0.0, v[2]]), 1.0), (1.0, rgb([v[0], 1.0, v[2]]), 1.0)]),
            (t("Claridade", "Lightness"), vec![(0.0, [0.0; 3], 1.0), (0.5, rgb([v[0], v[1], 0.5]), 1.0), (1.0, [1.0; 3], 1.0)]),
        ];
        for (i, (name, stops)) in tracks.iter().enumerate() {
            self.c.text(name, Font::Text, 13.0, th.ink, [x, y, 84.0, 26.0], At::Left);
            let (to, done) = self.ui.slider(&self.c, id("mix", i), [x + 80.0, y, w - 76.0, 26.0], v[i], 0.0, 1.0, Some(stops));
            if let Some(to) = to {
                v[i] = to;
                let c = rgb(v);
                self.mixing = Some((c, v));
                let new = if !two { Color::Plain(c) } else if self.second { Color::Blend(first, c) } else { Color::Blend(c, last) };
                self.adjust(done, |a| a.color = Some(new));
            }
            y += 32.0;
        }
        y += 8.0;
        if now.is_some() {
            let made = match l.style {
                Style::Color => 0.9,
                Style::Transparent => 0.2,
                s if s.glass() => 0.35,
                _ => 0.45,
            };
            y = self.value(t("Opacidade", "Opacity"), "%", x, y, w, a.opacity, made, [0.1, 1.0], |a, v| a.opacity = v);
        }
        let music = a.music == Some(true);
        if self.ui.switch(&self.c, id("music", 0), [x, y, w, 30.0], lang.music(), music) {
            self.adjust(true, |a| a.music = (!music).then_some(true));
        }
        y + 34.0
    }

    fn pop(&mut self, at: Box, items: Vec<(String, Act, bool)>) {
        self.menu = Some(Menu { at, items });
    }
    fn scenes(&mut self, x: f32, mut y: f32, w: f32) -> f32 {
        let th = self.ui.t;
        let lang = self.lang;
        let l = self.look();
        if self.ui.switch(&self.c, id("steady", 0), [x, y, w, 30.0], lang.reacts(), !l.steady) {
            self.set_look(|l| l.steady = !l.steady);
        }
        y += 40.0;
        if l.steady {
            return y + self.c.lines(lang.t("A barra fica sempre igual, mesmo com uma janela por cima.", "The taskbar always looks the same, even with a window against it."), 13.0, Some(th.dim), x, y, w);
        }
        let when = l.when.get(&crate::config::name_of(l.style)).copied().unwrap_or_default();
        for (s, name) in [(Scene::Window, lang.with_window()), (Scene::Panel, lang.with_panel())] {
            self.c.text(name, Font::Text, 13.5, th.ink, [x, y, w, 20.0], At::Left);
            let b = [x, y + 24.0, w, 34.0];
            let now = when.of(s);
            let text = now.map_or(lang.by_itself(), |s| lang.style(s));
            if self.ui.list(&self.c, id("when", name), b, text) {
                let mut items = vec![(lang.by_itself().to_string(), Act::When(s, None), now.is_none())];
                items.extend(Style::ALL.iter().filter(|o| l.style.becomes(**o)).map(|o| (lang.style(*o).to_string(), Act::When(s, Some(*o)), now == Some(*o))));
                self.pop(b, items);
            }
            y += 70.0;
        }
        y
    }
    fn icons(&mut self, x: f32, mut y: f32, w: f32) -> f32 {
        let lang = self.lang;
        let glass = self.config.dock.looks().glass;
        if self.ui.switch(&self.c, id("glass-icons", 0), [x, y, w, 30.0], lang.glass_icons(), glass) {
            self.change(None, |c, _, _| c.dock.glass = Some(!glass));
        }
        y += 34.0;
        let text = lang.t("Desenha de novo o ícone de cada programa: uma placa de vidro com a cor dele, a borda acesa e o desenho em relevo. Vale para a doca e para o Menu Iniciar da Soleira.", "Draws the icon of each program again: a plate of glass in its color, a bright edge and the figure raised. For the dock and for the Start menu of Soleira.");
        y += self.c.lines(text, 12.5, Some(self.ui.t.dim), x, y, w) + 14.0;
        for k in Art::ALL {
            let now = self.config.dock.looks.get(k.name()).cloned();
            self.c.text(lang.look_of(k), Font::Text, 13.5, self.ui.t.ink, [x, y, w, 20.0], At::Left);
            let b = [x, y + 24.0, w, 34.0];
            if self.ui.list(&self.c, id("icon", k.name()), b, lang.look(now.as_deref())) {
                let items = std::iter::once(None).chain(k.drawings().iter().map(|n| Some(*n))).map(|n| (lang.look(n).to_string(), Act::Icon(k, n), now.as_deref() == n)).collect();
                self.pop(b, items);
            }
            y += 70.0;
        }
        y
    }

    fn why(&self, c: &Clash) -> String {
        let t = |pt, en| self.lang.t(pt, en);
        match c {
            Clash::Windows => t("O Windows já usa essa combinação.", "Windows already uses that one.").into(),
            Clash::Typing => t("Junte pelo menos duas entre Ctrl, Alt e Shift, senão atrapalha a digitação.", "Use at least two of Ctrl, Alt and Shift, or it gets in the way of typing.").into(),
            Clash::Writes => t("Funciona, mas neste teclado essa combinação também escreve um caractere.", "It works, but on this keyboard that one also types a character.").into(),
            Clash::App(a) => format!("{} {a}.", t("Já é um atalho da", "It is already a shortcut of")),
            Clash::Ours(n) => {
                let name = if n == keys::NEXT { t("Próximo favorito", "Next favorite").into() } else { n.parse().map(|p| self.config.called(p, self.lang)).unwrap_or_default() };
                format!("{} {name}.", t("Você já usa essa em", "You already use it for"))
            }
            Clash::Taken => t("Outro programa aberto já usa essa combinação.", "Another open program already uses that one.").into(),
        }
    }
    fn shortcuts(&mut self, x: f32, mut y: f32, w: f32) -> f32 {
        let th = self.ui.t;
        let lang = self.lang;
        let t = |pt, en| lang.t(pt, en);
        // the next favorite, then every favorite and whatever else has a shortcut
        let mut names = vec![keys::NEXT.to_string()];
        names.extend(self.config.favorites.iter().cloned());
        names.extend(self.config.keys.keys().filter(|n| *n != keys::NEXT).cloned());
        names.extend(self.capture.clone());
        let mut seen = std::collections::HashSet::new();
        names.retain(|n| seen.insert(n.clone()));
        for n in names {
            let text = if n == keys::NEXT { t("Próximo favorito", "Next favorite").to_string() } else { n.parse().map(|p| self.config.called(p, lang)).unwrap_or_default() };
            let key = self.config.keys.get(&n).copied();
            let mine = self.capture.as_ref() == Some(&n);
            self.c.text(&text, Font::Text, 13.5, th.ink, [x, y, w - 160.0, 32.0], At::Left);
            let label = if mine { t("Aperte as teclas", "Press the keys").to_string() } else { key.map_or(t("Definir", "Set").to_string(), keys::name) };
            let b = [x + w - 152.0, y, 152.0, 32.0];
            if self.ui.button(&self.c, id("key", &n), b, &label, Kind::Plain, true) {
                if mine { self.deaf() } else { self.listen(n.clone()) }
            }
            if mine {
                self.c.line(b, 8.0, th.warm, 1.0, 1.5);
            }
            y += 38.0;
            let said = self.clash.as_ref().filter(|c| c.0 == n).map(|c| (format!("{}: {}", keys::name(c.1), self.why(&c.2)), c.2 != Clash::Writes));
            let said = said.or_else(|| self.refused.contains(&n).then(|| (self.why(&Clash::Taken), true)));
            if let Some((s, bad)) = said {
                y += self.c.lines(&s, 12.5, Some(if bad { th.bad } else { th.dim }), x, y, w) + 8.0;
            }
        }
        let help = if self.capture.is_some() {
            t("Esc desiste. Backspace tira o atalho.", "Esc gives up. Backspace removes the shortcut.")
        } else if self.config.favorites.is_empty() {
            t("Marque estilos com a estrela: eles aparecem aqui e no ícone perto do relógio.", "Star some styles: they show up here and in the icon near the clock.")
        } else {
            t("Um estilo pronto vai para o monitor onde está o mouse. Um estilo seu vale para todos.", "A ready-made style goes to the monitor the pointer is on. One of yours is for all of them.")
        };
        y + 4.0 + self.c.lines(help, 12.5, Some(th.dim), x, y + 4.0, w)
    }

    fn program(&mut self, x: f32, mut y: f32, w: f32) -> f32 {
        let th = self.ui.t;
        let lang = self.lang;
        let t = |pt, en| lang.t(pt, en);
        if self.ui.switch(&self.c, id("startup", 0), [x, y, w, 30.0], t("Abrir com o Windows", "Open with Windows"), self.startup) {
            self.out.push(Order::Startup(!self.startup));
        }
        y += 38.0;
        let on = self.config.on;
        if self.running && on {
            if self.ui.switch(&self.c, id("on", 0), [x, y, w, 30.0], t("Barra vestida", "Taskbar dressed"), true) {
                self.change(Some(t("Pausada", "Paused").into()), |c, _, _| c.on = false);
            }
            y += 38.0;
        }
        let start = self.config.start.clone();
        if self.ui.switch(&self.c, id("own start", 0), [x, y, w, 30.0], lang.own_start(), start.own) {
            self.change(None, |c, _, _| c.start.own = !start.own);
        }
        y += 34.0;
        if start.own {
            if self.ui.switch(&self.c, id("start key", 0), [x, y, w, 30.0], t("Abrir com a tecla Windows", "Open with the Windows key"), start.key) {
                self.change(None, |c, _, _| c.start.key = !start.key);
            }
            y += 34.0;
            if self.ui.switch(&self.c, id("start glass", 0), [x, y, w, 30.0], t("Iniciar de vidro líquido, nos estilos de vidro", "Liquid glass Start, on the glass styles"), start.glass) {
                self.change(None, |c, _, _| c.start.glass = !start.glass);
            }
            y += 34.0;
        }
        let text = if start.own { t("Os fixados foram copiados do Iniciar do Windows, que continua lá: desligue aqui para voltar a ele.", "The pins were copied from the Start of Windows, which is still there: turn this off to go back to it.") } else { t("A doca abre o Iniciar do Windows.", "The dock opens the Start of Windows.") };
        y += self.c.lines(text, 12.5, Some(th.dim), x, y, w) + 12.0;
        self.c.text(t("Idioma", "Language"), Font::Text, 13.5, th.ink, [x, y, w, 20.0], At::Left);
        let codes = ["auto", "pt", "en"];
        let at = codes.iter().position(|c| *c == self.config.lang).unwrap_or(0);
        if let Some(i) = self.ui.choice(&self.c, "lang", [x, y + 24.0, w, 32.0], &["Windows", "Português", "English"], at) {
            self.change(None, |c, _, _| c.lang = codes[i].into());
            self.lang = Lang::of(&self.config.lang);
        }
        y += 72.0;

        self.c.text(&format!("Soleira {}", env!("CARGO_PKG_VERSION")), Font::Strong, 13.5, th.ink, [x, y, w, 20.0], At::Left);
        y += 24.0;
        let news = self.news.clone();
        let (said, button) = match &news {
            Now::Quiet => (None, Some((t("Procurar atualização", "Look for an update"), 0))),
            Now::Looking => (Some(t("Procurando...", "Looking...").to_string()), None),
            Now::Latest => (Some(t("É a versão mais nova.", "This is the newest version.").to_string()), Some((t("Procurar de novo", "Look again"), 0))),
            Now::There(r) => (Some(format!("{} {}\n{}", t("Saiu a versão", "There is version"), r.version, r.news.iter().take(4).map(|l| format!("• {l}")).collect::<Vec<_>>().join("\n"))), Some((t("Baixar", "Download"), 1))),
            Now::Coming(_, k) => (Some(format!("{} {}%", t("Baixando:", "Downloading:"), (k * 100.0) as u32)), None),
            Now::Here(_) => (Some(t("Baixada e conferida. Na pasta, extraia o arquivo e rode o install.ps1 que vem dentro.", "Downloaded and checked. In the folder, extract the file and run the install.ps1 inside.").to_string()), Some((t("Mostrar na pasta", "Show in the folder"), 2))),
            Now::Trouble(e) => (Some(format!("{}.", e.text(lang))), Some((t("Tentar de novo", "Try again"), 0))),
        };
        if let Some(s) = said {
            y += self.c.lines(s.trim_end(), 13.0, Some(th.dim), x, y, w) + 8.0;
        }
        if let Some((text, what)) = button {
            let wide = self.ui.wide(&self.c, text);
            if self.ui.button(&self.c, id("update", 0), [x, y + 2.0, wide, 32.0], text, if what == 1 { Kind::Main } else { Kind::Plain }, true) {
                match news {
                    Now::There(r) => self.out.push(Order::Download(r)),
                    Now::Here(p) => self.out.push(Order::Show(p)),
                    _ => self.out.push(Order::LookForUpdate),
                }
            }
            if what == 1 {
                let page = t("Ver no GitHub", "See on GitHub");
                let pw = self.ui.wide(&self.c, page);
                if self.ui.button(&self.c, id("page", 0), [x + wide + 8.0, y + 2.0, pw, 32.0], page, Kind::Plain, true) {
                    self.out.push(Order::Page);
                }
            }
            y += 44.0;
        }
        let quiet = self.config.updates;
        if self.ui.switch(&self.c, id("quiet", 0), [x, y, w, 30.0], t("Procurar sozinha uma vez por dia", "Look by itself once a day"), quiet) {
            self.change(None, |c, _, _| c.updates = !quiet);
        }
        y += 42.0;
        self.c.text(t("Se a barra ficar estranha", "If the taskbar looks wrong"), Font::Strong, 13.5, th.ink, [x, y, w, 20.0], At::Left);
        y += 24.0;
        y + self.c.lines(t("Ctrl + Alt + Shift + B devolve a barra do Windows na hora. No Menu Iniciar, \"Devolver a barra do Windows\" faz o mesmo, até com a Soleira travada.", "Ctrl + Alt + Shift + B gives the Windows taskbar back at once. In the Start menu, \"Give the Windows taskbar back\" does the same, even if Soleira is stuck."), 13.0, Some(th.dim), x, y, w)
    }

    /// What was just done, and the way back.
    fn word(&mut self, left: f32, h: f32) {
        let th = self.ui.t;
        let now = Instant::now();
        self.note = self.note.take().filter(|n| now < n.2);
        self.undo = self.undo.take().filter(|u| now < u.until);
        let (text, bad, seconds) = match (&self.note, &self.undo) {
            (Some(n), _) => (n.0.clone(), n.1, None),
            (None, Some(Undo { text: Some(text), until, .. })) => (text.clone(), false, Some((*until - now).as_secs_f32().ceil() as u32)),
            _ => return,
        };
        let button = seconds.map(|s| format!("{} ({s})", self.lang.t("Desfazer", "Undo")));
        let bw = if button.is_some() { self.c.size("Desfazer (15)", Font::Strong, 13.0)[0].ceil() + 28.0 } else { 0.0 };
        let tw = self.c.size(&text, Font::Text, 13.5)[0].min(left - 100.0 - bw);
        let w = tw + 32.0 + if bw > 0.0 { bw + 12.0 } else { 0.0 };
        let b = [(left - w) / 2.0, h - 60.0, w, 44.0];
        // the same matter as the text, so that it is over everything
        self.c.fill([b[0], b[1] + 3.0, b[2], b[3]], 10.0, [0.0; 3], 0.25);
        self.c.fill(b, 10.0, if th.light { th.ink } else { mix(th.plate, th.ink, 0.10) }, 1.0);
        let ink = if th.light { [1.0; 3] } else { th.ink };
        self.c.text(&text, Font::Text, 13.5, if bad && !th.light { th.bad } else { ink }, [b[0] + 16.0, b[1], tw + 4.0, b[3]], At::Left);
        if let Some(text) = button
            && self.ui.button(&self.c, id("undo", 0), [b[0] + b[2] - bw - 7.0, b[1] + 7.0, bw, 30.0], &text, Kind::Main, true)
        {
            self.regret();
        }
    }

    fn popover(&mut self, size: [f32; 2]) {
        let Some(mut m) = self.menu.take() else { return };
        let th = self.ui.t;
        // the first frame only knows who opened it
        let row = 32.0;
        let h = m.items.len() as f32 * row + 10.0;
        let first = m.at[3] != h;
        if first {
            let w = m.items.iter().fold(m.at[2], |a, i| a.max(self.c.size(&i.0, Font::Text, 13.0)[0] + 52.0));
            let below = m.at[1] + m.at[3] + 4.0;
            let y = if below + h < size[1] - 8.0 { below } else { (m.at[1] - h - 4.0).max(8.0) };
            m.at = [m.at[0].min(size[0] - w - 10.0), y, w, h];
            self.ui.modal = Some(m.at);
            self.ui.focus = None;
            self.ui.moving = true;
        }
        let b = m.at;
        self.c.fill([b[0], b[1] + 4.0, b[2], b[3]], 10.0, [0.0; 3], if th.light { 0.16 } else { 0.4 });
        self.c.fill(b, 9.0, if th.light { th.panel } else { mix(th.panel, th.ink, 0.06) }, 1.0);
        self.c.line(b, 9.0, th.edge, 0.7, 1.0);
        self.ui.over = true;
        let mut chosen = None;
        for (i, (text, act, on)) in m.items.iter().enumerate() {
            let one = [b[0] + 5.0, b[1] + 5.0 + i as f32 * row, b[2] - 10.0, row];
            let t = if first { Touch::default() } else { self.ui.touch(id("menu", i), one) };
            if t.hot || t.focused {
                self.c.fill(one, 6.0, th.ink, 0.10);
            }
            if *on {
                self.c.text("\u{e73e}", Font::Icon, 12.0, th.warm, [one[0], one[1], 28.0, row], At::Middle);
            }
            let ink = if matches!(act, Act::Drop(_)) { th.bad } else { th.ink };
            self.c.text(text, Font::Text, 13.0, ink, [one[0] + 28.0, one[1], one[2] - 32.0, row], At::Left);
            if t.clicked {
                chosen = Some(act.clone());
            }
        }
        self.ui.over = false;
        match chosen {
            Some(a) => {
                (self.ui.modal, self.ui.focus) = (None, None);
                self.act(a);
            }
            None => self.menu = Some(m),
        }
    }

    /// Closing: nothing that was only being tried stays.
    pub fn leave(&mut self) {
        self.unpreview();
        self.deaf();
        if self.draft.take().is_some() && !self.fake {
            preview::end();
            self.out.push(Order::Reload);
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn a_color_survives_the_sliders() {
        for c in [[0.2, 0.4, 0.9], [0.9, 0.1, 0.1], [0.5, 0.5, 0.5], [0.0, 0.0, 0.0], [0.1, 0.8, 0.3], [1.0, 1.0, 1.0]] {
            let back = rgb(hsl(c));
            assert!((0..3).all(|i| (back[i] - c[i]).abs() < 0.002), "{c:?} {back:?}");
        }
    }
    #[test]
    fn text_can_be_read_on_every_ground() {
        use crate::style::contrast;
        for t in [NIGHT, DAY] {
            for ground in [t.base, t.stage, t.panel, t.plate] {
                assert!(contrast(t.ink, ground) >= 7.0 && contrast(t.dim, ground) >= 4.5, "{ground:?} {}", contrast(t.dim, ground));
            }
            assert!(contrast(t.on_warm, t.warm) >= 4.5 && contrast(t.warm, t.panel) >= 4.5 && contrast(t.bad, t.panel) >= 4.5);
            assert!(contrast(t.edge, t.panel) >= 3.0, "{}", contrast(t.edge, t.panel));
        }
    }
}

#[cfg(feature = "photo")]
impl View {
    pub fn part(&mut self, i: usize) {
        self.open = Some([Part::Color, Part::Scenes, Part::Keys, Part::Program, Part::Corner, Part::Shape, Part::Icons][i]);
    }
}
