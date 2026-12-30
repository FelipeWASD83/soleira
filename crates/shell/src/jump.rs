//! What the menu of a program shows on the taskbar: the files it opened last and the tasks it offers. Reading only. Windows
//! has a door for the files; the tasks are in a file of links, that is read here and thrown away if it is not what it seems.
use crate::apps::{taken, text};
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::Common::IObjectArray;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::*;
use windows::core::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    /// what to open
    pub file: String,
    pub with: String,
    pub from: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Jump {
    pub recent: Vec<Entry>,
    pub tasks: Vec<Entry>,
}

/// The name of the file where Windows keeps the list of a program.
fn hash(id: &str) -> String {
    let mut r = u64::MAX;
    for b in id.to_uppercase().encode_utf16().flat_map(u16::to_le_bytes) {
        r ^= b as u64;
        for _ in 0..8 {
            r = if r & 1 != 0 { (r >> 1) ^ 0x92C6_4265_D321_39A4 } else { r >> 1 };
        }
    }
    format!("{r:x}")
}

fn line(get: impl Fn(&mut [u16]) -> Result<()>) -> String {
    let mut t = [0u16; 2048];
    let _ = get(&mut t);
    String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(0)])
}
/// `@file,-12` is a name that is inside a file, in the language of Windows.
fn spoken(s: String) -> String {
    if !s.starts_with('@') {
        return s;
    }
    line(|b| unsafe { SHLoadIndirectString(&HSTRING::from(&s), b, None) })
}

fn of_link(l: &IShellLinkW) -> Option<Entry> {
    unsafe {
        let store: IPropertyStore = l.cast().ok()?;
        if text(&store, &PKEY_AppUserModel_IsDestListSeparator).is_some_and(|v| v != "0" && !v.eq_ignore_ascii_case("false")) {
            return None;
        }
        let file = line(|b| l.GetPath(b, std::ptr::null_mut(), 0));
        let name = spoken(text(&store, &PKEY_Title).unwrap_or_else(|| line(|b| l.GetDescription(b))));
        (!file.is_empty() && !name.is_empty()).then(|| Entry { name, file, with: line(|b| l.GetArguments(b)), from: line(|b| l.GetWorkingDirectory(b)) })
    }
}
fn recent(id: &str, most: u32) -> Result<Vec<Entry>> {
    unsafe {
        let lists: IApplicationDocumentLists = CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)?;
        lists.SetAppID(&HSTRING::from(id))?;
        let all: IObjectArray = lists.GetList(ADLT_RECENT, most)?;
        Ok((0..all.GetCount()?)
            .filter_map(|i| {
                if let Ok(it) = all.GetAt::<IShellItem>(i) {
                    let name = taken(it.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?)?;
                    let file = taken(it.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING).ok()?)?;
                    return Some(Entry { name, file, with: String::new(), from: String::new() });
                }
                of_link(&all.GetAt::<IShellLinkW>(i).ok()?)
            })
            .collect())
    }
}

/// The links in the file of tasks: for each group its kind, maybe its name, how many, and then the links one after another.
fn tasks(bytes: &[u8]) -> Option<Vec<Entry>> {
    const LINK: [u8; 16] = [0x01, 0x14, 0x02, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46];
    const END: u32 = 0xbabf_fbab;
    if bytes.len() > 4 << 20 {
        return None;
    }
    let mut at = 0usize;
    let word = |at: &mut usize| -> Option<u32> {
        let w = bytes.get(*at..*at + 4)?;
        *at += 4;
        Some(u32::from_le_bytes(w.try_into().unwrap()))
    };
    let (version, groups, _) = (word(&mut at)?, word(&mut at)?, word(&mut at)?);
    if version != 2 || groups > 32 {
        return None;
    }
    let stream = unsafe { SHCreateMemStream(Some(bytes)) }?;
    let mut out = vec![];
    for _ in 0..groups {
        let kind = word(&mut at)?;
        if kind == 1 {
            // "recent" or "frequent": the other list has them
            word(&mut at)?;
        } else {
            if kind == 0 {
                let n = u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().unwrap()) as usize;
                at += 2 + n * 2;
            }
            let n = word(&mut at)?;
            for _ in 0..n.min(64) {
                if bytes.get(at..at + 16)? != LINK {
                    return Some(out);
                }
                unsafe {
                    stream.Seek(at as i64 + 16, STREAM_SEEK_SET, None).ok()?;
                    let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
                    l.cast::<IPersistStream>().ok()?.Load(&stream).ok()?;
                    let mut now = 0;
                    stream.Seek(0, STREAM_SEEK_CUR, Some(&mut now)).ok()?;
                    at = now as usize;
                    out.extend(of_link(&l));
                }
            }
        }
        if word(&mut at)? != END {
            return Some(out);
        }
    }
    Some(out)
}

pub fn of(id: &str) -> Jump {
    let folder = std::env::var("APPDATA").unwrap_or_default() + r"\Microsoft\Windows\Recent\CustomDestinations\";
    let custom = std::fs::read(format!("{folder}{}.customDestinations-ms", hash(id))).ok().and_then(|b| tasks(&b)).unwrap_or_default();
    Jump { recent: recent(id, 8).unwrap_or_default(), tasks: custom.into_iter().take(12).collect() }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn the_file_of_a_program_has_the_name_windows_gives_it() {
        // the one of the file manager is the same in every Windows
        assert_eq!(hash("Microsoft.Windows.Explorer"), "f01b4d95cf55d32a");
        assert_eq!(hash("microsoft.windows.explorer"), "f01b4d95cf55d32a");
    }

    #[test]
    fn a_file_that_is_not_a_list_gives_nothing() {
        for b in [&b""[..], b"\x02\0\0\0", b"\x02\0\0\0\xff\xff\xff\xff\0\0\0\0", b"\x02\0\0\0\x01\0\0\0\0\0\0\0\0\0\0\0\xff\xff"] {
            assert!(tasks(b).unwrap_or_default().is_empty());
        }
    }
}
