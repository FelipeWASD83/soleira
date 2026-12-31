//! What the menu knows: the programs with their pictures, what the person pinned and how often each thing is opened. It is
//! kept in a file of its own, `start.json`, and only this process writes it.
use crate::census::thing;
use crate::config::Config;
use crate::ink::{bake, margin};
use serde::{Deserialize, Serialize};
use soleira_shell::programs::{self, Pinned, Program, Recent};
use soleira_shell::{art, glaze, icon};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Kept {
    /// none until they are copied from the menu of Windows, once
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pins: Option<Vec<String>>,
    /// how many times each program was opened from here: it only puts the results in order, and never leaves this file
    pub uses: BTreeMap<String, u32>,
}
impl Kept {
    fn file() -> PathBuf {
        Config::folder().join("start.json")
    }
    pub fn load() -> Kept {
        std::fs::read_to_string(Kept::file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        let Ok(text) = serde_json::to_string_pretty(self) else { return };
        let _ = std::fs::create_dir_all(Config::folder());
        let new = Kept::file().with_extension("new.json");
        if std::fs::write(&new, text).is_ok() {
            let _ = std::fs::rename(&new, Kept::file());
        }
    }
    pub fn used(&mut self, id: &str) {
        let n = self.uses.entry(id.into()).or_default();
        *n = n.saturating_add(1);
        self.save();
    }
}

/// What the thread brings.
pub enum Came {
    Programs(Vec<Program>),
    Pins(Vec<String>),
    /// of what, its side with the shadow, and the pixels
    Picture(String, u32, Vec<u8>),
    Recents(Vec<Recent>),
    Person(String),
}
pub enum Ask {
    /// everything again: the side of the icons in pixels, whether for the light theme, and whether the pins are missing
    Look { side: u32, light: bool, pins: bool },
    Recents,
}
/// The name of the picture of a person among the ones of the programs.
pub const FACE: &str = "\u{1}face";

fn pins(list: &[Program]) -> Vec<String> {
    let read = |text: &str| -> Vec<Pinned> {
        let v: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
        v["pinnedList"].as_array().into_iter().flatten().filter_map(|p| match (p["packagedAppId"].as_str().or(p["desktopAppId"].as_str()), p["desktopAppLink"].as_str()) {
            (Some(id), _) => Some(Pinned::Id(id.into())),
            (_, Some(l)) => Some(Pinned::Link(l.into())),
            _ => None,
        }).collect()
    };
    let mut out: Vec<String> = vec![];
    let theirs = programs::pinned_on_start(read);
    let ours = Config::load().dock.pins.unwrap_or_default().into_iter().map(|p| Pinned::Id(p.id));
    let found = theirs.len();
    // with nothing to copy, the programs of the dock are a better beginning than an empty page
    for p in theirs.into_iter().chain(ours.filter(|_| found < 4)) {
        if let Some(p) = programs::find(list, &p)
            && !out.contains(&p.id)
        {
            out.push(p.id.clone());
        }
    }
    crate::log(&format!("pins of the Start of Windows: {found}, and {} of them are here", out.len()));
    out
}

/// Lives on a thread that may wait. `say` wakes the window.
pub fn read(asked: std::sync::mpsc::Receiver<Ask>, say: impl Fn(Came)) {
    let mut sent: HashSet<String> = HashSet::new();
    let mut size = (0, false);
    let mut looks = art::Looks::default();
    while let Ok(a) = asked.recv() {
        match a {
            Ask::Recents => {
                let list = programs::recent(24);
                let paths: Vec<String> = list.iter().map(|r| r.path.clone()).collect();
                say(Came::Recents(list));
                for p in paths {
                    if sent.insert(p.clone())
                        && let Some(i) = icon::of_path(&p)
                    {
                        say(Came::Picture(p, size.0 + 2 * margin(size.0), bake(&i, size.0, size.1)));
                    }
                }
            }
            Ask::Look { side, light, pins: missing } => {
                let now = Config::load().dock.looks();
                if (side, light) != size || now != looks {
                    (size, looks) = ((side, light), now);
                    sent.clear();
                }
                let list = programs::all();
                say(Came::Programs(list.clone()));
                let mut first = Kept::load().pins.unwrap_or_default();
                if missing {
                    first = pins(&list);
                    say(Came::Pins(first.clone()));
                }
                if sent.insert(FACE.into()) {
                    let (name, file) = programs::person();
                    say(Came::Person(name));
                    if let Some(i) = file.and_then(|f| icon::photo(&f, (side as f32 * 1.2) as i32)) {
                        say(Came::Picture(FACE.into(), i.side as u32, i.bits));
                    }
                }
                let rest = list.iter().map(|p| &p.id).filter(|id| !first.contains(id));
                for id in first.iter().chain(rest) {
                    if sent.contains(id) {
                        continue;
                    }
                    sent.insert(id.clone());
                    let files = id.eq_ignore_ascii_case(art::EXPLORER).then(|| thing(art::Kind::Files, looks.get(art::Kind::Files), [1.0; 3], false, looks.glass)).flatten();
                    if let Some(i) = files.or_else(|| Some(glaze::dressed(icon::of(id, None, None)?, id, None, looks.glass))) {
                        say(Came::Picture(id.clone(), side + 2 * margin(side), bake(&i, side, light)));
                    }
                }
            }
        }
    }
}
