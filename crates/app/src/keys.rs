//! Shortcuts: what they are called, and who already uses them. Windows tells only that somebody has one, so the ones of the
//! neighbours are read from their own settings, to say the name of who has it.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub const ALT: u32 = 1;
pub const CTRL: u32 = 2;
pub const SHIFT: u32 = 4;
pub const WIN: u32 = 8;
/// Goes to the next favorite, among the names of the styles in `Config::keys`.
pub const NEXT: &str = "next";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Key {
    /// as in `RegisterHotKey`
    pub mods: u32,
    pub vk: u32,
}
const fn key(mods: u32, vk: u8) -> Key {
    Key { mods, vk: vk as u32 }
}
/// Gives the taskbar of Windows back. The watcher has it.
pub const WAY_BACK: Key = key(CTRL | ALT | SHIFT, b'B');

/// Why a shortcut cannot be.
#[derive(Clone, Debug, PartialEq)]
pub enum Clash {
    Windows,
    /// it would steal what people type with
    Typing,
    /// it writes a letter on this keyboard, with AltGr. It is a warning: whoever does not use that letter may want it
    Writes,
    App(&'static str),
    /// a style of ours has it: its name in `Config::keys`
    Ours(String),
    /// somebody has it, and only Windows knows who
    Taken,
}

pub fn is_modifier(vk: u32) -> bool {
    [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LSHIFT, VK_RSHIFT, VK_LCONTROL, VK_RCONTROL, VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN].iter().any(|k| k.0 as u32 == vk)
}
fn is_function(vk: u32) -> bool {
    (VK_F1.0 as u32..=VK_F24.0 as u32).contains(&vk)
}

/// What is wrong with it by itself, before asking anybody.
pub fn refused(k: Key) -> Option<Clash> {
    if k.vk == 0 || k.vk > 0xfe || k.mods > 15 || is_modifier(k.vk) {
        return Some(Clash::Typing);
    }
    let is = |v: VIRTUAL_KEY| k.vk == v.0 as u32;
    let windows = k.mods & WIN != 0
        || (k.mods & ALT != 0 && (is(VK_TAB) || is(VK_ESCAPE) || is(VK_F4)))
        || (k.mods & (ALT | CTRL) == ALT && is(VK_SPACE))
        || (k.mods & CTRL != 0 && is(VK_ESCAPE))
        || (k.mods & (CTRL | ALT) == CTRL | ALT && is(VK_DELETE))
        || is(VK_SNAPSHOT)
        // the debugger of Windows
        || (k.mods == 0 && is(VK_F12));
    if windows {
        return Some(Clash::Windows);
    }
    if is_function(k.vk) || is(VK_PAUSE) || is(VK_SCROLL) || is(VK_APPS) {
        return None;
    }
    // one alone, or with Shift, is a letter; with only Ctrl or only Alt it is something of every program
    ((k.mods & (CTRL | ALT | SHIFT)).count_ones() < 2).then_some(Clash::Typing)
}

/// Ctrl and Alt together are AltGr, and some keyboards write with it.
fn types(k: Key) -> bool {
    if k.mods & (CTRL | ALT) != CTRL | ALT {
        return false;
    }
    let mut state = [0u8; 256];
    for v in [VK_CONTROL, VK_LCONTROL, VK_MENU, VK_RMENU] {
        state[v.0 as usize] = 0x80;
    }
    if k.mods & SHIFT != 0 {
        state[VK_SHIFT.0 as usize] = 0x80;
    }
    let mut out = [0u16; 8];
    unsafe {
        let keyboard = GetKeyboardLayout(0);
        // 4: what the person was typing is not touched
        let n = ToUnicodeEx(k.vk, MapVirtualKeyExW(k.vk, MAPVK_VK_TO_VSC, Some(keyboard)), &state, &mut out, 4, Some(keyboard));
        n != 0 && out[0] >= 32
    }
}

/// The shortcuts of the other programs of Desktop Glow that live in this folder of the person.
pub fn neighbours(home: &Path) -> Vec<(&'static str, Key)> {
    let read = |f: &str| std::fs::read_to_string(home.join(f)).ok().map(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).unwrap_or_default());
    let of = |v: &Value, vk: &str| Some(Key { mods: v.get("mods")?.as_u64()? as u32, vk: v.get(vk)?.as_u64()? as u32 });
    let mut all = vec![];
    if let Some(c) = read(".ilha/config.json") {
        all.push(("Ilha", of(&c["atalho"], "tecla").unwrap_or(key(CTRL | ALT, b' '))));
        let made = [("ar", b'A'), ("calculadora", b'K'), ("clipe", b'C'), ("contagotas", b'P'), ("gravador", b'G'), ("ia", b'J'), ("tradutor", b'T'), ("nota", b'N'), ("timer", b'R'), ("uso", b'U')];
        let chosen = &c["atalhosModulos"];
        all.extend(made.iter().filter(|(name, _)| chosen.get(name).is_none()).map(|(_, k)| ("Ilha", key(CTRL | ALT, *k))));
        all.extend(chosen.as_object().into_iter().flatten().filter_map(|(_, v)| Some(("Ilha", of(v, "tecla")?))));
    }
    if let Some(c) = read(".orla/config.json") {
        all.push(("Orla", of(&c["hotkey"], "vk").unwrap_or(key(CTRL | ALT, b'J'))));
    }
    if let Some(c) = read(".leme/settings.json") {
        all.push(("Leme", of(&c["hotkey"], "vk").unwrap_or(key(CTRL | ALT, b'X'))));
    }
    all.retain(|x| x.1.vk != 0);
    all
}

/// Who has this shortcut already. `mine` is what it is for, and `free` asks Windows.
pub fn clash(k: Key, mine: &str, keys: &BTreeMap<String, Key>, near: &[(&'static str, Key)], free: impl FnOnce(Key) -> bool) -> Option<Clash> {
    if let Some(c) = refused(k) {
        return Some(c);
    }
    if k == WAY_BACK {
        return Some(Clash::App("Soleira"));
    }
    if let Some((name, _)) = keys.iter().find(|(n, x)| **x == k && *n != mine) {
        return Some(Clash::Ours(name.clone()));
    }
    if let Some((app, _)) = near.iter().find(|x| x.1 == k) {
        return Some(Clash::App(app));
    }
    // ours already: Windows would say that somebody has it
    if keys.get(mine) != Some(&k) && !free(k) {
        return Some(Clash::Taken);
    }
    types(k).then_some(Clash::Writes)
}

pub fn take(hwnd: HWND, id: i32, k: Key) -> bool {
    refused(k).is_none() && unsafe { RegisterHotKey(Some(hwnd), id, HOT_KEY_MODIFIERS(k.mods) | MOD_NOREPEAT, k.vk) }.is_ok()
}
pub fn leave(hwnd: HWND, id: i32) {
    let _ = unsafe { UnregisterHotKey(Some(hwnd), id) };
}
/// Takes it for an instant, to know.
pub fn free(k: Key) -> bool {
    const TRY: i32 = 0x50fe;
    let got = unsafe { RegisterHotKey(None, TRY, HOT_KEY_MODIFIERS(k.mods) | MOD_NOREPEAT, k.vk) }.is_ok();
    if got {
        let _ = unsafe { UnregisterHotKey(None, TRY) };
    }
    got
}

/// The modifiers that are down now.
pub fn held() -> u32 {
    let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
    down(VK_MENU) as u32 * ALT | down(VK_CONTROL) as u32 * CTRL | down(VK_SHIFT) as u32 * SHIFT | (down(VK_LWIN) || down(VK_RWIN)) as u32 * WIN
}

/// `Ctrl + Alt + J`, with the name the key has on this keyboard.
pub fn name(k: Key) -> String {
    let with = [(WIN, "Win"), (CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift")].into_iter().filter(|x| k.mods & x.0 != 0).map(|x| x.1.to_string());
    with.chain((k.vk != 0).then(|| key_name(k.vk))).collect::<Vec<_>>().join(" + ")
}
fn key_name(vk: u32) -> String {
    if (0x30..=0x39).contains(&vk) || (0x41..=0x5a).contains(&vk) {
        return char::from_u32(vk).unwrap().into();
    }
    if is_function(vk) {
        return format!("F{}", vk - VK_F1.0 as u32 + 1);
    }
    unsafe {
        let scan = MapVirtualKeyW(vk, MAPVK_VK_TO_VSC_EX);
        // the keys next to the arrows share their code with the numeric pad and are told apart by this bit
        let far = scan & 0xff00 != 0 || [VK_INSERT, VK_DELETE, VK_HOME, VK_END, VK_PRIOR, VK_NEXT, VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_APPS].iter().any(|k| k.0 as u32 == vk);
        let mut text = [0u16; 40];
        let n = GetKeyNameTextW(((scan & 0xff) << 16 | (far as u32) << 24) as i32, &mut text);
        if n > 0 { String::from_utf16_lossy(&text[..n as usize]) } else { format!("0x{vk:02X}") }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn a_shortcut_that_somebody_has_is_told_by_name() {
        let dir = std::env::temp_dir().join(format!("soleira-keys-{}", std::process::id()));
        for f in [".ilha", ".orla", ".leme"] {
            std::fs::create_dir_all(dir.join(f)).unwrap();
        }
        std::fs::write(dir.join(".ilha/config.json"), r#"{"atalho":{"mods":3,"tecla":32},"atalhosModulos":{"ia":{"mods":3,"tecla":89},"nota":{"mods":0,"tecla":0}}}"#).unwrap();
        std::fs::write(dir.join(".orla/config.json"), r#"{"lang":"pt"}"#).unwrap();
        std::fs::write(dir.join(".leme/settings.json"), "not json").unwrap();
        let near = neighbours(&dir);
        let mut keys = BTreeMap::from([("frosted".to_string(), key(CTRL | SHIFT, b'1'))]);
        let ask = |k: Key, keys: &BTreeMap<String, Key>| clash(k, NEXT, keys, &near, |_| true);
        let ca = CTRL | ALT;
        // what the person chose there counts, and what was only made that way does not count any more
        assert_eq!(ask(key(ca, b' '), &keys), Some(Clash::App("Ilha")));
        assert_eq!(ask(key(ca, b'Y'), &keys), Some(Clash::App("Ilha")));
        assert!(matches!(ask(key(ca, b'N'), &keys), None | Some(Clash::Writes)));
        assert_eq!(ask(key(ca, b'J'), &keys), Some(Clash::App("Orla")));
        assert_eq!(ask(key(ca, b'X'), &keys), Some(Clash::App("Leme")));
        assert_eq!(ask(WAY_BACK, &keys), Some(Clash::App("Soleira")));
        assert_eq!(ask(key(CTRL | SHIFT, b'1'), &keys), Some(Clash::Ours("frosted".into())));
        assert_eq!(clash(key(ca, VK_F9.0 as u8), NEXT, &keys, &near, |_| false), Some(Clash::Taken));
        keys.insert(NEXT.into(), key(ca, VK_F9.0 as u8));
        assert_eq!(clash(key(ca, VK_F9.0 as u8), NEXT, &keys, &near, |_| false), None, "it is this one that has it");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_windows_and_the_keyboard_need_is_refused() {
        for k in [key(WIN, b'E'), key(WIN | SHIFT, b'S'), key(CTRL | ALT, VK_DELETE.0 as u8), key(ALT, VK_TAB.0 as u8), key(CTRL | SHIFT, VK_ESCAPE.0 as u8), key(0, VK_F12.0 as u8)] {
            assert_eq!(refused(k), Some(Clash::Windows), "{k:?}");
        }
        for k in [key(0, b'J'), key(SHIFT, b'J'), key(CTRL, b'C'), key(ALT, b'F'), key(CTRL | ALT, VK_LSHIFT.0 as u8), Key { mods: 3, vk: 0 }, Key { mods: 3, vk: 99_999 }, Key { mods: 99, vk: 74 }] {
            assert_eq!(refused(k), Some(Clash::Typing), "{k:?}");
        }
        assert_eq!((refused(key(CTRL | ALT, b'9')), refused(key(0, VK_F9.0 as u8)), refused(key(CTRL | SHIFT, VK_F9.0 as u8))), (None, None, None));
        assert_eq!(name(key(CTRL | ALT, b'9')), "Ctrl + Alt + 9");
    }
}
