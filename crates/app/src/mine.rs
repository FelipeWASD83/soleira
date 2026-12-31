//! The styles of the person. Each one is the whole thing: every monitor, what happens in each situation, the colors and the
//! drawings of the dock. The ready ones are never written over: changing one makes a copy, here.
use crate::config::{Config, Look, name_of, style_named};
use crate::scene::Scene;
use crate::style::Style;
use crate::words::Lang;
use serde::{Deserialize, Serialize};
use soleira_glass::monitor::Monitor;
use std::collections::BTreeMap;

const MOST: usize = 80;
const LONGEST: usize = 40;
/// A file from somebody else: more than this is not a style.
pub const BIGGEST: u64 = 256 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Mine {
    pub id: u32,
    pub name: String,
    /// made by itself when a ready one was changed: what is changed goes on being kept in it while it is worn
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub draft: bool,
    pub same: bool,
    pub places: Vec<Place>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub icons: BTreeMap<String, String>,
}
/// What one monitor wears in it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub main: bool,
    pub look: Look,
}

/// Something that can be worn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pick {
    Ready(Style),
    Mine(u32),
}
impl std::fmt::Display for Pick {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Pick::Ready(s) => f.write_str(&name_of(*s)),
            Pick::Mine(id) => write!(f, "mine-{id}"),
        }
    }
}
impl std::str::FromStr for Pick {
    type Err = ();
    fn from_str(s: &str) -> Result<Pick, ()> {
        match s.strip_prefix("mine-") {
            Some(n) => n.parse().map(Pick::Mine).map_err(|_| ()),
            None => style_named(s).map(Pick::Ready).ok_or(()),
        }
    }
}

impl Look {
    fn is_ready(&self) -> bool {
        self.adjusted().untouched() && !self.when.contains_key(&name_of(self.style))
    }
    /// Only what this style needs, in the order in which two of them can be compared.
    fn alone(&self) -> Look {
        let mut keep = vec![self.style];
        if let Some(w) = self.when.get(&name_of(self.style)) {
            keep.extend([Scene::Window, Scene::Panel].iter().filter_map(|s| w.of(*s)));
        }
        let keep: Vec<String> = keep.into_iter().map(name_of).collect();
        let mut l = self.clone().sane();
        l.adjust.retain(|k, a| keep.contains(k) && !a.untouched());
        l.when.retain(|k, _| *k == keep[0]);
        (l.label, l.model) = (String::new(), self.model);
        l
    }
    fn sane(mut self) -> Look {
        self.adjust.retain(|k, _| style_named(k).is_some());
        self.adjust.values_mut().for_each(|a| *a = a.sane());
        self.when.retain(|k, _| style_named(k).is_some());
        self.label = clean(&self.label);
        self
    }
}

fn clean(name: &str) -> String {
    let s: String = name.chars().filter(|c| !c.is_control()).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LONGEST).collect()
}

impl Mine {
    pub fn sane(mut self) -> Mine {
        self.name = clean(&self.name);
        self.places.truncate(8);
        self.places = self.places.into_iter().map(|p| Place { id: p.id.chars().take(512).collect(), look: p.look.sane(), ..p }).collect();
        self.icons.retain(|k, v| k.len() < 20 && v.len() < 20);
        self
    }
    /// What it has for a monitor: the one it was made with, one of the same model, one with the same part, or any.
    pub fn of(&self, m: &Monitor) -> Option<&Look> {
        let p = &self.places;
        p.iter().find(|x| x.id == m.id).or_else(|| p.iter().find(|x| x.look.model != 0 && x.look.model == m.model)).or_else(|| p.iter().find(|x| x.main == m.main)).or(p.first()).map(|x| &x.look)
    }
    /// For the file that goes to somebody else. The path of a monitor is nobody's business.
    pub fn export(&self) -> String {
        let mut m = self.clone();
        m.draft = false;
        m.id = 0;
        m.places.iter_mut().for_each(|p| p.id.clear());
        let mut v = serde_json::to_value(&m).unwrap_or_default();
        v["soleira"] = 1.into();
        serde_json::to_string_pretty(&v).unwrap_or_default()
    }
}

/// Reads a file of a style. It is only data: values out of the limits are corrected, and nothing in it runs.
pub fn import(text: &str) -> Option<Mine> {
    let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    v.get("soleira")?.as_u64()?;
    let m = serde_json::from_value::<Mine>(v).ok()?.sane();
    (!m.places.is_empty()).then_some(Mine { draft: false, ..m })
}

impl Config {
    pub(crate) fn tidy(&mut self) {
        self.mine.truncate(MOST);
        let mut seen = std::collections::HashSet::new();
        self.mine.retain(|m| m.id != 0 && !m.places.is_empty() && seen.insert(m.id));
        self.mine = std::mem::take(&mut self.mine).into_iter().map(Mine::sane).collect();
        let known = |c: &Config, s: &str| s.parse().is_ok_and(|p| match p {
            Pick::Mine(id) => c.mine.iter().any(|m| m.id == id),
            _ => true,
        });
        let mut once = std::collections::HashSet::new();
        let stars = std::mem::take(&mut self.favorites);
        self.favorites = stars.into_iter().filter(|s| known(self, s) && once.insert(s.clone())).collect();
        let keys = std::mem::take(&mut self.keys);
        self.keys = keys.into_iter().filter(|(s, k)| (s == crate::keys::NEXT || known(self, s)) && k.vk != 0 && k.vk < 0xff).collect();
        self.worn = self.worn.filter(|id| self.mine.iter().any(|m| m.id == *id));
    }

    pub fn my(&self, id: u32) -> Option<&Mine> {
        self.mine.iter().find(|m| m.id == id)
    }
    pub fn called(&self, p: Pick, l: Lang) -> String {
        match p {
            Pick::Ready(s) => l.style(s).into(),
            Pick::Mine(id) => self.my(id).map_or(String::new(), |m| m.name.clone()),
        }
    }
    /// A name nobody has yet: the ready ones count too.
    pub fn free_name(&self, name: &str, l: Lang) -> String {
        let name = Some(clean(name)).filter(|n| !n.is_empty()).unwrap_or_else(|| l.my_style().into());
        let taken = |n: &str| self.mine.iter().map(|m| m.name.to_lowercase()).chain(Style::ALL.iter().map(|s| l.style(*s).to_lowercase())).any(|x| x == n.to_lowercase());
        if !taken(&name) {
            return name;
        }
        // `Night 2` goes on as `Night 3`, and not as `Night 2 2`
        let stem = match name.rsplit_once(' ') {
            Some((s, n)) if n.parse::<u32>().is_ok() => s.to_string(),
            _ => name.clone(),
        };
        let stem: String = stem.chars().take(LONGEST - 4).collect();
        (2..).map(|n| format!("{stem} {n}")).find(|n| !taken(n)).unwrap()
    }

    /// What is worn now, as one thing.
    fn whole(&self, here: &[Monitor]) -> (bool, Vec<Place>, BTreeMap<String, String>) {
        let places = here.iter().filter_map(|m| Some(Place { id: m.id.clone(), main: m.main, look: self.monitors.get(&m.id)?.alone() })).collect();
        (self.same, places, self.dock.looks.clone())
    }
    fn put(&mut self, id: u32, here: &[Monitor]) {
        let (same, places, icons) = self.whole(here);
        if let Some(m) = self.mine.iter_mut().find(|m| m.id == id) {
            // a monitor that is not plugged in now keeps what it had there
            let mut away: Vec<Place> = std::mem::take(&mut m.places).into_iter().filter(|p| !p.id.is_empty() && !here.iter().any(|x| x.id == p.id)).collect();
            (m.same, m.places, m.icons) = (same, places, icons);
            m.places.append(&mut away);
        }
    }
    fn add(&mut self, mut m: Mine) -> Option<u32> {
        if self.mine.len() >= MOST {
            return None;
        }
        m.id = self.mine.iter().map(|x| x.id).max().unwrap_or(0) + 1;
        self.mine.push(m);
        self.mine.last().map(|m| m.id)
    }

    /// The style of the person that is on has something that was not kept in it.
    pub fn changed(&self, here: &[Monitor]) -> bool {
        let Some(m) = self.worn.and_then(|id| self.my(id)) else { return false };
        let (same, places, icons) = self.whole(here);
        // with one look for all, what the others keep for later does not show
        let seen = |p: &Place| !same || p.main;
        same != m.same || icons != m.icons || here.iter().zip(&places).any(|(h, p)| seen(p) && m.of(h).is_none_or(|l| Look { model: 0, ..l.alone() } != Look { model: 0, ..p.look.clone() }))
    }
    /// The monitors whose look decides what is seen.
    fn seen<'a>(&self, here: &'a [Monitor]) -> Vec<&'a Monitor> {
        here.iter().filter(|m| !self.same || m.main).collect()
    }
    fn all_ready(&self, here: &[Monitor]) -> bool {
        self.seen(here).iter().all(|m| self.monitors.get(&m.id).is_none_or(Look::is_ready))
    }

    /// Wears something. A ready style goes on one monitor, or on all of them without `on`; one of the person is for all.
    pub fn wear(&mut self, p: Pick, on: Option<&str>, here: &[Monitor]) {
        here.iter().for_each(|m| {
            self.look_of(m, here);
        });
        match p {
            Pick::Ready(s) => {
                let main = here.iter().find(|m| m.main).map(|m| m.id.clone());
                let on = if self.same { main.as_deref() } else { on };
                for (_, l) in self.monitors.iter_mut().filter(|(id, _)| here.iter().any(|m| m.id == **id) && on.is_none_or(|o| o == *id)) {
                    l.style = s;
                    l.adjust.remove(&name_of(s));
                    l.when.remove(&name_of(s));
                }
                if self.all_ready(here) {
                    self.worn = None;
                } else if let Some(id) = self.worn.filter(|id| self.my(*id).is_some_and(|m| m.draft)) {
                    self.put(id, here);
                }
            }
            Pick::Mine(id) => {
                let Some(m) = self.my(id).cloned() else { return };
                for h in here {
                    if let (Some(from), Some(to)) = (m.of(h), self.monitors.get_mut(&h.id)) {
                        let from = from.alone();
                        (to.style, to.steady) = (from.style, from.steady);
                        to.when.remove(&name_of(from.style));
                        to.adjust.remove(&name_of(from.style));
                        to.adjust.extend(from.adjust);
                        to.when.extend(from.when);
                    }
                }
                (self.same, self.dock.looks, self.worn) = (m.same, m.icons, Some(id));
            }
        }
    }

    /// Changes something in what is worn. Over a ready style that makes a copy, and the ready one stays as it was made.
    pub fn tweak(&mut self, here: &[Monitor], l: Lang, f: impl FnOnce(&mut Config)) {
        here.iter().for_each(|m| {
            self.look_of(m, here);
        });
        f(self);
        match self.worn.and_then(|id| self.my(id)).map(|m| (m.id, m.draft)) {
            Some((id, true)) if self.all_ready(here) => {
                // everything went back to how it was made: the copy has nothing to keep
                self.forget(id);
            }
            Some((id, true)) => self.put(id, here),
            Some(_) => {}
            None if !self.all_ready(here) => {
                let of = self.seen(here).into_iter().filter_map(|m| self.monitors.get(&m.id)).find(|k| !k.is_ready()).map(|k| k.style).unwrap_or_default();
                let name = self.free_name(l.style(of), l);
                self.worn = self.add(Mine { name, draft: true, ..Default::default() });
                if let Some(id) = self.worn {
                    self.put(id, here);
                }
            }
            None => {}
        }
    }

    /// A ready style that was changed somewhere else, by an order or by a version from before this, gets its copy too.
    pub fn adopt(&mut self, here: &[Monitor], l: Lang) {
        if self.worn.is_none() && !self.preview && !here.is_empty() && !self.all_ready(here) {
            self.tweak(here, l, |_| {});
        }
    }

    /// Keeps what is worn now with a name.
    pub fn keep(&mut self, name: &str, here: &[Monitor], l: Lang) -> Option<u32> {
        let name = self.free_name(name, l);
        let id = self.add(Mine { name, ..Default::default() })?;
        self.put(id, here);
        self.worn = Some(id);
        Some(id)
    }
    /// What is worn now takes the place of what was in it.
    pub fn renew(&mut self, id: u32, here: &[Monitor]) {
        self.put(id, here);
        if let Some(m) = self.mine.iter_mut().find(|m| m.id == id) {
            m.draft = false;
            self.worn = Some(id);
        }
    }
    pub fn rename(&mut self, id: u32, name: &str, l: Lang) {
        let Some(i) = self.mine.iter().position(|m| m.id == id) else { return };
        if clean(name).is_empty() {
            return;
        }
        // its own name is not taken
        let old = std::mem::take(&mut self.mine[i].name);
        let new = self.free_name(name, l);
        self.mine[i].draft &= new == old;
        self.mine[i].name = new;
    }
    pub fn copy(&mut self, id: u32, l: Lang) -> Option<u32> {
        let m = self.my(id)?.clone();
        let name = self.free_name(&m.name, l);
        self.add(Mine { name, draft: false, ..m })
    }
    /// What is worn stays on; only the style goes.
    pub fn forget(&mut self, id: u32) {
        self.mine.retain(|m| m.id != id);
        self.favorites.retain(|f| *f != Pick::Mine(id).to_string());
        self.keys.remove(&Pick::Mine(id).to_string());
        self.worn = self.worn.filter(|w| *w != id);
    }
    pub fn bring(&mut self, m: Mine, l: Lang) -> Option<u32> {
        let name = self.free_name(&m.name, l);
        self.add(Mine { name, ..m })
    }

    pub fn is_favorite(&self, p: Pick) -> bool {
        self.favorites.contains(&p.to_string())
    }
    pub fn favor(&mut self, p: Pick, on: bool) {
        self.favorites.retain(|f| *f != p.to_string());
        if on {
            self.favorites.push(p.to_string());
        }
    }
    /// What is worn on a monitor, as something that could be picked. Nothing when it was changed.
    pub fn worn_on(&self, m: &Monitor, here: &[Monitor]) -> Option<Pick> {
        if let Some(id) = self.worn {
            return Some(Pick::Mine(id));
        }
        let of = if self.same { here.iter().find(|x| x.main).unwrap_or(m) } else { m };
        self.monitors.get(&of.id).filter(|l| l.is_ready()).map(|l| Pick::Ready(l.style))
    }
    /// The favorite after the one that is on.
    pub fn next(&self, now: Option<Pick>) -> Option<Pick> {
        let all: Vec<Pick> = self.favorites.iter().filter_map(|s| s.parse().ok()).collect();
        let at = now.and_then(|n| all.iter().position(|p| *p == n)).map_or(0, |i| i + 1);
        all.get(at % all.len().max(1)).copied()
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::keys::Key;
    use crate::style::{Adjust, Color};

    const L: Lang = Lang::Pt;
    fn monitor(id: &str, model: u32, main: bool) -> Monitor {
        Monitor { handle: Default::default(), name: id.into(), id: id.into(), model, label: id.into(), main, rect: Default::default(), work: Default::default(), scale: 1.0, hertz: 60.0, adapter: None, luid: Default::default(), hdr: false, white: 1.0, peak: 0.0 }
    }
    fn two() -> [Monitor; 2] {
        [monitor("A", 1, true), monitor("B", 2, false)]
    }
    fn paint(c: &mut Config, here: &[Monitor], id: &str, opacity: f32) {
        c.tweak(here, L, |c| c.monitors.get_mut(id).unwrap().change(|a| a.opacity = Some(opacity)));
    }

    #[test]
    fn changing_a_ready_style_makes_a_copy_and_leaves_it_as_it_was() {
        let (mut c, here) = (Config::default(), two());
        c.wear(Pick::Ready(Style::Color), Some("A"), &here);
        assert_eq!((c.worn, c.mine.len()), (None, 0));
        paint(&mut c, &here, "A", 0.5);
        paint(&mut c, &here, "A", 0.6);
        assert_eq!((c.mine.len(), c.mine[0].name.as_str(), c.mine[0].draft, c.changed(&here)), (1, "Cor 2", true, false));
        assert_eq!(c.mine[0].of(&here[0]).unwrap().adjusted().opacity, Some(0.6));
        // another ready one on the other monitor goes into the copy, because this one is still changed
        c.wear(Pick::Ready(Style::Transparent), Some("B"), &here);
        assert_eq!(c.mine[0].of(&here[1]).unwrap().style, Style::Transparent);
        // the ready one is what it always was
        c.wear(Pick::Ready(Style::Color), Some("A"), &here);
        assert!(c.monitors["A"].adjusted().untouched() && c.worn.is_none() && c.mine.len() == 1);
        c.wear(Pick::Mine(1), None, &here);
        assert_eq!((c.monitors["A"].adjusted().opacity, c.monitors["B"].style, c.worn), (Some(0.6), Style::Transparent, Some(1)));
        // back to how it was made: nothing left to keep
        c.tweak(&here, L, |c| c.monitors.get_mut("A").unwrap().change(|a| *a = Adjust::default()));
        assert!(c.mine.is_empty() && c.worn.is_none());
    }

    #[test]
    fn one_that_was_kept_changes_only_when_the_person_says_so() {
        let (mut c, here) = (Config::default(), two());
        c.wear(Pick::Ready(Style::DockGlass), Some("A"), &here);
        let id = c.keep("  Noite\n azul ", &here, L).unwrap();
        assert_eq!((c.my(id).unwrap().name.as_str(), c.changed(&here)), ("Noite azul", false));
        paint(&mut c, &here, "B", 0.3);
        assert!(c.changed(&here) && c.mine.len() == 1);
        c.renew(id, &here);
        assert!(!c.changed(&here));
        // the same name twice, in any case, and the names of the ready ones
        assert_eq!(c.my(c.clone().keep("noite AZUL", &here, L).unwrap()), None);
        let b = c.keep("noite AZUL", &here, L).unwrap();
        assert_eq!(c.my(b).unwrap().name, "noite AZUL 2");
        let d = c.copy(b, L).unwrap();
        assert_eq!(c.my(d).unwrap().name, "noite AZUL 3");
        assert_eq!(c.free_name("Fosco", L), "Fosco 2");
        assert_eq!(c.free_name(" \t", L), L.my_style());
        c.rename(b, "Noite azul", L);
        assert_eq!(c.my(b).unwrap().name, "Noite azul 2");
        c.rename(b, "Noite azul 2", L);
        assert_eq!(c.my(b).unwrap().name, "Noite azul 2");
        c.rename(b, "", L);
        assert_eq!(c.my(b).unwrap().name, "Noite azul 2");
        assert_eq!(c.free_name(&"x".repeat(500), L).chars().count(), LONGEST);
    }

    #[test]
    fn favorites_go_around_and_what_is_gone_leaves_nothing_behind() {
        let (mut c, here) = (Config::default(), two());
        c.wear(Pick::Ready(Style::Frosted), None, &here);
        assert_eq!(c.next(c.worn_on(&here[0], &here)), None);
        let id = c.keep("Minha", &here, L).unwrap();
        for p in [Pick::Ready(Style::Frosted), Pick::Mine(id), Pick::Ready(Style::DockGlass)] {
            c.favor(p, true);
        }
        c.keys.insert(Pick::Mine(id).to_string(), Key { mods: 3, vk: 57 });
        assert_eq!(c.next(c.worn_on(&here[0], &here)), Some(Pick::Ready(Style::DockGlass)));
        assert_eq!(c.next(Some(Pick::Ready(Style::DockGlass))), Some(Pick::Ready(Style::Frosted)));
        assert_eq!(c.next(Some(Pick::Ready(Style::Color))), Some(Pick::Ready(Style::Frosted)));
        c.forget(id);
        assert!(c.worn.is_none() && c.keys.is_empty() && c.favorites.len() == 2);
    }

    #[test]
    fn a_style_goes_to_another_computer_and_comes_back() {
        let (mut c, here) = (Config::default(), two());
        c.wear(Pick::Ready(Style::FloatingGlass), Some("A"), &here);
        paint(&mut c, &here, "A", 0.7);
        c.wear(Pick::Ready(Style::Color), Some("B"), &here);
        let text = c.my(c.worn.unwrap()).unwrap().export();
        assert!(!text.contains("\"id\": \"A\""));
        let m = import(&text).unwrap();
        // other monitors: the main one is still the main one
        let (mut other, there) = (Config::default(), [monitor("X", 8, false), monitor("Y", 9, true)]);
        let id = other.bring(m, L).unwrap();
        other.wear(Pick::Mine(id), None, &there);
        assert_eq!((other.monitors["Y"].style, other.monitors["Y"].adjusted().opacity, other.monitors["X"].style), (Style::FloatingGlass, Some(0.7), Style::Color));
        assert!(!other.changed(&there));
    }

    #[test]
    fn a_file_from_somebody_else_is_only_data() {
        for bad in ["", "{", "[]", "null", "{\"name\":\"x\"}", "{\"soleira\":1}", "{\"soleira\":1,\"places\":\"all\"}", "{\"soleira\":1,\"places\":[]}", "MZ\u{90}"] {
            assert_eq!(import(bad), None, "{bad}");
        }
        let long = "n".repeat(9000);
        let m = import(&format!(r##"{{"soleira":1,"id":7,"draft":true,"name":"a\u0007b {long}","run":"calc.exe","icons":{{"start":"..\\..\\evil.exe.and.more"}},"places":[{{"main":true,"look":{{"style":"cube","adjust":{{"color":{{"opacity":-5,"blur":1e30,"corners":900,"height":null,"color":"#12"}},"../x":{{}}}}}}}}]}}"##)).unwrap();
        let a = m.places[0].look.adjust["color"];
        assert_eq!((a.opacity, a.blur, a.corners, a.height, a.color), (Some(0.1), Some(30.0), Some(40.0), None, Some(Color::Windows)));
        assert!(m.places[0].look.adjust.len() == 1 && m.places[0].look.style == Style::Frosted && m.icons.is_empty() && !m.draft);
        assert!(m.name.chars().count() == LONGEST && m.name.starts_with("ab nnn"));
        // and a config that points to what does not exist
        let mut c: Config = serde_json::from_str(r#"{"worn":9,"favorites":["mine-3","frosted","frosted","cube"],"keys":{"mine-3":{"mods":3,"vk":57},"next":{"mods":3,"vk":0},"frosted":{"mods":3,"vk":57}},"mine":[{"id":0},{"id":4,"places":[{}]},{"id":4,"places":[{}]}]}"#).unwrap();
        c.tidy();
        assert_eq!((c.worn, c.favorites.len(), c.keys.len(), c.mine.len()), (None, 1, 1, 1));
    }
}
