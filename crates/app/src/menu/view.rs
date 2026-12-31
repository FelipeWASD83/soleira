//! What is drawn on the menu. One place to write, three pages under it and a quiet foot: whoever knows the name writes it, and
//! whoever does not looks.
use super::book::{FACE, Kept};
use super::find::{PAGES, rank};
use crate::window::canvas::*;
use crate::window::ui::*;
use crate::words::Lang;
use soleira_shell::programs::{Program, Recent, plain};
use std::collections::HashMap;
use std::time::SystemTime;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::core::Result;

pub const SIZE: [f32; 2] = [664.0, 640.0];
/// How wide an icon of the first page is. The pictures are made in this size.
pub const ICON: f32 = 44.0;
const EDGE: f32 = 24.0;
const TOP: f32 = 122.0;
const FOOT: f32 = 62.0;
const CELL: [f32; 2] = [102.0, 112.0];
/// The panel is as tall as what it shows, between this and [`SIZE`].
const LEAST: f32 = 400.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tab {
    Pins,
    All,
    Recent,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    Lock,
    Leave,
    Sleep,
    Restart,
    Off,
}
/// What the drawing asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Program { id: String, admin: bool },
    /// something the shell opens, with its words
    Open(String, String),
    /// the folder of a program
    Where(String),
    Dock(String),
    Power(Power),
    Recents,
    Close,
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Item {
    Program(String),
    Page(usize),
    Folder(usize),
    Recent(String),
    /// look for the words in the files
    Files,
}
struct Spot {
    item: Item,
    at: Box,
}
#[derive(Clone, Debug, PartialEq)]
enum Pop {
    Power,
    Of(Item, [f32; 2]),
}
struct Drag {
    id: String,
    /// where in the cell it was taken
    by: [f32; 2],
    from: [f32; 2],
    moving: bool,
}

pub struct View {
    pub c: Canvas,
    pub ui: Ui,
    pub lang: Lang,
    pub kept: Kept,
    pub programs: Vec<Program>,
    pub recents: Option<Vec<Recent>>,
    pub person: String,
    /// where the folders of the foot are
    pub folders: [Option<String>; 3],
    pub out: Vec<Do>,
    pictures: HashMap<String, (f32, ID2D1Bitmap1)>,
    side: f32,
    pub tab: Tab,
    pub text: String,
    all: bool,
    spots: Vec<Spot>,
    tall: f32,
    scroll: f32,
    /// what the keyboard is on
    on: Option<Item>,
    pop: Option<Pop>,
    /// turning off asks once more
    sure: Option<Power>,
    drag: Option<Drag>,
    mouse: Option<[f32; 2]>,
}

fn theme(light: bool) -> Theme {
    let (ink, dim) = if light { ([0.07; 3], [0.27; 3]) } else { ([1.0; 3], [0.86; 3]) };
    Theme { ink, dim, warm: ink, on_warm: if light { [1.0; 3] } else { [0.08; 3] }, light, ..if light { DAY } else { NIGHT } }
}

impl View {
    pub fn new(lang: Lang) -> Result<View> {
        Ok(View {
            c: Canvas::on_card(soleira_glass::gpu::Gpu::quiet(|g| Canvas::loose_chain(g, 64, 64).is_ok())?)?,
            ui: Ui::new(theme(false)),
            lang,
            kept: Kept::load(),
            programs: vec![],
            recents: None,
            person: String::new(),
            folders: soleira_shell::programs::folders().map(|f| f.map(|p| p.display().to_string())),
            out: vec![],
            pictures: HashMap::new(),
            side: ICON,
            tab: Tab::Pins,
            text: String::new(),
            all: false,
            spots: vec![],
            tall: 0.0,
            scroll: 0.0,
            on: None,
            pop: None,
            sure: None,
            drag: None,
            mouse: None,
        })
    }
    /// Another theme or another size: the pictures come again.
    pub fn dress(&mut self, light: bool, side: u32, calm: bool) {
        self.ui.t = theme(light);
        self.ui.calm = calm;
        if side as f32 != self.side {
            self.pictures.clear();
        }
        self.side = side as f32;
    }
    /// As it is each time it opens.
    pub fn fresh(&mut self) {
        let (t, calm) = (self.ui.t, self.ui.calm);
        self.ui = Ui::new(t);
        self.ui.calm = calm;
        (self.tab, self.text, self.all, self.scroll, self.on) = (Tab::Pins, String::new(), false, 0.0, None);
        (self.pop, self.sure, self.drag, self.mouse) = (None, None, None, None);
        self.recents = None;
    }
    pub fn picture(&mut self, of: String, side: u32, bits: &[u8]) {
        if bits.len() >= (side * side * 4) as usize
            && let Ok(b) = self.c.picture(side, side, bits)
        {
            self.pictures.insert(of, (side as f32, b));
        }
    }
    fn name_of(&self, id: &str) -> &str {
        self.programs.iter().find(|p| p.id == id).map_or("", |p| &p.name)
    }
    /// The pins that still exist, in their order.
    fn pins(&self) -> Vec<String> {
        self.kept.pins.iter().flatten().filter(|id| self.programs.iter().any(|p| p.id == **id)).cloned().collect()
    }
    fn pin(&mut self, id: &str, on: bool) {
        let pins = self.kept.pins.get_or_insert_default();
        pins.retain(|p| p != id);
        if on {
            pins.push(id.into());
        }
        self.kept.save();
    }

    /// How tall it wants to be.
    pub fn tall(&mut self) -> f32 {
        self.place(SIZE[0]);
        let empty = self.spots.is_empty();
        // room for the little menus too
        let least = if self.pop.is_some() { 470.0 } else { LEAST };
        if empty { least } else { (TOP + self.tall + FOOT).clamp(least, SIZE[1]) }
    }

    // -------------------------------------------------------------------------------------------- where things are

    fn found(&self) -> Vec<Item> {
        let w = &self.text;
        let used = |id: &str| std::cmp::Reverse(self.kept.uses.get(id).copied().unwrap_or(0));
        let mut all: Vec<_> = self.programs.iter().filter_map(|p| Some(((rank(w, &p.name)?, 0u8, used(&p.id), p.name.len()), Item::Program(p.id.clone())))).collect();
        all.extend(PAGES.iter().enumerate().filter_map(|(i, p)| Some(((p.rank(w, self.lang)?, 1, used(""), i), Item::Page(i)))));
        all.extend((0..3).filter(|i| self.folders[*i].is_some()).filter_map(|i| Some(((rank(w, self.folder(i))?, 2, used(""), i), Item::Folder(i)))));
        // the same thing by two doors is one thing
        let names: Vec<String> = self.programs.iter().map(|p| plain(&p.name)).collect();
        all.retain(|a| !matches!(&a.1, Item::Page(i) if names.contains(&plain(PAGES[*i].name(self.lang)))));
        all.sort_by_key(|a| a.0);
        all.into_iter().map(|a| a.1).take(7).chain([Item::Files]).collect()
    }
    fn folder(&self, i: usize) -> &'static str {
        [self.lang.t("Documentos", "Documents"), "Downloads", self.lang.t("Imagens", "Pictures")][i]
    }
    fn letter(name: &str) -> char {
        plain(name).chars().next().filter(|c| c.is_alphabetic()).map_or('#', |c| c.to_ascii_uppercase())
    }
    /// Puts everything in its place, from the top of the page down.
    fn place(&mut self, w: f32) -> Vec<(char, f32)> {
        let mut heads = vec![];
        let inside = w - 2.0 * EDGE;
        let mut spots = vec![];
        let mut y = 4.0;
        if !self.text.trim().is_empty() {
            for (i, item) in self.found().into_iter().enumerate() {
                let h = if i == 0 { 62.0 } else { 46.0 };
                spots.push(Spot { item, at: [EDGE - 10.0, y, inside + 20.0, h] });
                y += h + 2.0;
            }
        } else {
            match self.tab {
                Tab::Pins => {
                    let n = (inside / CELL[0]).floor().max(1.0);
                    let step = inside / n;
                    for (i, id) in self.pins().into_iter().enumerate() {
                        let (col, row) = ((i as f32) % n, (i as f32 / n).floor());
                        spots.push(Spot { item: Item::Program(id), at: [EDGE + col * step, y + row * CELL[1], step, CELL[1]] });
                    }
                    y += (spots.len() as f32 / n).ceil() * CELL[1];
                }
                Tab::All => {
                    let mut last = ' ';
                    let half = (inside - 30.0) / 2.0;
                    let mut right = false;
                    for p in &self.programs {
                        let l = View::letter(&p.name);
                        if l != last {
                            y += if right { 40.0 } else { 0.0 } + if last == ' ' { 0.0 } else { 12.0 };
                            heads.push((l, y));
                            (last, right) = (l, false);
                            y += 28.0;
                        }
                        spots.push(Spot { item: Item::Program(p.id.clone()), at: [EDGE - 8.0 + if right { half + 4.0 } else { 0.0 }, y, half, 40.0] });
                        y += if right { 40.0 } else { 0.0 };
                        right = !right;
                    }
                    y += if right { 40.0 } else { 0.0 };
                }
                Tab::Recent => {
                    for r in self.recents.iter().flatten() {
                        spots.push(Spot { item: Item::Recent(r.path.clone()), at: [EDGE - 10.0, y, inside + 20.0, 50.0] });
                        y += 52.0;
                    }
                }
            }
        }
        self.tall = y + 14.0;
        self.spots = spots;
        heads
    }
    fn go(&mut self, key: VIRTUAL_KEY, body: f32) {
        let now = self.on.as_ref().and_then(|o| self.spots.iter().position(|s| s.item == *o));
        let Some(i) = now else {
            self.on = self.spots.first().map(|s| s.item.clone());
            return self.show(body);
        };
        let a = self.spots[i].at;
        let to = match key {
            VK_LEFT => i.checked_sub(1),
            VK_RIGHT => Some(i + 1).filter(|n| *n < self.spots.len()),
            _ => {
                let down = key == VK_DOWN;
                let far = |b: &Box| if down { b[1] - a[1] } else { a[1] - b[1] };
                let ahead = self.spots.iter().enumerate().filter(|(_, s)| far(&s.at) > 1.0);
                ahead.min_by(|(_, x), (_, y)| (far(&x.at) + (x.at[0] - a[0]).abs() * 0.01).total_cmp(&(far(&y.at) + (y.at[0] - a[0]).abs() * 0.01))).map(|x| x.0)
            }
        };
        if let Some(n) = to {
            self.on = Some(self.spots[n].item.clone());
        }
        self.show(body);
    }
    /// What the keyboard is on stays in sight.
    fn show(&mut self, body: f32) {
        if let Some(s) = self.on.as_ref().and_then(|o| self.spots.iter().find(|s| s.item == *o)) {
            self.scroll = self.scroll.min(s.at[1] - 34.0).max(s.at[1] + s.at[3] + 14.0 - body);
        }
    }
    fn open(&mut self, item: &Item, admin: bool) {
        let what = match item {
            Item::Program(id) => {
                self.kept.used(id);
                Do::Program { id: id.clone(), admin }
            }
            Item::Page(i) => Do::Open(PAGES[*i].uri.into(), String::new()),
            Item::Folder(i) => Do::Open(self.folders[*i].clone().unwrap_or_default(), String::new()),
            Item::Recent(p) => Do::Open(p.clone(), String::new()),
            Item::Files => {
                let words: String = self.text.trim().bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
                Do::Open(format!("search-ms:query={words}"), String::new())
            }
        };
        self.out.push(what);
    }

    // -------------------------------------------------------------------------------------------- the keyboard

    fn type_in(&mut self, body: f32) {
        if self.pop.is_some() {
            if self.ui.key(VK_ESCAPE) {
                (self.pop, self.sure) = (None, None);
            }
            return;
        }
        let before = self.text.clone();
        let tabbed = self.ui.ring && self.ui.focus.is_some();
        for (k, mods) in self.ui.i.keys.clone() {
            let ctrl = mods & crate::keys::CTRL != 0;
            match k {
                VK_BACK if self.all => self.text.clear(),
                VK_BACK if ctrl => {
                    let cut = self.text.trim_end().rfind(' ').map_or(0, |i| i + 1);
                    self.text.truncate(cut);
                }
                VK_BACK => {
                    self.text.pop();
                }
                VK_DELETE if self.all => self.text.clear(),
                VK_A if ctrl => {
                    self.all = !self.text.is_empty();
                    continue;
                }
                VK_ESCAPE if self.text.is_empty() => self.out.push(Do::Close),
                VK_ESCAPE => self.text.clear(),
                VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT => {
                    self.ui.focus = None;
                    self.go(k, body);
                }
                VK_RETURN if !tabbed => {
                    if let Some(o) = self.on.clone() {
                        self.open(&o, ctrl && mods & crate::keys::SHIFT != 0);
                    }
                }
                // the key of the menu of a thing
                VK_APPS => {
                    if let Some(s) = self.on.as_ref().and_then(|o| self.spots.iter().find(|s| s.item == *o)) {
                        self.pop = Some(Pop::Of(s.item.clone(), [s.at[0] + 40.0, TOP + s.at[1] - self.scroll + 40.0]));
                    }
                }
                _ => continue,
            }
            self.all = false;
        }
        let new: String = self.ui.i.text.chars().filter(|c| !c.is_control() && !(tabbed && *c == ' ')).collect();
        if !new.is_empty() {
            if std::mem::take(&mut self.all) {
                self.text.clear();
            }
            self.text.push_str(&new);
            self.text = self.text.trim_start().chars().take(80).collect();
        }
        if self.text != before {
            self.scroll = 0.0;
            self.on = None;
        }
    }

    // --------------------------------------------------------------------------------------------- the drawing

    /// `down`: how far from the top of the picture it begins.
    pub fn frame(&mut self, target: &ID2D1Bitmap1, k: f32, size: [f32; 2], down: f32, dt: f32) -> Result<()> {
        let c = self.c.clone();
        c.on(target, k, |c| {
            unsafe { c.c.SetTransform(&Matrix3x2::translation(0.0, down)) };
            self.ui.begin(dt);
            self.ui.modal = self.pop.as_ref().map(|_| [0.0; 4]);
            self.paint(size);
            self.ui.end();
            Ok(())
        })
    }
    fn paint(&mut self, [w, h]: [f32; 2]) {
        let body = h - TOP - FOOT;
        self.place(w);
        self.type_in(body);
        // what was written changes what is there
        let heads = self.place(w);
        if !self.text.trim().is_empty() && !self.on.as_ref().is_some_and(|o| self.spots.iter().any(|s| s.item == *o)) {
            self.on = self.spots.first().map(|s| s.item.clone());
        }
        self.search(w);
        self.tabs(w);
        if self.pop.is_none() {
            self.scroll -= self.ui.i.wheel * 96.0;
        }
        self.scroll = self.scroll.clamp(0.0, (self.tall - body).max(0.0));
        let at = self.ui.ease(id("scroll", (self.tab, self.text.is_empty())), self.scroll);
        self.body(w, body, at, &heads);
        self.foot(w, h);
        self.popup(w, h);
        self.mouse = self.ui.i.at;
    }

    fn search(&mut self, w: f32) {
        let (c, th) = (&self.c, self.ui.t);
        let b = [EDGE - 8.0, 18.0, w - 2.0 * EDGE + 16.0, 46.0];
        c.fill(b, 15.0, th.ink, if th.light { 0.07 } else { 0.055 });
        c.text("\u{e721}", Font::Icon, 16.0, th.dim, [b[0] + 14.0, b[1], 20.0, b[3]], At::Middle);
        let t = [b[0] + 46.0, b[1], b[2] - 60.0, b[3]];
        if self.text.is_empty() {
            c.text(self.lang.t("Escreva o que quer abrir", "Write what you want to open"), Font::Text, 16.0, th.dim, [t[0] + 3.0, t[1], t[2], t[3]], At::Left);
            c.fill([t[0], b[1] + 13.0, 1.5, 20.0], 0.0, th.ink, 0.9);
            return;
        }
        let wide = c.size(&self.text, Font::Text, 16.0)[0];
        let shift = (wide - t[2] + 4.0).max(0.0);
        c.cut(t);
        if self.all {
            c.fill([t[0], b[1] + 11.0, wide, 24.0], 4.0, th.ink, 0.22);
        }
        c.text(&self.text, Font::Text, 16.0, th.ink, [t[0] - shift, t[1], wide + 60.0, t[3]], At::Left);
        c.fill([t[0] + wide - shift + 1.0, b[1] + 13.0, 1.5, 20.0], 0.0, th.ink, if self.all { 0.0 } else { 0.9 });
        c.uncut();
    }

    fn tabs(&mut self, w: f32) {
        let th = self.ui.t;
        if !self.text.trim().is_empty() {
            self.c.text(self.lang.t("Resultados", "Results"), Font::Title, 15.0, th.ink, [EDGE, 78.0, 300.0, 30.0], At::Left);
            let hint = self.lang.t("Enter abre", "Enter opens");
            self.c.text(hint, Font::Text, 12.0, th.dim, [w - EDGE - 200.0, 78.0, 200.0, 30.0], At::Right);
            return;
        }
        let mut x = EDGE;
        for (tab, name) in [(Tab::Pins, self.lang.t("Fixados", "Pinned")), (Tab::All, self.lang.t("Todos", "All")), (Tab::Recent, self.lang.t("Recentes", "Recent"))] {
            let wide = self.c.size(name, Font::Title, 15.0)[0].ceil();
            let b = [x - 9.0, 78.0, wide + 18.0, 30.0];
            let t = self.ui.touch(id("tab", tab), b);
            let near = self.ui.ease(id("tab near", tab), (t.hot && self.tab != tab) as u8 as f32);
            let on = self.ui.ease(id("tab on", tab), (self.tab == tab) as u8 as f32);
            self.c.fill(b, 9.0, th.ink, 0.07 * near);
            self.c.text(name, Font::Title, 15.0, mix(th.dim, th.ink, on.max(near)), [x, 78.0, wide + 4.0, 30.0], At::Left);
            self.c.fill([x, 106.0, wide * on, 2.0], 1.0, th.ink, on);
            if t.focused {
                self.c.line(grow(b, 1.0), 10.0, th.ink, 1.0, 2.0);
            }
            if t.clicked && self.tab != tab {
                (self.tab, self.scroll, self.on) = (tab, 0.0, None);
                self.ui.moving = true;
                if tab == Tab::Recent && self.recents.is_none() {
                    self.out.push(Do::Recents);
                }
            }
            x += wide + 26.0;
        }
    }

    fn icon(&self, of: &str, b: Box, a: f32) {
        match self.pictures.get(of) {
            Some((side, p)) => {
                // the picture has room around it for its shadow
                let e = b[2] * (side / self.side - 1.0) / 2.0;
                self.c.image(p, grow(b, e), a);
            }
            None => self.c.fill(b, b[2] * 0.24, self.ui.t.ink, 0.08 * a),
        }
    }
    fn words(&self, item: &Item) -> (String, String) {
        let l = self.lang;
        match item {
            Item::Program(p) => (self.name_of(p).into(), l.t("Programa", "Program").into()),
            Item::Page(i) => (PAGES[*i].name(l).into(), l.t("Configurações do Windows", "Windows settings").into()),
            Item::Folder(i) => (self.folder(*i).into(), l.t("Pasta", "Folder").into()),
            Item::Files => (format!("{} \u{201c}{}\u{201d}", l.t("Procurar nos arquivos por", "Look in the files for"), self.text.trim()), String::new()),
            Item::Recent(p) => {
                let r = self.recents.iter().flatten().find(|r| r.path == *p);
                let folder = std::path::Path::new(p).parent().and_then(|f| f.file_name()).map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                let when = r.map(|r| ago(l, SystemTime::now().duration_since(r.when).unwrap_or_default().as_secs())).unwrap_or_default();
                (r.map(|r| r.name.clone()).unwrap_or_default(), format!("{folder}  ·  {when}"))
            }
        }
    }
    fn mark(&self, item: &Item, b: Box, a: f32) {
        let glyph = match item {
            Item::Program(p) | Item::Recent(p) => return self.icon(p, b, a),
            Item::Page(i) => PAGES[*i].glyph,
            Item::Folder(_) => "\u{e8b7}",
            Item::Files => "\u{e721}",
        };
        self.c.fill(b, b[2] * 0.26, self.ui.t.ink, 0.11 * a);
        self.c.write_in(glyph, Font::Icon, b[2] * 0.52, self.ui.t.ink, a, b, At::Middle);
    }

    fn body(&mut self, w: f32, body: f32, at: f32, heads: &[(char, f32)]) {
        let th = self.ui.t;
        let area = [0.0, TOP, w, body];
        let c = self.c.clone();
        self.ui.clip(&c, area);
        let seek = !self.text.trim().is_empty();
        let grid = !seek && self.tab == Tab::Pins;
        // what is leaving through an end fades, and nothing is cut in the middle
        let fade = |y: f32, h: f32| (((y - TOP + h * 0.5) / (h * 0.5)).min((TOP + body - y - h * 0.5) / (h * 0.5))).clamp(0.0, 1.0);
        for (l, y) in heads {
            let y = TOP + y - at;
            if y > TOP - 30.0 && y < TOP + body {
                self.c.write_in(&l.to_string(), Font::Title, 14.0, th.dim, fade(y, 26.0), [EDGE, y, 30.0, 26.0], At::Left);
            }
        }
        let moved = self.mouse != self.ui.i.at;
        for i in 0..self.spots.len() {
            let (item, mut b) = (self.spots[i].item.clone(), self.spots[i].at);
            let held = self.drag.as_ref().is_some_and(|d| d.moving && matches!(&item, Item::Program(p) if *p == d.id));
            if grid {
                // a pin that gives its place to another walks to the new one
                (b[0], b[1]) = (self.ui.ease(id("pin x", &item), b[0]), self.ui.ease(id("pin y", &item), b[1]));
            }
            b[1] += TOP - at;
            if b[1] + b[3] < TOP - 4.0 || b[1] > TOP + body + 4.0 {
                continue;
            }
            let t = self.ui.touch(id("item", &item), b);
            if t.hot && moved && self.drag.is_none() {
                // one light only: the mouse and the keyboard share it
                self.on = Some(item.clone());
            }
            let near = self.ui.ease(id("item near", &item), (self.on.as_ref() == Some(&item) || t.hot) as u8 as f32);
            let a = fade(b[1], b[3]);
            if !held {
                let plate = if grid { [b[0] + 2.0, b[1] + 1.0, b[2] - 4.0, b[3] - 3.0] } else { b };
                self.c.fill(plate, if grid { 16.0 } else { 12.0 }, th.ink, (if th.light { 0.08 } else { 0.11 } * near + 0.05 * t.held as u8 as f32) * a);
                self.one(&item, b, a, if t.held { 0.95 } else { 1.0 }, grid, seek);
                if t.focused {
                    self.c.line(plate, 12.0, th.ink, a, 2.0);
                }
            }
            if grid && t.hot && self.ui.i.pressed && let (Item::Program(p), Some(m)) = (&item, self.ui.i.at) {
                self.drag = Some(Drag { id: p.clone(), by: [m[0] - b[0], m[1] - b[1]], from: m, moving: false });
            }
            if t.clicked && !self.drag.as_ref().is_some_and(|d| d.moving) {
                self.open(&item, false);
            }
            if t.right && matches!(item, Item::Program(_) | Item::Recent(_)) {
                self.pop = Some(Pop::Of(item.clone(), self.ui.i.at.unwrap_or([b[0], b[1]])));
            }
        }
        if grid {
            self.carry(at);
        }
        self.ui.unclip(&c);
        if self.spots.is_empty() {
            let l = self.lang;
            let said = match self.tab {
                Tab::Pins if self.programs.is_empty() || self.kept.pins.is_none() => l.t("Trazendo os seus programas...", "Bringing your programs..."),
                Tab::Pins => l.t("Nada fixado ainda. Em Todos, clique com o botão direito num programa para trazer ele para cá.", "Nothing pinned yet. In All, right-click a program to bring it here."),
                Tab::All => l.t("Lendo os programas...", "Reading the programs..."),
                Tab::Recent if self.recents.is_none() => l.t("Olhando...", "Looking..."),
                Tab::Recent => l.t("Nenhum arquivo recente, ou o Windows está configurado para não lembrar deles.", "No recent file, or Windows is set not to remember them."),
            };
            self.c.lines(said, 14.0, Some(th.dim), EDGE, TOP + 14.0, w * 0.6);
        }
        if !heads.is_empty() {
            self.rail(w, body, at, heads);
        } else if self.tall > body {
            let h = (body * body / self.tall).max(36.0);
            self.c.fill([w - 9.0, TOP + (body - h) * at / (self.tall - body), 3.0, h], 1.5, th.ink, 0.22);
        }
    }
    fn one(&self, item: &Item, b: Box, a: f32, press: f32, grid: bool, seek: bool) {
        let th = self.ui.t;
        let (name, more) = self.words(item);
        if grid {
            let s = ICON * press;
            self.mark(item, [b[0] + (b[2] - s) / 2.0, b[1] + 14.0 + (ICON - s) / 2.0, s, s], a);
            self.c.two_lines(&name, 12.0, th.ink, a, [b[0] + 6.0, b[1] + 66.0, b[2] - 12.0, 34.0]);
            return;
        }
        let tall = b[3] > 60.0;
        let s = if tall { 38.0 } else if b[3] >= 46.0 { 28.0 } else { 24.0 } * press;
        let x = b[0] + 10.0;
        self.mark(item, [x, b[1] + (b[3] - s) / 2.0, s, s], a);
        let (x, wide) = (x + s + 13.0, b[2] - s - 36.0);
        if self.tab == Tab::Recent && !seek || tall && !more.is_empty() {
            let mid = b[1] + b[3] / 2.0;
            self.c.write_in(&name, if tall { Font::Strong } else { Font::Text }, if tall { 15.5 } else { 13.5 }, th.ink, a, [x, mid - 20.0, wide, 22.0], At::Left);
            self.c.write_in(&more, Font::Text, 12.0, th.dim, a, [x, mid + 1.0, wide, 17.0], At::Left);
        } else {
            let side = if seek && !more.is_empty() { self.c.size(&more, Font::Text, 12.0)[0] + 12.0 } else { 0.0 };
            self.c.write_in(&name, Font::Text, 13.5, th.ink, a, [x, b[1], wide - side, b[3]], At::Left);
            if side > 0.0 {
                self.c.write_in(&more, Font::Text, 12.0, th.dim, a, [x + wide - side, b[1], side, b[3]], At::Right);
            }
        }
    }
    /// A pin in the hand: the others open room for it, and it stays where it is let go.
    fn carry(&mut self, at: f32) {
        let Some(d) = &mut self.drag else { return };
        let done = !self.ui.i.down;
        if let Some(m) = self.ui.i.at {
            d.moving |= ((m[0] - d.from[0]).powi(2) + (m[1] - d.from[1]).powi(2)).sqrt() > 7.0;
            if d.moving {
                let (moving, by) = (d.id.clone(), d.by);
                let item = Item::Program(moving.clone());
                let over = self.spots.iter().filter(|s| has([s.at[0], s.at[1] + TOP - at, s.at[2], s.at[3]], m)).find_map(|s| if let Item::Program(p) = &s.item { Some(p.clone()) } else { None });
                if let Some(o) = over.filter(|o| *o != moving) {
                    let pins = self.kept.pins.get_or_insert_default();
                    if let (Some(from), Some(to)) = (pins.iter().position(|p| *p == moving), pins.iter().position(|p| *p == o)) {
                        let p = pins.remove(from);
                        pins.insert(to, p);
                    }
                }
                let size = self.spots.first().map_or(CELL, |s| [s.at[2], s.at[3]]);
                self.one(&item, [m[0] - by[0], m[1] - by[1], size[0], size[1]], 1.0, 1.1, true, false);
                self.ui.moving = true;
            }
        }
        if done && self.drag.take().is_some_and(|d| d.moving) {
            self.kept.save();
        }
    }
    /// The letters on the right: one press goes to the programs that begin with it.
    fn rail(&mut self, w: f32, body: f32, at: f32, heads: &[(char, f32)]) {
        let th = self.ui.t;
        let step = (body / heads.len() as f32).min(17.0);
        let y0 = TOP + (body - step * heads.len() as f32) / 2.0;
        let here = heads.iter().rposition(|h| h.1 <= at + 30.0).unwrap_or(0);
        let b = [w - 34.0, y0, 28.0, step * heads.len() as f32];
        let t = self.ui.touch(id("rail", 0), b);
        let under = self.ui.i.at.filter(|_| t.hot || t.held).map(|m| (((m[1] - y0) / step).max(0.0) as usize).min(heads.len() - 1));
        if t.held && let Some(i) = under {
            self.scroll = (heads[i].1 - 2.0).clamp(0.0, (self.tall - body).max(0.0));
            self.ui.moving = true;
        }
        for (i, (l, _)) in heads.iter().enumerate() {
            let on = under == Some(i) || under.is_none() && i == here;
            self.c.text(&l.to_string(), if on { Font::Strong } else { Font::Text }, if on { 12.5 } else { 11.0 }, if on { th.ink } else { th.dim }, [b[0], y0 + i as f32 * step, b[2], step], At::Middle);
        }
    }

    fn foot(&mut self, w: f32, h: f32) {
        let (th, l) = (self.ui.t, self.lang);
        let y = h - FOOT;
        self.c.fill([EDGE - 8.0, y, w - 2.0 * EDGE + 16.0, 1.0], 0.0, th.ink, 0.10);
        let (cy, name) = (y + FOOT / 2.0, self.person.clone());
        let wide = self.c.size(&name, Font::Text, 13.5)[0].min(220.0);
        let b = [EDGE - 8.0, cy - 21.0, wide + 62.0, 42.0];
        let t = self.ui.touch(id("person", 0), b);
        let near = self.ui.ease(id("person", 0), t.hot as u8 as f32);
        self.c.fill(b, 13.0, th.ink, 0.09 * near + 0.05 * t.held as u8 as f32);
        let face = [b[0] + 8.0, cy - 15.0, 30.0, 30.0];
        match self.pictures.get(FACE) {
            Some((_, p)) => {
                if self.c.inside(face, 15.0).is_ok() {
                    self.c.image(p, face, 1.0);
                    self.c.free();
                }
            }
            None => {
                self.c.fill(face, 15.0, th.ink, 0.16);
                let first: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
                self.c.text(&first, Font::Strong, 14.0, th.ink, face, At::Middle);
            }
        }
        self.c.text(&name, Font::Text, 13.5, th.ink, [b[0] + 48.0, b[1], wide + 4.0, b[3]], At::Left);
        if t.focused {
            self.c.line(b, 13.0, th.ink, 1.0, 2.0);
        }
        if t.clicked {
            self.out.push(Do::Open("ms-settings:yourinfo".into(), String::new()));
        }

        let all = [("\u{e8a5}", self.folder(0)), ("\u{e896}", self.folder(1)), ("\u{eb9f}", self.folder(2)), ("\u{e713}", l.t("Configurações", "Settings")), ("\u{e7e8}", l.t("Desligar e outras", "Power"))];
        let x0 = w - EDGE + 8.0 - all.len() as f32 * 42.0;
        let mut said = None;
        for (i, (glyph, name)) in all.into_iter().enumerate() {
            let b = [x0 + i as f32 * 42.0, cy - 20.0, 40.0, 40.0];
            let t = self.ui.touch(id("foot", i), b);
            let near = self.ui.ease(id("foot", i), t.hot as u8 as f32);
            self.c.fill(b, 12.0, th.ink, 0.10 * near + 0.06 * t.held as u8 as f32);
            self.c.text(glyph, Font::Icon, 16.0, th.ink, b, At::Middle);
            if t.focused {
                self.c.line(b, 12.0, th.ink, 1.0, 2.0);
            }
            if t.hot || t.focused {
                said = Some(name);
            }
            if t.clicked {
                match i {
                    3 => self.out.push(Do::Open("ms-settings:".into(), String::new())),
                    4 => self.pop = Some(Pop::Power),
                    i => self.out.extend(self.folders[i].clone().map(|f| Do::Open(f, String::new()))),
                }
            }
        }
        if let Some(s) = said {
            self.c.text(s, Font::Text, 12.5, th.dim, [x0 - 190.0, cy - 20.0, 180.0, 40.0], At::Right);
        }
    }

    // -------------------------------------------------------------------------------------- the little menus

    fn popup(&mut self, w: f32, h: f32) {
        let Some(pop) = self.pop.clone() else { return };
        let l = self.lang;
        let t = |pt, en| l.t(pt, en);
        enum Pick {
            Power(Power),
            Open(bool),
            Pin(bool),
            Dock,
            Where,
            Remove,
        }
        let ask = |p: Power, name: &'static str, sure: &'static str| (if self.sure == Some(p) { sure } else { name }, Pick::Power(p));
        let rows: Vec<(&str, Pick)> = match &pop {
            Pop::Power => vec![
                (t("Bloquear", "Lock"), Pick::Power(Power::Lock)),
                (t("Suspender", "Sleep"), Pick::Power(Power::Sleep)),
                ask(Power::Leave, t("Sair da conta", "Sign out"), t("Sair mesmo?", "Sign out now?")),
                ask(Power::Restart, t("Reiniciar", "Restart"), t("Reiniciar mesmo?", "Restart now?")),
                ask(Power::Off, t("Desligar", "Shut down"), t("Desligar mesmo?", "Shut down now?")),
            ],
            Pop::Of(Item::Program(id), _) => {
                let pinned = self.kept.pins.iter().flatten().any(|p| p == id);
                let mut r = vec![(t("Abrir", "Open"), Pick::Open(false)), (if pinned { t("Desafixar daqui", "Unpin from here") } else { t("Fixar aqui", "Pin here") }, Pick::Pin(!pinned)), (t("Pôr na doca", "Put on the dock"), Pick::Dock)];
                // what comes from the store has no file to show
                if !id.contains('!') {
                    r.extend([(t("Abrir como administrador", "Run as administrator"), Pick::Open(true)), (t("Mostrar na pasta", "Show in its folder"), Pick::Where)]);
                }
                r.push((t("Desinstalar...", "Uninstall..."), Pick::Remove));
                r
            }
            Pop::Of(..) => vec![(t("Abrir", "Open"), Pick::Open(false)), (t("Mostrar na pasta", "Show in its folder"), Pick::Where)],
        };
        let th = self.ui.t;
        let size = [rows.iter().map(|r| self.c.size(r.0, Font::Text, 13.5)[0]).fold(130.0, f32::max) + 34.0, rows.len() as f32 * 36.0 + 12.0];
        let at = match &pop {
            Pop::Power => [w - EDGE + 8.0 - size[0], h - FOOT - size[1] - 2.0],
            Pop::Of(_, p) => [p[0].min(w - size[0] - 12.0), p[1].min(h - size[1] - 12.0)],
        };
        let b = [at[0], at[1], size[0], size[1]];
        for i in 1..9 {
            let e = i as f32 * 1.8;
            self.c.fill([b[0] - e, b[1] - e + 5.0, b[2] + 2.0 * e, b[3] + 2.0 * e], 15.0 + e, [0.0; 3], 0.030);
        }
        self.c.fill(b, 15.0, if th.light { [0.975; 3] } else { [0.135, 0.14, 0.155] }, 0.985);
        self.c.line(b, 15.0, th.ink, 0.12, 1.0);
        self.ui.modal = Some(b);
        self.ui.over = true;
        let mut picked = None;
        for (i, (name, _)) in rows.iter().enumerate() {
            let r = [b[0] + 6.0, b[1] + 6.0 + i as f32 * 36.0, b[2] - 12.0, 36.0];
            let t = self.ui.touch(id("row", (i, matches!(pop, Pop::Power))), r);
            let near = self.ui.ease(id("row near", i), (t.hot || t.focused) as u8 as f32);
            self.c.fill(r, 10.0, th.ink, 0.11 * near);
            self.c.text(name, Font::Text, 13.5, th.ink, [r[0] + 11.0, r[1], r[2] - 16.0, r[3]], At::Left);
            if t.clicked {
                picked = Some(i);
            }
        }
        self.ui.over = false;
        let out = self.ui.i.pressed || self.ui.i.right;
        if out && self.ui.i.at.is_some_and(|p| !has(b, p)) {
            (self.pop, self.sure) = (None, None);
            self.ui.moving = true;
            return;
        }
        let Some(i) = picked else { return };
        self.ui.moving = true;
        match (&pop, &rows[i].1) {
            (_, Pick::Power(p)) if matches!(p, Power::Lock | Power::Sleep) || self.sure == Some(*p) => self.out.push(Do::Power(*p)),
            (_, Pick::Power(p)) => {
                self.sure = Some(*p);
                return;
            }
            (Pop::Of(item, _), Pick::Open(admin)) => {
                let (item, admin) = (item.clone(), *admin);
                self.open(&item, admin);
            }
            (Pop::Of(Item::Program(id), _), Pick::Pin(on)) => {
                let (id, on) = (id.clone(), *on);
                self.pin(&id, on);
            }
            (Pop::Of(Item::Program(id), _), Pick::Dock) => self.out.push(Do::Dock(id.clone())),
            (Pop::Of(Item::Program(id), _), Pick::Where) => self.out.push(Do::Where(id.clone())),
            (Pop::Of(Item::Recent(p), _), Pick::Where) => self.out.push(Do::Open("explorer.exe".into(), format!("/select,\"{p}\""))),
            (_, Pick::Remove) => self.out.push(Do::Open("ms-settings:appsfeatures".into(), String::new())),
            _ => {}
        }
        (self.pop, self.sure) = (None, None);
    }
}

fn ago(l: Lang, seconds: u64) -> String {
    let say = |n: u64, pt: [&str; 2], en: [&str; 2]| {
        let many = (n != 1) as usize;
        if l == Lang::Pt { format!("há {n} {}", pt[many]) } else { format!("{n} {} ago", en[many]) }
    };
    match seconds {
        0..90 => l.t("agora há pouco", "just now").into(),
        90..3600 => say(seconds / 60, ["minuto", "minutos"], ["minute", "minutes"]),
        3600..86_400 => say(seconds / 3600, ["hora", "horas"], ["hour", "hours"]),
        _ => say(seconds / 86_400, ["dia", "dias"], ["day", "days"]),
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn time_is_said_as_people_say_it() {
        assert_eq!(ago(Lang::Pt, 5), "agora há pouco");
        assert_eq!(ago(Lang::Pt, 3700), "há 1 hora");
        assert_eq!(ago(Lang::En, 200), "3 minutes ago");
        assert_eq!(ago(Lang::En, 90_000), "1 day ago");
    }
}
