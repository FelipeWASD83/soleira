//! The liquid glass of the menu. It comes when it can: the frost is on the screen from the first frame, and the glass takes its
//! place as soon as it has seen what is behind. Whatever fails, the frost is still there.
use crate::pane::Pane;
use crate::style::Levels;
use soleira_glass::card::{Card, Order};
use soleira_glass::eye::{self, Eye};
use soleira_glass::gpu::{Gpu, fail};
use soleira_glass::material::{Behind, Look, Material, Own, Piece};
use soleira_glass::monitor::Monitor;
use soleira_glass::spring::Spring;
use soleira_glass::surface::Chain;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::Result;

/// how often what is behind is renewed; the movement of the panel follows the monitor
const RENEW: f32 = 60.0;
/// how far from the panel something still changes what is seen in it
const REACH: f32 = 48.0;
/// There is much to read here: more blur than a bar has, and some body, less of it where the glass is dark by itself.
const FROST: f32 = 15.0;
const BODY: [f32; 2] = [0.24, 0.30];
/// dark glass this big needs more light on its rim to be seen as glass
const SHINE: [f32; 2] = [1.7, 1.0];

enum News {
    Card(LUID, std::result::Result<Card, String>),
    Eye(u32, std::result::Result<Box<Eye>, String>),
}
struct Sheet {
    material: Material,
    chain: Chain,
    /// a frame was given and Windows did not take it yet
    busy: bool,
}
pub struct Glaze {
    window: isize,
    card: Option<(LUID, Card)>,
    /// somebody is making one
    making: Option<LUID>,
    sheet: Option<Sheet>,
    eye: Option<Box<Eye>>,
    turn: u32,
    owed: bool,
    wanted: Option<Monitor>,
    /// how much of it there is over the frost
    pub much: Spring,
    from: Receiver<News>,
    to: Sender<News>,
    began: Instant,
}

impl Glaze {
    pub fn new(window: HWND) -> Glaze {
        let (to, from) = channel();
        Glaze { window: window.0 as isize, card: None, making: None, sheet: None, eye: None, turn: 0, owed: false, wanted: None, much: Spring::new(0.0, 0.20, 1.0).eps(0.002), from, to, began: Instant::now() }
    }
    fn tell(&self) -> impl Fn(News) + Send + 'static {
        let (to, window) = (self.to.clone(), self.window);
        move |n| {
            let _ = to.send(n);
            let _ = unsafe { PostMessageW(Some(HWND(window as _)), super::NEWS, WPARAM(0), LPARAM(0)) };
        }
    }
    /// The driver takes its time the first time: long before anybody opens the menu.
    pub fn prepare(&mut self, m: &Monitor) {
        if self.card.as_ref().is_some_and(|c| c.0 == m.luid) || self.making == Some(m.luid) {
            return;
        }
        self.making = Some(m.luid);
        let (order, luid, tell) = (Order::of(m), m.luid, self.tell());
        std::thread::spawn(move || {
            let start = Instant::now();
            let card = order.make().map_err(|e| e.to_string());
            crate::log(&format!("menu: a card in {} ms: {card:?}", start.elapsed().as_millis()));
            tell(News::Card(luid, card));
        });
    }
    /// The pane was made again, and what showed in it went away.
    pub fn forget(&mut self) {
        self.sheet = None;
    }
    /// The panel is on the screen, and only from now on it can be left out of what it sees.
    pub fn open(&mut self, m: &Monitor, pane: &Pane) {
        self.much.jump(0.0);
        self.wanted = Some(m.clone());
        self.began = Instant::now();
        self.prepare(m);
        self.look(pane);
    }
    fn look(&mut self, pane: &Pane) {
        let (Some(m), Some((luid, card))) = (&self.wanted, &self.card) else { return };
        if *luid != m.luid {
            return;
        }
        self.turn += 1;
        let (turn, tell) = (self.turn, self.tell());
        let order = eye::Order { gpu: card.gpu.clone(), monitor: m.clone(), area: pane.area, per_second: RENEW, without: vec![pane.hwnd, HWND(self.window as _)] };
        std::thread::spawn(move || tell(News::Eye(turn, order.open().map(Box::new).map_err(|e| e.to_string()))));
    }
    pub fn close(&mut self) {
        (self.eye, self.wanted, self.owed) = (None, None, false);
        self.turn += 1;
        self.much.jump(0.0);
        if let Some(s) = &mut self.sheet {
            s.material.rest();
        }
    }
    pub fn news(&mut self, pane: Option<&Pane>) {
        while let Ok(n) = self.from.try_recv() {
            match n {
                News::Card(luid, card) => {
                    self.making = self.making.filter(|l| *l != luid);
                    if let Ok(c) = card {
                        self.sheet = None;
                        self.card = Some((luid, c));
                        if let (Some(p), None) = (pane, &self.eye) {
                            self.look(p);
                        }
                    }
                }
                News::Eye(turn, eye) if turn == self.turn && self.wanted.is_some() => match eye {
                    Ok(e) => (self.eye, self.owed) = (Some(e), true),
                    Err(e) => crate::log(&format!("menu: no eyes: {e}")),
                },
                News::Eye(..) => {}
            }
        }
    }
    /// What wakes it: a picture that came, a frame that Windows took.
    pub fn bells(&self) -> Vec<HANDLE> {
        let ready = self.sheet.as_ref().filter(|s| s.busy).map(|s| s.chain.ready());
        self.eye.as_ref().map(|e| e.bell()).into_iter().chain(ready).collect()
    }
    pub fn rang(&mut self, bell: HANDLE) {
        if let Some(s) = self.sheet.as_mut().filter(|s| s.chain.ready() == bell) {
            s.busy = false;
        }
    }
    pub fn doubt_in(&self) -> Option<Duration> {
        self.eye.as_ref()?.doubt_in()
    }
    pub fn moved(&mut self) {
        self.owed = true;
    }
    pub fn whole(&self) -> bool {
        self.much.x > 0.999
    }

    /// Looks at what came and draws, if there is a reason to. `piece` in pixels of the pane.
    pub fn draw(&mut self, pane: &Pane, piece: [f32; 4], round: f32, k: f32, levels: &Levels, light: bool) {
        if let Err(e) = self.try_draw(pane, piece, round, k, levels, light) {
            crate::log(&format!("menu: the glass broke: {e}"));
            let _ = pane.leave();
            let lost = self.card.as_ref().is_some_and(|c| unsafe { c.1.gpu.device.GetDeviceRemovedReason() }.is_err());
            self.close();
            self.sheet = None;
            if lost {
                self.card = None;
            }
        }
    }
    fn try_draw(&mut self, pane: &Pane, p: [f32; 4], round: f32, k: f32, levels: &Levels, light: bool) -> Result<()> {
        let (Some(eye), Some((_, card)), Some(m)) = (&mut self.eye, &self.card, &self.wanted) else { return Ok(()) };
        let gpu: &Gpu = &card.gpu;
        let (a, reach) = (pane.area, REACH * k);
        let near = RECT { left: a.left + (p[0] - reach) as i32, top: a.top + (p[1] - reach) as i32, right: a.left + (p[2] + reach) as i32, bottom: a.top + (p[3] + reach) as i32 };
        if eye.gone() {
            return Err(fail("the monitor went away"));
        }
        self.owed |= eye.blink(gpu, &[near], &a)? || eye.in_doubt();
        // nothing was seen yet: a frame now would be black
        if !self.owed || eye.came.get() == 0 {
            return Ok(());
        }
        if self.sheet.is_none() {
            let size = pane.size();
            let chain = Chain::new(gpu, size.Width as u32, size.Height as u32, false)?;
            pane.take(&chain)?;
            self.sheet = Some(Sheet { material: Material::new(gpu)?, chain, busy: false });
        }
        let s = self.sheet.as_mut().unwrap();
        if s.busy && unsafe { WaitForSingleObject(s.chain.ready(), 0) } == WAIT_OBJECT_0 {
            s.busy = false;
        }
        if s.busy {
            return Ok(());
        }
        let c = levels.from;
        let look = Look { ends: [0.0, p[2]], pale: light as u8 as f32, ..Look::bar(64.0) };
        let to = s.chain.target(gpu)?;
        let behind = Behind { strip: &eye.strip, from: [(a.left - eye.area.left) as f32, (a.top - eye.area.top) as f32], linear: m.hdr.then_some(m.white) };
        let made = Own { refraction: 1.0, frost: FROST, shine: SHINE[light as usize], clear: 0.0, tint: [c[0], c[1], c[2], BODY[light as usize]], alone: 1.0 };
        s.material.draw(gpu, &to, (s.chain.width, s.chain.height), k, &behind, &[Piece::new(p, round).made_of(made)], &look, None, &[], 1.0, true)?;
        s.chain.present().ok()?;
        eye.drawn();
        (self.owed, s.busy) = (false, true);
        if self.much.to == 0.0 {
            self.much.to = 1.0;
            crate::log(&format!("menu: glass after {} ms", self.began.elapsed().as_millis()));
        }
        Ok(())
    }
}
