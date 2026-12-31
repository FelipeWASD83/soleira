//! Looks at the programs on a thread of its own and brings back what the dock needs of them, with the icons already drawn in
//! the sizes it asks for.
use crate::ears::{Event, Mouth};
use crate::ink::bake;
use soleira_shell::apps::{self, Census, Window};
use soleira_shell::art::{self, EXPLORER, Kind, Looks, named};
use soleira_shell::glaze::{dressed, over};
use soleira_shell::icon::{self, Icon};
use soleira_shell::parts;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Sender, channel};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::*;

pub const TRASH: &str = "::{645FF040-5081-101B-9F08-00AA002F954E}";

#[derive(Clone, Debug, Default)]
pub struct Ask {
    /// the bar whose buttons tell what is pinned and how many things wait; none when only the windows changed
    pub bar: Option<isize>,
    /// programs that are on the dock with no window: name and file
    pub pins: Vec<(String, Option<String>)>,
    /// sides in pixels, and whether for the light theme
    pub wants: Vec<(u32, bool)>,
    pub accent: [f32; 3],
    pub looks: Looks,
}
#[derive(Clone, Debug)]
pub struct Found {
    pub id: String,
    pub name: String,
    pub file: Option<String>,
    pub color: [f32; 3],
    /// from the one on top down
    pub windows: Vec<Window>,
}
/// What an icon is of, its side in pixels and its theme, and the picture.
pub type Baked = ((String, u32, bool), Vec<u8>);
pub struct Roster {
    pub programs: Vec<Found>,
    /// what is pinned on the bar of Windows, in its order, when that was asked
    pub pinned: Option<Vec<String>>,
    /// how many things wait in each program, when that was asked
    pub counts: Option<HashMap<String, u32>>,
    pub full: bool,
    pub tiles: Vec<Baked>,
}
impl std::fmt::Debug for Roster {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} programs, {} pictures, pinned {:?}, counts {:?}, trash {}", self.programs.len(), self.tiles.len(), self.pinned.as_ref().map(Vec::len), self.counts, self.full)
    }
}

/// The Start button and the button of the rest, drawn here: four rounded tiles, and three dots on a plate.
pub fn drawn(more: bool, accent: [f32; 3]) -> Icon {
    const N: i32 = 256;
    let round = |x: f32, y: f32, c: [f32; 2], h: [f32; 2], r: f32| {
        let q = [(x - c[0]).abs() - h[0] + r, (y - c[1]).abs() - h[1] + r];
        0.5 - ((q[0].max(0.0).powi(2) + q[1].max(0.0).powi(2)).sqrt() + q[0].max(q[1]).min(0.0) - r)
    };
    // away from black: the tiles have to be seen on a dark dock
    let high = accent.iter().fold(0.05f32, |a, b| a.max(*b));
    let base = accent.map(|v| 0.16 + 0.80 * v / high);
    let mut bits = vec![0u8; (N * N * 4) as usize];
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let (mut a, mut k) = (0.0f32, [0.0f32; 3]);
            if more {
                a = round(fx, fy, [128.0, 128.0], [108.0, 108.0], 54.0).clamp(0.0, 1.0) * 0.92;
                k = [0.36, 0.38, 0.42].map(|v| v + 0.10 * (1.0 - fy / N as f32));
                for c in [80.0, 128.0, 176.0] {
                    let dot = round(fx, fy, [c, 128.0], [14.0, 14.0], 14.0).clamp(0.0, 1.0);
                    k = k.map(|v| v + (1.0 - v) * dot);
                    a = a.max(dot);
                }
            } else {
                for (cx, cy, light) in [(74.0, 74.0, 1.0), (182.0, 74.0, 0.86), (74.0, 182.0, 0.80), (182.0, 182.0, 0.66)] {
                    let one = round(fx, fy, [cx, cy], [48.0, 48.0], 20.0).clamp(0.0, 1.0);
                    if one > a {
                        a = one;
                        // light from above, as on everything else of the dock
                        let lift = 0.16 * (1.0 - (fy - (cy - 48.0)) / 96.0).clamp(0.0, 1.0);
                        k = base.map(|v| (v * light + lift).min(1.0));
                    }
                }
            }
            let to = ((y * N + x) * 4) as usize;
            for (i, c) in [2, 1, 0].into_iter().enumerate() {
                bits[to + i] = (k[c] * a * 255.0).round() as u8;
            }
            bits[to + 3] = (a * 255.0).round() as u8;
        }
    }
    Icon { side: N, bits, color: base }
}

/// The Start button with no drawing picked. In glass it is four pale tiles over the color of Windows.
pub fn start_button(accent: [f32; 3], glass: bool) -> Icon {
    if !glass {
        return drawn(false, accent);
    }
    let high = accent.iter().fold(0.05f32, |a, b| a.max(*b));
    let k = accent.map(|v| v / high);
    let hex = |f: &dyn Fn(f32) -> f32| k.iter().fold(0u32, |a, v| a << 8 | (f(*v).clamp(0.0, 1.0) * 255.0).round() as u32);
    // white enough to be glass and not gray
    let mut tiles = drawn(false, [1.0; 3]);
    tiles.bits.chunks_exact_mut(4).for_each(|p| (0..3).for_each(|c| p[c] = (p[3] as f32 * 0.68 + p[c] as f32 * 0.32) as u8));
    Icon { color: k, ..over(&tiles, [hex(&|v| 0.30 + 0.70 * v), hex(&|v| 0.02 + 0.76 * v)]) }
}
/// How one thing of Windows looks with what was picked for it.
pub fn thing(k: Kind, name: Option<&str>, accent: [f32; 3], full: bool, glass: bool) -> Option<Icon> {
    let (key, theirs): (_, fn() -> Option<Icon>) = match k {
        Kind::Start => (":start", || None),
        Kind::Files => (EXPLORER, || icon::of(EXPLORER, None, None)),
        Kind::Trash => (":trash", || icon::of_path(TRASH)),
    };
    match name.and_then(|n| art::draw(k, n, full)) {
        Some(i) => Some(dressed(i, "", None, glass)),
        None if k == Kind::Start => Some(start_button(accent, glass)),
        None => theirs().map(|i| dressed(i, key, None, glass)),
    }
}

/// All that one thing may look like, the one of Windows first, drawn in one size.
pub fn gallery(k: Kind, side: u32, light: bool, accent: [f32; 3], full: bool, glass: bool) -> Vec<(Option<&'static str>, Vec<u8>)> {
    std::iter::once(None).chain(k.drawings().iter().copied().map(Some)).filter_map(|n| Some((n, bake(&thing(k, n, accent, full, glass)?, side, light)))).collect()
}

struct Room {
    census: Census,
    names: HashMap<String, String>,
    icons: HashMap<String, Icon>,
    sent: HashSet<(String, u32, bool)>,
    accent: [f32; 3],
}
impl Room {
    fn look(&mut self, a: Ask) -> Roster {
        let mut programs: Vec<Found> = vec![];
        for w in self.census.look() {
            match programs.iter_mut().find(|p| p.id == w.id) {
                Some(p) => p.windows.push(w),
                None => programs.push(Found { id: w.id.clone(), name: String::new(), file: apps::file_of(apps::process_of(w.hwnd)), color: [1.0; 3], windows: vec![w] }),
            }
        }
        for (id, file) in &a.pins {
            if !programs.iter().any(|p| p.id == *id) {
                programs.push(Found { id: id.clone(), name: String::new(), file: file.clone(), color: [1.0; 3], windows: vec![] });
            }
        }
        let (mut pinned, mut counts) = (None, None);
        if let Some(bar) = a.bar
            && let Ok(said) = parts::said(HWND(bar as _))
        {
            let ids: Vec<String> = said.iter().map(|b| b.id.clone()).collect();
            let list = apps::pinned(&ids);
            // a program that was pinned and has no window yet
            for id in &list {
                if !programs.iter().any(|p| p.id == *id) {
                    programs.push(Found { id: id.clone(), name: String::new(), file: None, color: [1.0; 3], windows: vec![] });
                }
            }
            pinned = Some(list);
            counts = Some(said.into_iter().filter_map(|b| Some((b.id, b.count?))).collect());
        }
        if a.accent != self.accent {
            self.accent = a.accent;
            self.icons.retain(|k, _| !k.starts_with(":start"));
            self.sent.retain(|k| !k.0.starts_with(":start"));
        }
        let full = apps::trash() > 0;
        let mut tiles = vec![];
        let mut bake_all = |id: &str, i: &Icon, sent: &mut HashSet<(String, u32, bool)>| {
            for (side, light) in &a.wants {
                let key = (id.to_string(), *side, *light);
                if sent.insert(key.clone()) {
                    tiles.push((key, bake(i, *side, *light)));
                }
            }
        };
        let glass = a.looks.glass;
        let of = |k: Kind| thing(k, a.looks.get(k), a.accent, full, glass);
        for (name, more) in [(":start", false), (":more", true)] {
            let name = named(name, &a.looks);
            let i = self.icons.entry(name.clone()).or_insert_with(|| (if more { None } else { of(Kind::Start) }).unwrap_or_else(|| dressed(drawn(more, a.accent), "", None, glass)));
            bake_all(&name, i, &mut self.sent);
        }
        let bin = named(if full { ":trash-full" } else { ":trash" }, &a.looks);
        if !self.icons.contains_key(&bin)
            && let Some(i) = of(Kind::Trash)
        {
            self.icons.insert(bin.clone(), i);
        }
        if let Some(i) = self.icons.get(&bin) {
            bake_all(&bin, i, &mut self.sent);
        }
        programs.retain_mut(|p| {
            let key = named(&p.id, &a.looks);
            if !self.icons.contains_key(&key) {
                let i = if p.id.eq_ignore_ascii_case(EXPLORER) { of(Kind::Files) } else { None };
                match i.or_else(|| Some(dressed(icon::of(&p.id, p.file.as_deref(), p.windows.first().map(|w| w.hwnd))?, &p.id, p.file.as_deref(), glass))) {
                    Some(i) => {
                        self.icons.insert(key.clone(), i);
                    }
                    // pinned, and not on this computer any more
                    None if p.windows.is_empty() => return false,
                    None => {
                        self.icons.insert(key.clone(), drawn(true, a.accent));
                    }
                }
            }
            if p.windows.is_empty() && !self.names.contains_key(&p.id) && apps::name(&p.id, p.file.as_deref()).is_none() {
                return false;
            }
            let title = p.windows.first().map(|w| w.title.clone()).unwrap_or_default();
            p.name = self.names.entry(p.id.clone()).or_insert_with(|| apps::name(&p.id, p.file.as_deref()).unwrap_or(title)).clone();
            let i = &self.icons[&key];
            p.color = i.color;
            bake_all(&key, i, &mut self.sent);
            true
        });
        Roster { programs, pinned, counts, full, tiles }
    }
}

/// The thread. Several questions that wait become one.
pub fn start(mouth: Mouth) -> Sender<Ask> {
    let (to, from) = channel::<Ask>();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let mut room = Room { census: Census::new(), names: HashMap::new(), icons: HashMap::new(), sent: HashSet::new(), accent: [-1.0; 3] };
        while let Ok(mut a) = from.recv() {
            while let Ok(more) = from.try_recv() {
                a = Ask { bar: more.bar.or(a.bar), ..more };
            }
            mouth.say(Event::Roster(Box::new(room.look(a))));
        }
    });
    to
}
