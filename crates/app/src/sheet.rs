//! What opens over the dock: the name of a program, its windows alive and small, and the menus. It is one single thing that
//! changes its shape and slides from one icon to the next, instead of many that come and go.
use crate::census::Found;
use crate::dock::What;
use crate::dress::Dress;
use crate::hand::Hand;
use crate::ink::{Ink, Tile, paint_of};
use crate::pane::{Pane, Picture};
use crate::style::{Adjust, Around, Levels, MOST, Room, Style, plan};
use crate::words::Lang;
use soleira_glass::spring::Spring;
use soleira_shell::art::{EXPLORER, Kind};
use soleira_shell::bars::Side;
use soleira_shell::jump::{Entry, Jump};
use windows::Foundation::Numerics::{Vector2, Vector3};
use windows::UI::Composition::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, Result};

/// How far it may grow away from the dock, and past its ends.
const DEEP: f32 = 620.0;
const BESIDE: f32 = 420.0;
/// room for the shadow
const HALO: f32 = 34.0;
const ROW: f32 = 31.0;
const TITLE: f32 = 27.0;
const SMALL: [f32; 2] = [216.0, 128.0];

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Leave,
    Window(isize),
    Close(isize),
    CloseAll(String),
    Open(Entry),
    New(String),
    Program(String),
    Pin(String, bool),
    OpenTrash,
    EmptyTrash,
    /// what may take the place of an icon of Windows, and the choice
    Looks(Kind),
    Look(Kind, Option<&'static str>),
    Hide(bool),
    Over(bool),
    Covering(bool),
    Glass(bool),
    /// the Start menu of ours
    Start(bool),
}
#[derive(Clone, Debug)]
pub enum Show {
    Tip,
    Windows,
    Menu(Jump),
    Looks,
}
pub enum Line {
    Head(String),
    Row(String, Act, bool),
    Cut,
}
pub enum Content {
    Tip(String),
    /// name, and each window with its title
    Windows(Vec<(isize, String)>),
    Menu(Vec<Line>),
    /// pictures to pick from: side in pixels, and each one with its name, what it does and whether it is the one
    Looks(u32, Vec<(Tile, &'static str, Act, bool)>),
}

/// Something that can be picked, in pixels from the corner of the content.
struct Spot {
    at: [f32; 4],
    act: Act,
    /// where its cross is
    shut: Option<[f32; 4]>,
}
struct Thumb {
    id: isize,
    at: [f32; 4],
}
impl Drop for Thumb {
    fn drop(&mut self) {
        let _ = unsafe { DwmUnregisterThumbnail(self.id) };
    }
}

pub struct Sheet {
    comp: Compositor,
    pane: Pane,
    hand: Hand,
    side: Side,
    k: f32,
    light: bool,
    bar: isize,
    board: [f32; 4],
    monitor: RECT,
    /// from the edge of the monitor to where it begins, in pixels
    base: f32,
    levels: Levels,
    stage: ContainerVisual,
    clip: RectangleClip,
    hot: (ShapeVisual, CompositionRoundedRectangleGeometry),
    cross: SpriteVisual,
    crosses: Option<[Tile; 2]>,
    content: Option<ContainerVisual>,
    before: Option<ContainerVisual>,
    size: [f32; 2],
    edges: [Spring; 4],
    seen: Spring,
    fresh: Spring,
    round: Spring,
    glow: Spring,
    glowed: [Spring; 4],
    spots: Vec<Spot>,
    /// the windows it shows, with their titles
    list: Vec<(isize, String)>,
    thumbs: Vec<Thumb>,
    picked: Option<usize>,
    on_cross: bool,
    of: Option<(isize, What)>,
    how: Show,
    moving: bool,
    hidden: bool,
    /// who had the keyboard before a menu took it
    before_me: isize,
}

fn put(v: &impl Interface, at: [f32; 2], size: [f32; 2]) -> Result<()> {
    let v: Visual = v.cast()?;
    v.SetOffset(Vector3 { x: at[0], y: at[1], z: 0.0 })?;
    v.SetSize(Vector2 { x: size[0], y: size[1] })
}

impl Sheet {
    // -------------------------------------------------------------------------------------- what it can say

    pub fn tip(s: &str) -> Content {
        Content::Tip(s.into())
    }
    pub fn windows(p: &Found) -> Content {
        // in the order they were born: one that comes to the front does not change its place under the pointer
        let mut l: Vec<(isize, String)> = p.windows.iter().map(|w| (w.hwnd, if w.title.is_empty() { p.name.clone() } else { w.title.clone() })).collect();
        l.sort_by_key(|w| w.0);
        Content::Windows(l)
    }
    pub fn program(l: Lang, p: &Found, j: &Jump, pinned: bool) -> Content {
        let mut m = vec![];
        for (name, list, most) in [(l.recent(), &j.recent, 6), (l.tasks(), &j.tasks, 8)] {
            if !list.is_empty() {
                m.push(Line::Head(name.into()));
                m.extend(list.iter().take(most).map(|e| Line::Row(e.name.clone(), Act::Open(e.clone()), false)));
                m.push(Line::Cut);
            }
        }
        m.push(Line::Row(if p.windows.is_empty() { p.name.clone() } else { l.new_window().into() }, Act::New(p.id.clone()), false));
        m.push(Line::Row(if pinned { l.unpin() } else { l.pin() }.into(), Act::Pin(p.id.clone(), !pinned), false));
        match p.windows.len() {
            0 => {}
            1 => m.push(Line::Row(l.close().into(), Act::CloseAll(p.id.clone()), false)),
            _ => m.push(Line::Row(l.close_all().into(), Act::CloseAll(p.id.clone()), false)),
        }
        if p.id.eq_ignore_ascii_case(EXPLORER) {
            m.extend([Line::Cut, Line::Row(l.change_icon().into(), Act::Looks(Kind::Files), false)]);
        }
        Content::Menu(m)
    }
    pub fn trash(l: Lang, full: bool) -> Content {
        let mut m = vec![Line::Row(l.open().into(), Act::OpenTrash, false)];
        if full {
            m.push(Line::Row(l.empty_trash().into(), Act::EmptyTrash, false));
        }
        m.extend([Line::Cut, Line::Row(l.change_icon().into(), Act::Looks(Kind::Trash), false)]);
        Content::Menu(m)
    }
    pub fn others(list: &[&Found]) -> Content {
        // the ones that are open first: they are what one looks for there
        let (open, shut): (Vec<&Found>, Vec<&Found>) = list.iter().partition(|p| !p.windows.is_empty());
        Content::Menu(open.into_iter().chain(shut).map(|p| Line::Row(p.name.clone(), Act::Program(p.id.clone()), !p.windows.is_empty())).collect())
    }
    pub fn dock(l: Lang, hides: bool, over: bool, covering: bool, own: bool, glass: bool) -> Content {
        let icons = Kind::ALL.into_iter().map(|k| Line::Row(l.look_of(k).into(), Act::Looks(k), false));
        let floats = over && !hides;
        let only = floats.then(|| Line::Row(l.only_covering().into(), Act::Covering(!covering), covering));
        Content::Menu(icons.chain([Line::Row(l.glass_icons().into(), Act::Glass(!glass), glass), Line::Cut, Line::Row(l.over_windows().into(), Act::Over(!over), floats)]).chain(only).chain([Line::Row(l.hide_itself().into(), Act::Hide(!hides), hides), Line::Cut, Line::Row(l.own_start().into(), Act::Start(!own), own)]).collect())
    }
    pub fn looks(l: Lang, k: Kind, side: u32, list: &[(Option<&'static str>, Tile)], now: Option<&'static str>) -> Content {
        Content::Looks(side, list.iter().map(|(n, t)| (t.clone(), l.look(*n), Act::Look(k, *n), *n == now)).collect())
    }

    // ------------------------------------------------------------------------------------------------ the thing

    /// `reach`: from the edge of the monitor to the top of what the dock may draw, in pixels.
    pub fn new(comp: &Compositor, d: &Dress, around: &Around, reach: f32) -> Result<Sheet> {
        let (m, k, side) = (d.monitor.rect, d.monitor.scale, d.side);
        let board = d.board().unwrap_or_default();
        let base = reach.round();
        let (from, to) = (base - HALO * k, base + (DEEP + HALO) * k);
        let along = |a: f32, b: f32, lo: i32, hi: i32| ((a - BESIDE * k).round() as i32).max(lo)..((b + BESIDE * k).round() as i32).min(hi);
        let area = if side.upright() {
            let a = along(board[1], board[3], m.top, m.bottom);
            let (x0, x1) = if side == Side::Left { (m.left + from as i32, (m.left + to as i32).min(m.right)) } else { ((m.right - to as i32).max(m.left), m.right - from as i32) };
            RECT { left: x0, top: a.start, right: x1, bottom: a.end }
        } else {
            let a = along(board[0], board[2], m.left, m.right);
            let (y0, y1) = if side == Side::Top { (m.top + from as i32, (m.top + to as i32).min(m.bottom)) } else { ((m.bottom - to as i32).max(m.top), m.bottom - from as i32) };
            RECT { left: a.start, top: y0, right: a.end, bottom: y1 }
        };
        let light = around.light;
        let pane = Pane::new(comp, area, k, light, false, 1)?;
        let hand = Hand::new("Soleira")?;
        let (w, h) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
        let stage = comp.CreateContainerVisual()?;
        put(&stage, [0.0; 2], [w, h])?;
        let clip = comp.CreateRectangleClip()?;
        stage.SetClip(&clip)?;
        pane.over.Children()?.InsertAtTop(&stage)?;

        let shape = comp.CreateShapeVisual()?;
        put(&shape, [0.0; 2], [w, h])?;
        let geometry = comp.CreateRoundedRectangleGeometry()?;
        let fill = comp.CreateSpriteShapeWithGeometry(&geometry)?;
        let c = if light { windows::UI::Color { A: 24, R: 0, G: 0, B: 0 } } else { windows::UI::Color { A: 34, R: 255, G: 255, B: 255 } };
        fill.SetFillBrush(&comp.CreateColorBrushWithColor(c)?)?;
        shape.Shapes()?.Append(&fill)?;
        stage.Children()?.InsertAtBottom(&shape)?;
        let cross = comp.CreateSpriteVisual()?;
        cross.SetIsVisible(false)?;
        stage.Children()?.InsertAtTop(&cross)?;

        let room = Room { bar: [0.0, 0.0, 400.0, 48.0], side: Side::Bottom, programs: vec![], tray: None, dock: None, shift: 0.0, deep: 34.0 };
        let levels = plan(Style::FloatingFrosted, &Adjust::default(), around, &room).levels;
        let far = |v| Spring::new(v, 0.26, 0.92).eps(0.05);
        let part = |v| Spring::new(v, 0.18, 1.0).eps(0.004);
        Ok(Sheet {
            comp: comp.clone(),
            pane,
            hand,
            side,
            k,
            light,
            bar: d.bar.hwnd.0 as isize,
            board,
            monitor: m,
            base,
            levels,
            stage,
            clip,
            hot: (shape, geometry),
            cross,
            crosses: None,
            content: None,
            before: None,
            size: [0.0; 2],
            edges: [far(0.0); 4],
            seen: part(0.0),
            fresh: part(0.0),
            round: far(0.0),
            glow: part(0.0),
            glowed: [Spring::new(0.0, 0.20, 0.9).eps(0.05); 4],
            spots: vec![],
            list: vec![],
            thumbs: vec![],
            picked: None,
            on_cross: false,
            of: None,
            how: Show::Tip,
            moving: false,
            hidden: true,
            before_me: 0,
        })
    }
    pub fn fits(&self, d: &Dress, light: bool) -> bool {
        let same = |b: [f32; 4]| b.iter().zip(self.board).all(|(a, b)| (a - b).abs() < 200.0 * self.k);
        d.bar.hwnd.0 as isize == self.bar && d.monitor.scale == self.k && light == self.light && d.monitor.rect == self.monitor && d.side == self.side && d.board().is_some_and(same)
    }
    pub fn hwnd(&self) -> isize {
        self.hand.hwnd.0 as isize
    }
    pub fn of(&self) -> Option<(isize, What)> {
        self.of.clone()
    }
    pub fn shows(&self) -> &Show {
        &self.how
    }
    pub fn is_menu(&self) -> bool {
        matches!(self.how, Show::Menu(_) | Show::Looks)
    }
    pub fn open(&self) -> bool {
        self.seen.to == 1.0
    }
    pub fn moving(&self) -> bool {
        self.moving
    }
    pub fn gone(&self) -> bool {
        !self.moving && !self.open() && !self.hidden
    }
    pub fn close(&mut self) {
        if self.open() {
            self.seen.to = 0.0;
            // left alone, Windows would give the keyboard to whoever is next, and that may be the taskbar
            unsafe {
                if GetForegroundWindow() == self.hand.hwnd {
                    let last = HWND(self.before_me as _);
                    let to = if IsWindow(Some(last)).as_bool() && !soleira_shell::bars::is_bar(last) { last } else { GetShellWindow() };
                    let _ = SetForegroundWindow(to);
                }
            }
            self.hand.show(false);
            self.moving = true;
        }
    }
    /// Nothing of it is on the screen, and nothing of it costs.
    pub fn rest(&mut self) {
        self.hidden = true;
        self.pane.hide();
        self.thumbs.clear();
        self.spots.clear();
        self.of = None;
        for c in [self.content.take(), self.before.take()].into_iter().flatten() {
            let _ = self.stage.Children().and_then(|s| s.Remove(&c));
        }
    }

    fn cross_tile(&self, ink: &Ink, over: bool) -> Result<Tile> {
        let n = (20.0 * self.k).round();
        let line = if over || !self.light { [1.0; 3] } else { [0.1; 3] };
        ink.draw(n as u32, n as u32, |c| unsafe {
            if over {
                let r = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: 0.0, top: 0.0, right: n, bottom: n }, radiusX: n * 0.3, radiusY: n * 0.3 };
                c.FillRoundedRectangle(&r, &c.CreateSolidColorBrush(&paint_of([0.80, 0.16, 0.20], 1.0), None)?);
            }
            let b = c.CreateSolidColorBrush(&paint_of(line, 0.95), None)?;
            let (a, z) = (n * 0.32, n * 0.68);
            let p = |x: f32, y: f32| Vector2 { x, y };
            c.DrawLine(p(a, a), p(z, z), &b, 1.25 * self.k, None);
            c.DrawLine(p(a, z), p(z, a), &b, 1.25 * self.k, None);
            Ok(())
        })
    }

    /// `seat`: the box on the screen of what it speaks of.
    pub fn show(&mut self, ink: &Ink, bar: isize, what: What, how: Show, content: Content, seat: [f32; 4]) -> Result<()> {
        let k = self.k;
        if self.crosses.is_none() {
            self.crosses = Some([self.cross_tile(ink, false)?, self.cross_tile(ink, true)?]);
        }
        let again = self.open() && self.of.as_ref() == Some(&(bar, what.clone())) && std::mem::discriminant(&self.how) == std::mem::discriminant(&how);
        match &content {
            // the same windows with the same names: what is there is alive already
            Content::Windows(l) if again && *l == self.list => return Ok(()),
            Content::Windows(l) => self.list = l.clone(),
            _ => {}
        }
        let text = if self.light { [0.08, 0.085, 0.10] } else { [1.0; 3] };
        let c = self.comp.CreateContainerVisual()?;
        let kids = c.Children()?;
        let write = |s: &str, size: f32, bold: bool, most: f32, much: f32| -> Result<(SpriteVisual, [f32; 2])> {
            let t = ink.words(s, (size * k).round(), bold, text, most)?;
            let v = self.comp.CreateSpriteVisual()?;
            v.SetBrush(&t.brush)?;
            v.SetOpacity(much)?;
            kids.InsertAtTop(&v)?;
            Ok((v, t.size))
        };
        let area = [(self.pane.area.right - self.pane.area.left) as f32, (self.pane.area.bottom - self.pane.area.top) as f32];
        let most = [area[0] - 2.0 * HALO * k, area[1] - 2.0 * HALO * k];
        let mut spots: Vec<Spot> = vec![];
        let mut thumbs: Vec<Thumb> = vec![];
        let at = |v: &SpriteVisual, x: f32, y: f32, s: [f32; 2]| put(v, [x.round(), y.round()], s);
        let size;
        let round;
        match content {
            Content::Tip(s) => {
                let (v, t) = write(&s, 13.0, false, 340.0 * k, 1.0)?;
                size = [t[0] + 24.0 * k, 32.0 * k];
                round = 11.0;
                at(&v, 12.0 * k, (size[1] - t[1]) / 2.0, t)?;
            }
            Content::Windows(list) => {
                round = 16.0;
                let pad = 7.0 * k;
                let mut small: Vec<(isize, String, isize, [f32; 2])> = vec![];
                for (h, title) in &list {
                    let id = unsafe { DwmRegisterThumbnail(self.pane.hwnd, HWND(*h as _)) }.unwrap_or(0);
                    let s = if id != 0 { unsafe { DwmQueryThumbnailSourceSize(id) }.unwrap_or_default() } else { SIZE::default() };
                    let (w, h1) = (s.cx.max(1) as f32, s.cy.max(1) as f32);
                    let f = (SMALL[0] * k / w).min(SMALL[1] * k / h1);
                    small.push((*h, title.clone(), id, [(w * f).round(), (h1 * f).round()]));
                }
                let wide = |s: &[f32; 2]| s[0].max(118.0 * k) + 2.0 * pad;
                let total: f32 = small.iter().map(|s| wide(&s.3)).sum::<f32>() + 2.0 * pad;
                let blind = small.iter().any(|s| s.2 == 0);
                if total <= most[0] && !blind {
                    let tall = small.iter().map(|s| s.3[1]).fold(0.0, f32::max);
                    let mut x = pad;
                    for (h, title, id, s) in small {
                        let w = wide(&s);
                        let (v, t) = write(&title, 12.5, false, w - 2.0 * pad - 22.0 * k, 0.95)?;
                        at(&v, x + pad + 1.0 * k, pad + (TITLE * k - t[1]) / 2.0, t)?;
                        let (l, top) = ((x + (w - s[0]) / 2.0).round(), (pad + TITLE * k + (tall - s[1]) / 2.0 + 1.0 * k).round());
                        thumbs.push(Thumb { id, at: [l, top, l + s[0], top + s[1]] });
                        let n = (20.0 * k).round();
                        let shut = [x + w - n - 5.0 * k, pad + (TITLE * k - n) / 2.0].map(f32::round);
                        spots.push(Spot { at: [x, pad, x + w, pad + TITLE * k + tall + 9.0 * k], act: Act::Window(h), shut: Some([shut[0], shut[1], shut[0] + n, shut[1] + n]) });
                        x += w;
                    }
                    size = [x + pad, 2.0 * pad + TITLE * k + tall + 9.0 * k];
                } else {
                    // too many to look at: their names, in columns
                    for s in small.iter().filter(|s| s.2 != 0) {
                        let _ = unsafe { DwmUnregisterThumbnail(s.2) };
                    }
                    let rows = 14.min(((most[1] - 2.0 * pad) / (ROW * k)) as usize).max(1);
                    let columns = small.len().div_ceil(rows);
                    let w = (240.0 * k).min((most[0] - 2.0 * pad) / columns as f32).max(120.0 * k);
                    let fit = ((most[0] - 2.0 * pad) / w) as usize;
                    for (i, (h, title, ..)) in small.iter().take(fit * rows).enumerate() {
                        let (x, y) = (pad + (i / rows) as f32 * w, pad + (i % rows) as f32 * ROW * k);
                        let (v, t) = write(title, 12.5, false, w - 42.0 * k, 0.95)?;
                        at(&v, x + 10.0 * k, y + (ROW * k - t[1]) / 2.0, t)?;
                        let n = (20.0 * k).round();
                        let shut = [x + w - n - 6.0 * k, y + (ROW * k - n) / 2.0].map(f32::round);
                        spots.push(Spot { at: [x, y, x + w, y + ROW * k], act: Act::Window(*h), shut: Some([shut[0], shut[1], shut[0] + n, shut[1] + n]) });
                    }
                    size = [columns.min(fit) as f32 * w + 2.0 * pad, small.len().min(rows) as f32 * ROW * k + 2.0 * pad];
                }
            }
            Content::Looks(side, list) => {
                round = 18.0;
                let (pad, cell) = (9.0 * k, [92.0 * k, 88.0 * k]);
                let across = if list.len() > 5 { list.len().div_ceil(2) } else { list.len() }.max(1);
                size = [across as f32 * cell[0] + 2.0 * pad, list.len().div_ceil(across) as f32 * cell[1] + 2.0 * pad];
                for (i, (t, name, act, now)) in list.into_iter().enumerate() {
                    let (x, y) = (pad + (i % across) as f32 * cell[0], pad + (i / across) as f32 * cell[1]);
                    if now {
                        // the one that is on has a plate of its own
                        let (v, g) = (self.comp.CreateShapeVisual()?, self.comp.CreateRoundedRectangleGeometry()?);
                        let r = [cell[0] - 4.0 * k, cell[1] - 4.0 * k];
                        g.SetSize(Vector2 { x: r[0], y: r[1] })?;
                        g.SetCornerRadius(Vector2 { x: 12.0 * k, y: 12.0 * k })?;
                        let s = self.comp.CreateSpriteShapeWithGeometry(&g)?;
                        s.SetFillBrush(&self.comp.CreateColorBrushWithColor(if self.light { windows::UI::Color { A: 150, R: 255, G: 255, B: 255 } } else { windows::UI::Color { A: 46, R: 255, G: 255, B: 255 } })?)?;
                        v.Shapes()?.Append(&s)?;
                        put(&v, [(x + 2.0 * k).round(), (y + 2.0 * k).round()], r)?;
                        kids.InsertAtBottom(&v)?;
                    }
                    let v = self.comp.CreateSpriteVisual()?;
                    v.SetBrush(&t.brush)?;
                    let m = (t.size[0] - side as f32) / 2.0;
                    at(&v, x + (cell[0] - side as f32) / 2.0 - m, y + 11.0 * k - m, t.size)?;
                    kids.InsertAtTop(&v)?;
                    let (v, t) = write(name, 11.5, now, cell[0] - 10.0 * k, if now { 1.0 } else { 0.85 })?;
                    at(&v, x + (cell[0] - t[0]) / 2.0, y + 62.0 * k, t)?;
                    spots.push(Spot { at: [x + 2.0 * k, y + 2.0 * k, x + cell[0] - 2.0 * k, y + cell[1] - 2.0 * k], act, shut: None });
                }
            }
            Content::Menu(lines) => {
                round = 14.0;
                let pad = 6.0 * k;
                let mut y = pad;
                let mut wide = 170.0 * k;
                let marks = lines.iter().any(|l| matches!(l, Line::Row(_, _, true)));
                let left = if marks { 32.0 } else { 14.0 } * k;
                // a long list goes on beside itself, as narrow as it has to be for nobody to stay out
                let rows = 14.min(((most[1] - 2.0 * pad) / (ROW * k)) as usize).max(1);
                let columns = if lines.iter().all(|l| matches!(l, Line::Row(..))) { lines.len().div_ceil(rows) } else { 1 };
                let column = (210.0 * k).min((most[0] - 2.0 * pad) / columns as f32).floor();
                let long = if columns > 1 { column - left - 8.0 * k } else { 300.0 * k };
                let count = lines.len();
                for (i, l) in lines.into_iter().enumerate() {
                    let x = if columns > 1 { (i / rows) as f32 * column } else { 0.0 };
                    if columns > 1 && i % rows == 0 {
                        y = pad;
                    }
                    match l {
                        Line::Head(s) => {
                            let (v, t) = write(&s, 11.5, true, 300.0 * k, 0.62)?;
                            at(&v, 14.0 * k, y + (26.0 * k - t[1]) / 2.0 + 1.0 * k, t)?;
                            wide = wide.max(t[0] + 28.0 * k);
                            y += 26.0 * k;
                        }
                        Line::Row(s, act, mark) => {
                            let (v, t) = write(&s, 13.0, false, long, 1.0)?;
                            at(&v, x + left, y + (ROW * k - t[1]) / 2.0, t)?;
                            if mark {
                                let (v, t) = write("\u{2713}", 12.5, true, 40.0 * k, 0.9)?;
                                at(&v, x + 13.0 * k, y + (ROW * k - t[1]) / 2.0, t)?;
                            }
                            wide = wide.max(left + t[0] + 18.0 * k);
                            spots.push(Spot { at: [x + pad, y, x + column, y + ROW * k], act, shut: None });
                            y += ROW * k;
                        }
                        Line::Cut => {
                            let v = self.comp.CreateSpriteVisual()?;
                            v.SetBrush(&self.comp.CreateColorBrushWithColor(if self.light { windows::UI::Color { A: 34, R: 0, G: 0, B: 0 } } else { windows::UI::Color { A: 40, R: 255, G: 255, B: 255 } })?)?;
                            v.SetRelativeSizeAdjustment(Vector2 { x: 1.0, y: 0.0 })?;
                            put(&v, [12.0 * k, (y + 5.0 * k).round()], [-24.0 * k, k.floor().max(1.0)])?;
                            kids.InsertAtTop(&v)?;
                            y += 11.0 * k;
                        }
                    }
                }
                if columns > 1 {
                    size = [columns as f32 * column + pad, rows.min(count) as f32 * ROW * k + 2.0 * pad];
                } else {
                    let wide = wide.ceil();
                    spots.iter_mut().for_each(|s| s.at[2] = wide - pad);
                    size = [wide, y + pad];
                }
            }
        }
        let size = size.map(|v: f32| v.round().min(area[0].max(area[1])));
        c.SetSize(Vector2 { x: size[0], y: size[1] })?;
        c.SetOpacity(0.0)?;
        // the plate under the pointer goes below the words, and the cross above
        self.stage.Children()?.InsertAbove(&c, &self.hot.0)?;

        if let Some(b) = self.before.take() {
            self.stage.Children()?.Remove(&b)?;
        }
        self.before = self.content.replace(c);
        self.thumbs = thumbs;
        let goal = self.goal(size, seat);
        self.size = size;
        let was = self.seen.to == 1.0 || self.seen.x > 0.3;
        if !was {
            // it comes out of the dock
            let by = 9.0 * k;
            let from = match self.side {
                Side::Bottom => [0.0, by, 0.0, by],
                Side::Top => [0.0, -by, 0.0, -by],
                Side::Left => [-by, 0.0, -by, 0.0],
                Side::Right => [by, 0.0, by, 0.0],
            };
            for i in 0..4 {
                self.edges[i].jump(goal[i] + from[i]);
            }
            self.round.jump(round * k);
            if let Some(b) = self.before.take() {
                self.stage.Children()?.Remove(&b)?;
            }
        }
        self.edges.iter_mut().zip(goal).for_each(|(s, v)| s.to = v);
        self.round.to = round * k;
        self.seen.to = 1.0;
        if again {
            self.fresh.jump(1.0);
        } else {
            self.fresh.jump(0.0);
            self.fresh.to = 1.0;
        }
        self.spots = spots;
        self.of = Some((bar, what));
        self.how = how;
        self.moving = true;
        self.hidden = false;
        let keep = self.picked.filter(|p| again && *p < self.spots.len());
        self.pick(keep, false);
        self.paint()?;
        self.pane.raise();
        let tip = self.spots.is_empty();
        if !tip {
            let a = self.pane.area;
            let r = RECT { left: a.left + goal[0] as i32, top: a.top + goal[1] as i32, right: a.left + goal[2] as i32, bottom: a.top + goal[3] as i32 };
            self.hand.shape(a, &[(r, (round * k) as i32)]);
        }
        self.hand.show(!tip);
        if !tip {
            soleira_glass::surface::behind(self.hand.hwnd, self.pane.hwnd)?;
        }
        if self.is_menu() {
            let now = unsafe { GetForegroundWindow() };
            if now != self.hand.hwnd {
                self.before_me = now.0 as isize;
            }
            self.hand.focus();
        }
        Ok(())
    }

    /// Where a content of this size goes: beside its icon, inside the monitor.
    fn goal(&self, size: [f32; 2], seat: [f32; 4]) -> [f32; 4] {
        let (a, m, edge) = (self.pane.area, self.monitor, 8.0 * self.k);
        let up = self.side.upright() as usize;
        let origin = [a.left as f32, a.top as f32];
        let mid = (seat[up] + seat[up + 2]) / 2.0;
        let (lo, hi) = ([m.left, m.top][up].max([a.left, a.top][up]) as f32 + edge, [m.right, m.bottom][up].min([a.right, a.bottom][up]) as f32 - edge - size[up]);
        let along = (mid - size[up] / 2.0).min(hi).max(lo).round();
        let (x, y) = match self.side {
            Side::Bottom => (along, m.bottom as f32 - self.base - size[1]),
            Side::Top => (along, m.top as f32 + self.base),
            Side::Left => (m.left as f32 + self.base, along),
            Side::Right => (m.right as f32 - self.base - size[0], along),
        };
        let (x, y) = (x - origin[0], y - origin[1]);
        [x, y, x + size[0], y + size[1]]
    }
    /// The corner of the content: it goes with the box, held to the side of the dock.
    fn corner(&self) -> [f32; 2] {
        let e = self.edges.map(|s| s.x);
        let mid = |a: f32, b: f32, s: f32| (a + b - s) / 2.0;
        match self.side {
            Side::Bottom => [mid(e[0], e[2], self.size[0]), e[3] - self.size[1]],
            Side::Top => [mid(e[0], e[2], self.size[0]), e[1]],
            Side::Left => [e[0], mid(e[1], e[3], self.size[1])],
            Side::Right => [e[2] - self.size[0], mid(e[1], e[3], self.size[1])],
        }
    }

    pub fn step(&mut self, dt: f32, calm: bool) -> Result<()> {
        if !self.moving {
            return Ok(());
        }
        let mut going = false;
        for s in self.edges.iter_mut().chain(&mut self.glowed).chain([&mut self.seen, &mut self.fresh, &mut self.round, &mut self.glow]) {
            if calm {
                s.jump(s.to);
            }
            going |= s.step(dt, false);
        }
        self.moving = going;
        self.paint()
    }
    fn paint(&mut self) -> Result<()> {
        let much = self.seen.x.clamp(0.0, 1.0);
        let mut e = self.edges.map(|s| s.x);
        let mut corner = self.corner();
        if !self.moving {
            e = e.map(f32::round);
        }
        if self.edges.iter().all(Spring::resting) {
            corner = corner.map(f32::round);
        }
        let l = &self.levels;
        let levels = Levels { frost: l.frost * much, veil: l.veil * much, tint: l.tint * much, line: l.line * much, shadow: l.shadow * much, ..*l };
        let mut pieces = [None; MOST];
        pieces[0] = Some(e);
        let mut free = [0.0; MOST];
        free[0] = 1.0;
        self.pane.paint(&Picture { pieces, free, radius: [self.round.x; MOST], levels, glass: 0.0, hollow: 0.0, halo: 1.0, plate: ([0.0; 4], 0.0, 0.0), ends: [0.0, self.pane.size().Width as f32] })?;
        self.clip.SetLeft(e[0])?;
        self.clip.SetTop(e[1])?;
        self.clip.SetRight(e[2])?;
        self.clip.SetBottom(e[3])?;
        let r = Vector2 { x: self.round.x, y: self.round.x };
        self.clip.SetTopLeftRadius(r)?;
        self.clip.SetTopRightRadius(r)?;
        self.clip.SetBottomLeftRadius(r)?;
        self.clip.SetBottomRightRadius(r)?;
        self.stage.SetOpacity(much)?;
        let fresh = self.fresh.x.clamp(0.0, 1.0);
        if let Some(c) = &self.content {
            c.SetOffset(Vector3 { x: corner[0], y: corner[1], z: 0.0 })?;
            c.SetOpacity(fresh)?;
        }
        if let Some(b) = &self.before {
            b.SetOpacity((1.0 - 2.0 * fresh).max(0.0))?;
            if fresh > 0.5 {
                self.stage.Children()?.Remove(b)?;
                self.before = None;
            }
        }
        for t in &self.thumbs {
            let p = [t.at[0] + corner[0], t.at[1] + corner[1], t.at[2] + corner[0], t.at[3] + corner[1]];
            // Windows draws them over everything and knows nothing of our round corners: they wait for the box
            let inside = p[0] >= e[0] && p[1] >= e[1] && p[2] <= e[2] && p[3] <= e[3];
            let props = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY | DWM_TNP_VISIBLE | DWM_TNP_SOURCECLIENTAREAONLY,
                rcDestination: RECT { left: p[0].round() as i32, top: p[1].round() as i32, right: p[2].round() as i32, bottom: p[3].round() as i32 },
                opacity: (255.0 * much * fresh * fresh).round() as u8,
                fVisible: inside.into(),
                fSourceClientAreaOnly: false.into(),
                ..Default::default()
            };
            let _ = unsafe { DwmUpdateThumbnailProperties(t.id, &props) };
        }
        let g = self.glowed.map(|s| s.x);
        self.hot.0.SetIsVisible(self.glow.x > 0.01)?;
        self.hot.0.SetOpacity(self.glow.x.clamp(0.0, 1.0) * fresh)?;
        self.hot.1.SetOffset(Vector2 { x: corner[0] + g[0], y: corner[1] + g[1] })?;
        self.hot.1.SetSize(Vector2 { x: (g[2] - g[0]).max(0.0), y: (g[3] - g[1]).max(0.0) })?;
        let round = (self.round.x - 5.0 * self.k).max(4.0);
        self.hot.1.SetCornerRadius(Vector2 { x: round, y: round })?;
        let shut = self.picked.and_then(|p| self.spots.get(p)).and_then(|s| s.shut);
        self.cross.SetIsVisible(shut.is_some())?;
        if let (Some(s), Some(tiles)) = (shut, &self.crosses) {
            self.cross.SetBrush(&tiles[self.on_cross as usize].brush)?;
            self.cross.SetOpacity(fresh)?;
            put(&self.cross, [(corner[0] + s[0]).round(), (corner[1] + s[1]).round()], tiles[0].size)?;
        }
        Ok(())
    }

    // ------------------------------------------------------------------------------------------------- the hand

    fn pick(&mut self, i: Option<usize>, cross: bool) {
        let to = i.and_then(|i| self.spots.get(i)).map(|s| s.at);
        if let Some(b) = to {
            if self.glow.x < 0.05 {
                self.glowed.iter_mut().zip(b).for_each(|(s, v)| s.jump(v));
            }
            self.glowed.iter_mut().zip(b).for_each(|(s, v)| s.to = v);
        }
        self.glow.to = to.is_some() as u8 as f32;
        (self.picked, self.on_cross) = (i, cross);
        self.moving = true;
    }
    fn hit(&self, x: i32, y: i32) -> Option<(usize, bool)> {
        let c = self.corner();
        let p = [(x - self.pane.area.left) as f32 - c[0], (y - self.pane.area.top) as f32 - c[1]];
        let inside = |b: &[f32; 4], m: f32| p[0] >= b[0] - m && p[0] < b[2] + m && p[1] >= b[1] - m && p[1] < b[3] + m;
        let i = self.spots.iter().position(|s| inside(&s.at, 0.0))?;
        Some((i, self.spots[i].shut.as_ref().is_some_and(|s| inside(s, 3.0 * self.k))))
    }
    pub fn point(&mut self, p: Option<(i32, i32)>) {
        let hit = p.and_then(|(x, y)| self.hit(x, y));
        let now = (hit.map(|h| h.0), hit.is_some_and(|h| h.1));
        if now != (self.picked, self.on_cross) {
            self.pick(now.0, now.1);
        }
    }
    /// What a click there asks for. `shut`: with the button that closes.
    pub fn at(&self, x: i32, y: i32, shut: bool) -> Option<Act> {
        let (i, cross) = self.hit(x, y)?;
        let s = &self.spots[i];
        match (&s.act, cross || shut) {
            (Act::Window(h), true) => Some(Act::Close(*h)),
            (_, true) if shut => None,
            (a, _) => Some(a.clone()),
        }
    }
    pub fn key(&mut self, k: VIRTUAL_KEY) -> Option<Act> {
        let n = self.spots.len();
        let next = |i: Option<usize>, by: isize| match i {
            None => if by > 0 { 0 } else { n - 1 },
            Some(i) => (i as isize + by).rem_euclid(n as isize) as usize,
        };
        // pictures are in rows: up and down go to the one that is over or under
        let row = self.spots.iter().position(|s| s.at[1] > self.spots[0].at[1] + 1.0).filter(|_| matches!(self.how, Show::Looks));
        match k {
            VK_DOWN | VK_UP if row.is_some() => {
                let (row, i) = (row.unwrap(), self.picked.unwrap_or(0));
                let to = if i >= row { i - row } else { i + row };
                self.pick(Some(to.min(n - 1)), false);
            }
            VK_ESCAPE => return Some(Act::Leave),
            VK_RETURN | VK_SPACE => return self.picked.map(|p| self.spots[p].act.clone()),
            VK_DOWN | VK_RIGHT if n > 0 => self.pick(Some(next(self.picked, 1)), false),
            VK_UP | VK_LEFT if n > 0 => self.pick(Some(next(self.picked, -1)), false),
            VK_HOME if n > 0 => self.pick(Some(0), false),
            VK_END if n > 0 => self.pick(Some(n - 1), false),
            _ => {}
        }
        None
    }
}
