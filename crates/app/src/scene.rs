//! What the person is doing on a monitor, and when to believe it: windows go by, and a bar that answered each one would blink.
use crate::config::Look;
use crate::style::{Adjust, Color, Style};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scene {
    /// nothing touches the bar
    #[default]
    Free,
    /// a window is maximized, or touches the bar
    Window,
    /// Start, search or a panel of the corner is open
    Panel,
}

/// What a style looks like in each scene, when the person did not want what it does by itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct When {
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "known")]
    pub window: Option<Style>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "known")]
    pub panel: Option<Style>,
}
fn known<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Style>, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).ok())
}
impl When {
    pub fn of(&self, s: Scene) -> Option<Style> {
        match s {
            Scene::Free => None,
            Scene::Window => self.window,
            Scene::Panel => self.panel,
        }
    }
    pub fn set(&mut self, s: Scene, to: Option<Style>) {
        match s {
            Scene::Free => {}
            Scene::Window => self.window = to,
            Scene::Panel => self.panel = to,
        }
    }
}

impl Style {
    /// The same shape, in frost: what a style becomes when there is something against it.
    pub fn quiet(self) -> Style {
        match self {
            Style::Transparent => Style::Frosted,
            Style::FloatingGlass => Style::FloatingFrosted,
            Style::IslandsGlass => Style::IslandsFrosted,
            Style::DockGlass => Style::DockFrosted,
            s => s,
        }
    }
    /// What it may become without being taken apart: a dock holds the programs, and stays a dock.
    pub fn becomes(self, to: Style) -> bool {
        self.dock() == to.dock()
    }
}

/// The background of the panels of Windows, and how much of it goes on the bar while one is open.
const PANEL: [[f32; 3]; 2] = [[0.141, 0.141, 0.145], [0.945, 0.945, 0.950]];
const LIKE_A_PANEL: f32 = 0.72;

/// What a monitor wears in a scene. Colors that come from somewhere else are still names here.
pub fn worn(look: &Look, scene: Scene, light: bool) -> (Style, Adjust) {
    let base = look.adjusted();
    let scene = if look.steady { Scene::Free } else { scene };
    let chosen = look.when.get(&crate::config::name_of(look.style)).and_then(|w| w.of(scene)).filter(|s| look.style.becomes(*s));
    let to = match (scene, chosen) {
        (Scene::Free, _) => look.style,
        (_, Some(s)) => s,
        (Scene::Window, None) => look.style.quiet(),
        (Scene::Panel, None) => if look.style == Style::Color { Style::Frosted } else { look.style.quiet() },
    };
    let mut adjust = if to == look.style {
        base
    } else if to.quiet() == look.style.quiet() && look.style != Style::Transparent && to != Style::Transparent {
        // the same pieces in another matter: they keep their places
        Adjust { opacity: None, ..base }
    } else {
        let own = look.adjust.get(&crate::config::name_of(to)).copied().unwrap_or_default().sane();
        Adjust { color: own.color.or(if look.style == Style::Color { None } else { base.color }), music: own.music.or(base.music), tray_gap: base.tray_gap, tray_scale: base.tray_scale, tray_lift: base.tray_lift, ..own }
    };
    if scene == Scene::Panel && chosen.is_none() {
        adjust = Adjust { color: Some(Color::Plain(PANEL[light as usize])), opacity: Some(LIKE_A_PANEL), music: None, ..adjust };
    }
    (to, adjust)
}

/// Believes a scene only after it lasted. A panel comes with an animation of its own, and the bar goes along with it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Settle {
    pub now: Scene,
    next: Option<(Scene, Instant)>,
}
impl Settle {
    pub fn now(now: Scene) -> Settle {
        Settle { now, next: None }
    }
    fn patience(from: Scene, to: Scene) -> Duration {
        Duration::from_millis(match (from, to) {
            (_, Scene::Panel) => 0,
            (Scene::Panel, _) => 90,
            (_, Scene::Window) => 180,
            // between two windows the desktop shows for an instant
            _ => 320,
        })
    }
    /// True when it changed. `at` is now.
    pub fn see(&mut self, scene: Scene, at: Instant) -> bool {
        if scene == self.now {
            self.next = None;
            return false;
        }
        let since = match self.next {
            Some((s, t)) if s == scene => t,
            _ => at,
        };
        self.next = Some((scene, since));
        let done = at.saturating_duration_since(since) >= Self::patience(self.now, scene);
        if done {
            (self.now, self.next) = (scene, None);
        }
        done
    }
    /// How long until it is worth looking again.
    pub fn wait(&self, at: Instant) -> Option<Duration> {
        self.next.map(|(s, t)| (t + Self::patience(self.now, s)).saturating_duration_since(at))
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn windows_that_go_by_do_not_make_it_blink() {
        let (t, ms) = (Instant::now(), Duration::from_millis);
        let mut s = Settle::default();
        // twenty windows, each one there for a tenth of a second
        for i in 0..20u64 {
            assert!(!s.see(Scene::Window, t + ms(i * 200)) && !s.see(Scene::Free, t + ms(i * 200 + 100)));
        }
        // the last one stays
        assert!(!s.see(Scene::Window, t + ms(4000)));
        assert_eq!(s.wait(t + ms(4000)), Some(ms(180)));
        assert!(s.see(Scene::Window, t + ms(4180)) && s.now == Scene::Window && s.wait(t + ms(4180)).is_none());
        // a gap between two of them is not the desktop
        assert!(!s.see(Scene::Free, t + ms(5000)) && !s.see(Scene::Window, t + ms(5250)) && !s.see(Scene::Free, t + ms(5300)));
        assert!(!s.see(Scene::Free, t + ms(5600)) && s.see(Scene::Free, t + ms(5620)));
        // Start does not wait
        assert!(s.see(Scene::Panel, t + ms(6000)));
    }

    fn look(style: Style) -> Look {
        Look { style, ..Default::default() }
    }

    #[test]
    fn glass_becomes_frost_with_the_same_shape() {
        let mut l = look(Style::IslandsGlass);
        l.change(|a| (a.gap, a.corners, a.opacity) = (Some(30.0), Some(8.0), Some(0.9)));
        let (s, a) = worn(&l, Scene::Window, false);
        assert_eq!((s, a.gap, a.corners, a.opacity), (Style::IslandsFrosted, Some(30.0), Some(8.0), None));
        assert_eq!(worn(&l, Scene::Free, false), (Style::IslandsGlass, l.adjusted()));
        assert_eq!(worn(&look(Style::DockGlass), Scene::Window, false).0, Style::DockFrosted);
        assert_eq!(worn(&look(Style::Transparent), Scene::Window, false).0, Style::Frosted);
        assert_eq!(worn(&look(Style::Color), Scene::Window, false).0, Style::Color);
    }

    #[test]
    fn a_panel_brings_its_own_tone() {
        for s in Style::ALL {
            let (to, a) = worn(&look(s), Scene::Panel, true);
            assert!(!to.glass() && to.dock() == s.dock() && a.color == Some(Color::Plain(PANEL[1])));
        }
    }

    #[test]
    fn a_steady_look_does_not_change() {
        let l = Look { steady: true, ..look(Style::DockGlass) };
        for s in [Scene::Window, Scene::Panel] {
            assert_eq!(worn(&l, s, false), (Style::DockGlass, Adjust::default()));
        }
    }

    #[test]
    fn the_person_chooses_and_a_dock_stays_a_dock() {
        let mut l = look(Style::Transparent);
        l.when.insert("transparent".into(), When { window: Some(Style::Color), panel: Some(Style::Transparent) });
        assert_eq!(worn(&l, Scene::Window, false).0, Style::Color);
        assert_eq!(worn(&l, Scene::Panel, false), (Style::Transparent, Adjust::default()));
        let mut l = look(Style::DockGlass);
        l.when.insert("dock-glass".into(), When { window: Some(Style::Color), panel: None });
        assert_eq!(worn(&l, Scene::Window, false).0, Style::DockFrosted);
    }
}
