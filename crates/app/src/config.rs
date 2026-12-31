//! What the person chose, in `~\.soleira\config.json`. Everything in it is data: a value out of the limits is corrected,
//! a file that cannot be read is put aside, and the program always starts.
use crate::keys::Key;
use crate::mine::Mine;
use crate::scene::{Scene, When};
use crate::style::{Adjust, Style};
use serde::{Deserialize, Serialize};
use soleira_glass::monitor::Monitor;
use soleira_shell::art::{Kind, Looks};
use soleira_shell::tap::Thing;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    /// auto, pt or en
    pub lang: String,
    /// the taskbar is dressed; off leaves the one of Windows
    pub on: bool,
    /// every monitor wears what the main one wears
    pub same: bool,
    /// by the identity of each monitor, not by its order
    pub monitors: BTreeMap<String, Look>,
    /// builds of Windows where it already ran for a while without the Explorer falling
    pub proven: Vec<String>,
    pub dock: Docks,
    pub start: Start,
    pub corner: Clock,
    /// why it turned itself off, until it is turned on again
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brake: Option<Brake>,
    /// the styles of the person, and the one that is on
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mine: Vec<Mine>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worn: Option<u32>,
    /// names of styles, in the order they go around
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub favorites: Vec<String>,
    /// by the name of a style, or `next` for the next favorite
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub keys: BTreeMap<String, Key>,
    /// looks for a new version by itself when the window opens, once a day at most
    pub updates: bool,
    /// only being tried by the window: it is never written
    #[serde(skip)]
    pub preview: bool,
}
/// The corner of the clock, on every bar.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Clock {
    /// names of the parts that nobody wants to see
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hide: Vec<String>,
}
impl Clock {
    pub fn shows(&self, t: Thing) -> bool {
        !self.hide.iter().any(|h| h == t.name())
    }
    pub fn show(&mut self, t: Thing, on: bool) {
        self.hide.retain(|h| h != t.name());
        if !on {
            self.hide.push(t.name().into());
        }
    }
    pub fn hidden(&self) -> u32 {
        Thing::ALL.into_iter().filter(|t| !self.shows(*t)).fold(0, |all, t| all | t.bit())
    }
    /// Something in it has two lines: the time over the date, or the language over its keyboard.
    pub fn two(&self) -> bool {
        self.shows(Thing::Clock) && self.shows(Thing::Date) || self.shows(Thing::Keyboard)
    }
}
/// The Start menu.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Start {
    /// the dock opens the one of ours
    pub own: bool,
    /// and the key of Windows too
    pub key: bool,
    /// ours is of glass, where the dock is
    pub glass: bool,
}
impl Default for Start {
    fn default() -> Start {
        Start { own: true, key: true, glass: true }
    }
}
/// What all the docks share.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Docks {
    /// the programs that stay; none until they are copied from the bar of Windows, once
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pins: Option<Vec<Pin>>,
    /// hides itself; without a choice it does what the bar of Windows does
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hide: Option<bool>,
    /// stays over the windows, and goes away while one of them fills the monitor; without a choice it does
    #[serde(skip_serializing_if = "Option::is_none")]
    pub over: Option<bool>,
    /// and then it only goes away when it is in the way of something
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub only_covering: bool,
    /// how the bar of Windows was before that choice, to go back to when the dock leaves
    #[serde(skip_serializing_if = "Option::is_none")]
    pub was_hiding: Option<bool>,
    /// drawings of ours in the place of icons of Windows: what it is, and which drawing
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub looks: BTreeMap<String, String>,
    /// every icon drawn again in glass; without a choice they are
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glass: Option<bool>,
}
impl Docks {
    pub fn over(&self) -> bool {
        self.over != Some(false) && self.hide != Some(true)
    }
    /// The drawings that were picked, of the ones that exist.
    pub fn looks(&self) -> Looks {
        let of = Kind::ALL.into_iter().filter_map(|k| Some((k, k.drawings().iter().copied().find(|d| Some(*d) == self.looks.get(k.name()).map(String::as_str))?))).collect();
        Looks { of, glass: self.glass != Some(false) }
    }
    /// None goes back to the one of Windows.
    pub fn wear(&mut self, k: Kind, name: Option<&str>) {
        match name.filter(|n| k.drawings().contains(n)) {
            Some(n) => self.looks.insert(k.name().into(), n.into()),
            None => self.looks.remove(k.name()),
        };
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pin {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Brake {
    /// the Explorer fell twice in a few minutes
    Falls,
    /// it fell once, in a build of Windows nobody checked yet
    NewWindows,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Look {
    pub label: String,
    pub model: u32,
    #[serde(deserialize_with = "known_style")]
    pub style: Style,
    /// what was changed in each style, so that going back to one finds it as it was left
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub adjust: BTreeMap<String, Adjust>,
    /// it stays the same whatever the person is doing
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub steady: bool,
    /// what each style becomes in each scene, when it was not left to the program
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub when: BTreeMap<String, When>,
}

fn known_style<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Style, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).unwrap_or_default())
}
/// The name of a style in the file and in commands.
pub fn name_of(s: Style) -> String {
    serde_json::to_value(s).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}
pub fn style_named(s: &str) -> Option<Style> {
    serde_json::from_value(serde_json::Value::String(s.into())).ok()
}

impl Default for Config {
    fn default() -> Config {
        Config { lang: "auto".into(), on: true, same: false, monitors: BTreeMap::new(), proven: vec![], dock: Docks::default(), start: Start::default(), corner: Clock::default(), brake: None, mine: vec![], worn: None, favorites: vec![], keys: BTreeMap::new(), updates: true, preview: false }
    }
}

impl Look {
    pub fn adjusted(&self) -> Adjust {
        self.adjust.get(&name_of(self.style)).copied().unwrap_or_default().sane()
    }
    pub fn change(&mut self, f: impl FnOnce(&mut Adjust)) {
        let mut a = self.adjusted();
        f(&mut a);
        let a = a.sane();
        if a.untouched() {
            self.adjust.remove(&name_of(self.style));
        } else {
            self.adjust.insert(name_of(self.style), a);
        }
    }
    /// What this style becomes in a scene; None leaves it to the program.
    pub fn choose(&mut self, scene: Scene, to: Option<Style>) {
        let w = self.when.entry(name_of(self.style)).or_default();
        w.set(scene, to);
        if *w == When::default() {
            self.when.remove(&name_of(self.style));
        }
    }
}

impl Config {
    pub fn folder() -> PathBuf {
        PathBuf::from(std::env::var_os("SOLEIRA_HOME").or_else(|| std::env::var_os("USERPROFILE")).unwrap_or_default()).join(".soleira")
    }
    pub fn load() -> Config {
        Config::read(&Config::folder().join("config.json"))
    }
    pub fn read(file: &Path) -> Config {
        let Ok(text) = std::fs::read_to_string(file) else { return Config::default() };
        let mut c = serde_json::from_str::<Config>(text.trim_start_matches('\u{feff}')).unwrap_or_else(|_| {
            // kept, so that nothing of the person is lost, and the copy from before takes its place
            let _ = std::fs::rename(file, file.with_extension("broken.json"));
            std::fs::read_to_string(file.with_extension("before.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
        });
        c.monitors.values_mut().for_each(|l| l.adjust.values_mut().for_each(|a| *a = a.sane()));
        c.proven.truncate(40);
        c.corner.hide.retain(|h| Thing::ALL.iter().any(|t| t.name() == h));
        c.tidy();
        if let Some(p) = &mut c.dock.pins {
            let mut seen = std::collections::HashSet::new();
            p.retain(|p| !p.id.is_empty() && p.id.len() < 1024 && seen.insert(p.id.clone()));
            p.truncate(200);
        }
        c
    }
    pub fn save(&self) {
        if self.preview {
            return;
        }
        let _ = std::fs::create_dir_all(Config::folder());
        self.write(&Config::folder().join("config.json"));
    }
    /// Never half a file: it is written beside and then takes the place of the old one, which stays as a copy.
    pub fn write(&self, file: &Path) {
        let Ok(text) = serde_json::to_string_pretty(self) else { return };
        if std::fs::read_to_string(file).is_ok_and(|t| t == text) {
            return;
        }
        let new = file.with_extension(format!("{}.new", std::process::id()));
        if std::fs::write(&new, text).is_ok() {
            let _ = std::fs::copy(file, file.with_extension("before.json"));
            let _ = std::fs::rename(&new, file);
        }
    }

    /// Finds the look of a monitor, or gives it one. A monitor that moved to another port has another path but the same
    /// maker and product: when only one of that model is missing, it is that one.
    pub fn look_of(&mut self, m: &Monitor, here: &[Monitor]) -> Look {
        if self.same
            && let Some(main) = here.iter().find(|x| x.main)
            && main.id != m.id
        {
            let of_main = self.look_of(main, here);
            // it keeps its own, for when they stop being the same
            self.own_look(m, here);
            return of_main;
        }
        self.own_look(m, here)
    }
    fn own_look(&mut self, m: &Monitor, here: &[Monitor]) -> Look {
        if !self.monitors.contains_key(&m.id) {
            let moved: Vec<String> = self.monitors.iter().filter(|(id, l)| l.model != 0 && l.model == m.model && !here.iter().any(|x| x.id == **id)).map(|x| x.0.clone()).collect();
            let look = match &moved[..] {
                [one] => self.monitors.remove(one).unwrap(),
                // the first time, the main monitor wears the dock of glass; any other starts discreet
                _ => Look { style: if m.main && self.monitors.is_empty() { Style::DockGlass } else { Style::Frosted }, ..Default::default() },
            };
            self.monitors.insert(m.id.clone(), look);
        }
        let l = self.monitors.get_mut(&m.id).unwrap();
        l.model = m.model;
        l.label = m.label.clone();
        l.clone()
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn monitor(id: &str, model: u32, main: bool) -> Monitor {
        Monitor { handle: Default::default(), name: id.into(), id: id.into(), model, label: id.into(), main, rect: Default::default(), work: Default::default(), scale: 1.0, hertz: 60.0, adapter: None, luid: Default::default(), hdr: false, white: 1.0, peak: 0.0 }
    }

    #[test]
    fn a_monitor_is_known_by_who_it_is() {
        let mut c = Config::default();
        let (a, b) = (monitor("A", 1, true), monitor("B", 2, false));
        let both = [a.clone(), b.clone()];
        assert_eq!((c.look_of(&a, &both).style, c.look_of(&b, &both).style), (Style::DockGlass, Style::Frosted));
        c.monitors.get_mut("B").unwrap().style = Style::Color;
        // B alone, now the main one, and A back: nothing is shuffled
        let alone = Monitor { main: true, ..b.clone() };
        assert_eq!(c.look_of(&alone, &[alone.clone()]).style, Style::Color);
        let swapped = [Monitor { main: false, ..a.clone() }, alone.clone()];
        assert_eq!(c.look_of(&swapped[0], &swapped).style, Style::DockGlass);
        // B in another port
        let moved = monitor("B2", 2, false);
        let now = [a.clone(), moved.clone()];
        assert_eq!(c.look_of(&moved, &now).style, Style::Color);
        assert!(!c.monitors.contains_key("B"));
        // one that was never here
        let new = monitor("C", 3, false);
        assert_eq!(c.look_of(&new, &[a, moved, new.clone()]).style, Style::Frosted);
    }

    #[test]
    fn two_equal_monitors_are_not_confused() {
        let mut c = Config::default();
        let (a, b) = (monitor("A", 7, true), monitor("B", 7, false));
        let both = [a.clone(), b.clone()];
        c.look_of(&a, &both);
        c.look_of(&b, &both);
        c.monitors.get_mut("B").unwrap().style = Style::Transparent;
        assert_eq!((c.look_of(&a, &both).style, c.look_of(&b, &both).style), (Style::DockGlass, Style::Transparent));
    }

    #[test]
    fn the_same_for_all_can_be_undone() {
        let mut c = Config { same: true, ..Default::default() };
        let both = [monitor("A", 1, true), monitor("B", 2, false)];
        assert_eq!(c.look_of(&both[1], &both).style, Style::DockGlass);
        c.same = false;
        assert_eq!(c.look_of(&both[1], &both).style, Style::Frosted);
    }

    #[test]
    fn a_broken_file_never_stops_the_program() {
        let dir = std::env::temp_dir().join(format!("soleira-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("config.json");
        let mut c = Config::default();
        c.look_of(&monitor("A", 1, true), &[monitor("A", 1, true)]);
        c.write(&f);
        c.same = true;
        c.write(&f);
        assert_eq!(Config::read(&f), c);
        std::fs::write(&f, "{ \"on\": tru").unwrap();
        // the copy from before is used, and the broken one is kept
        assert!(!Config::read(&f).same && Config::read(&dir.join("config.broken.json")).monitors.is_empty());
        std::fs::write(&f, r#"{"lang":"pt","future":1,"dock":{"pins":[{"id":"A"},{"id":""},{"id":"A","file":"x"},{"id":"B"}],"hide":true},"monitors":{"A":{"style":"cube-of-the-future","adjust":{"color":{"opacity":99,"color":"red"}}}}}"#).unwrap();
        let c = Config::read(&f);
        assert_eq!(c.monitors["A"].style, Style::Frosted);
        assert_eq!(c.dock.pins.as_ref().unwrap().iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["A", "B"]);
        assert_eq!(c.monitors["A"].adjust["color"].opacity, Some(1.0));
        assert_eq!(c.monitors["A"].adjust["color"].color, Some(crate::style::Color::Windows));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
