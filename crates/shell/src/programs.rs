//! What a Start menu needs of Windows: the programs that are installed, the ones that were pinned on its own menu, the files
//! opened last, and who is using the computer. Reading only. It takes its time, so it belongs on a thread.
use crate::apps::{self, taken};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authentication::Identity::{GetUserNameExW, NameDisplay};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::*;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_HIDDEN;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::core::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    /// the name Windows knows it by
    pub id: String,
    pub name: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Recent {
    pub name: String,
    pub path: String,
    pub when: SystemTime,
}

/// Help pages, sites and things that take programs away come in the same list, and are not programs.
fn is_program(id: &str, name: &str) -> bool {
    let (id, name) = (id.to_lowercase(), name.to_lowercase());
    let page = id.starts_with("http") || [".url", ".html", ".htm", ".txt", ".pdf", ".chm", ".rtf", ".md"].iter().any(|e| id.ends_with(e));
    let leaves = ["uninstall", "desinstalar", "desinstala "].iter().any(|w| name.starts_with(w)) || name.ends_with(" uninstall");
    !page && !leaves
}

/// Every program Windows would show, by name.
pub fn all() -> Vec<Program> {
    let read = || -> Result<Vec<Program>> {
        unsafe {
            let folder: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
            let each: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            let mut out: Vec<Program> = vec![];
            loop {
                let mut one = [None];
                let mut n = 0;
                if each.Next(&mut one, Some(&mut n)).is_err() || n == 0 {
                    break;
                }
                let Some(i) = one[0].take() else { break };
                let of = |k: SIGDN| i.GetDisplayName(k).ok().and_then(|p| taken(p));
                if let (Some(name), Some(id)) = (of(SIGDN_NORMALDISPLAY), of(SIGDN_PARENTRELATIVEPARSING))
                    && is_program(&id, &name)
                    && !out.iter().any(|p| p.id == id || p.name == name && !id.contains('!'))
                {
                    out.push(Program { id, name });
                }
            }
            out.sort_by_cached_key(|p| plain(&p.name));
            Ok(out)
        }
    };
    read().unwrap_or_default()
}

/// Small letters without accents: how names are compared and put in order.
pub fn plain(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

/// One thing of the list Windows writes when it is asked for its Start menu.
#[derive(Clone, Debug, PartialEq)]
pub enum Pinned {
    Id(String),
    Link(String),
}
/// Asks Windows for what is pinned on its Start menu, by the door it has for that. Takes a few seconds.
pub fn pinned_on_start(read: impl Fn(&str) -> Vec<Pinned>) -> Vec<Pinned> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let file = std::env::temp_dir().join(format!("soleira-start-{}.json", std::process::id()));
    let order = format!("Export-StartLayout -Path '{}'", file.display().to_string().replace('\'', "''"));
    let done = std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &order]).creation_flags(NO_WINDOW).status();
    let text = std::fs::read(&file).ok().map(|b| if b.starts_with(&[0xff, 0xfe]) { String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else { String::from_utf8_lossy(&b).into_owned() });
    let _ = std::fs::remove_file(&file);
    match (done, text) {
        (Ok(_), Some(t)) => read(t.trim_start_matches('\u{feff}')),
        _ => vec![],
    }
}
/// Which program of the list a pin is.
pub fn find<'a>(list: &'a [Program], pin: &Pinned) -> Option<&'a Program> {
    match pin {
        Pinned::Id(id) => list.iter().find(|p| p.id.eq_ignore_ascii_case(id)),
        Pinned::Link(l) => {
            let path = spread(l);
            let stem = Path::new(&path).file_stem()?.to_string_lossy().into_owned();
            let known = || unsafe {
                let i: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(&path), None).ok()?;
                taken(i.GetString(&PKEY_AppUserModel_ID).ok()?)
            };
            list.iter().find(|p| plain(&p.name) == plain(&stem)).or_else(|| {
                let id = known()?;
                list.iter().find(|p| p.id.eq_ignore_ascii_case(&id))
            })
        }
    }
}
/// `%APPDATA%\x` with the folder in its place.
fn spread(s: &str) -> String {
    let mut out = s.to_string();
    for name in ["ALLUSERSPROFILE", "APPDATA", "LOCALAPPDATA", "PROGRAMDATA", "USERPROFILE", "PUBLIC", "SystemDrive"] {
        if let Ok(v) = std::env::var(name) {
            let mark = format!("%{name}%").to_lowercase();
            if let Some(at) = out.to_lowercase().find(&mark) {
                out.replace_range(at..at + mark.len(), &v);
            }
        }
    }
    out
}

/// A file inside a hidden folder was put away by somebody, and stays out of sight here too.
fn put_away(p: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    p.ancestors().filter(|a| a.parent().is_some()).any(|a| std::fs::metadata(a).is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_HIDDEN.0 != 0))
}
/// The files opened last, unless the person told Windows not to remember them.
pub fn recent(most: usize) -> Vec<Recent> {
    let mut v = 1u32;
    let mut size = 4u32;
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced");
    let _ = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, w!("Start_TrackDocs"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut size)) };
    let Some(folder) = known(&FOLDERID_Recent).filter(|_| v != 0) else { return vec![] };
    let mut links: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    links.sort_by_key(|l| std::cmp::Reverse(l.0));
    let mut out: Vec<Recent> = vec![];
    for (when, link) in links.into_iter().take(most * 5) {
        let Some(path) = of_link(&link) else { continue };
        let p = Path::new(&path);
        // a drive that is asleep or far would hold the rest of the list
        if path.starts_with(r"\\") || !p.is_file() || put_away(p) || out.iter().any(|r| r.path == path) {
            continue;
        }
        out.push(Recent { name: p.file_name().unwrap_or_default().to_string_lossy().into(), path, when });
        if out.len() == most {
            break;
        }
    }
    out
}
fn of_link(file: &Path) -> Option<String> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(file.as_os_str()), STGM_READ).ok()?;
        let mut t = [0u16; 1024];
        l.GetPath(&mut t, std::ptr::null_mut(), 0).ok()?;
        Some(String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0)?])).filter(|s| !s.is_empty())
    }
}

pub fn known(id: &GUID) -> Option<PathBuf> {
    unsafe { taken(SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?) }.map(PathBuf::from)
}
/// The folders people go to.
pub fn folders() -> [Option<PathBuf>; 3] {
    [&FOLDERID_Documents, &FOLDERID_Downloads, &FOLDERID_Pictures].map(known)
}

/// The name of who is using the computer, and the file of their picture.
pub fn person() -> (String, Option<String>) {
    let mut t = [0u16; 256];
    let mut n = t.len() as u32;
    let full = (unsafe { GetUserNameExW(NameDisplay, Some(PWSTR(t.as_mut_ptr())), &mut n) } != 0).then(|| String::from_utf16_lossy(&t[..n as usize])).filter(|s| !s.trim().is_empty());
    let name = full.or_else(|| std::env::var("USERNAME").ok()).unwrap_or_default();
    (name, picture())
}
fn picture() -> Option<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
        let mut all = [0u64; 32];
        let mut size = 0;
        let got = GetTokenInformation(token, TokenUser, Some(all.as_mut_ptr() as _), size_of_val(&all) as u32, &mut size);
        let _ = CloseHandle(token);
        got.ok()?;
        let mut sid = PWSTR::null();
        ConvertSidToStringSidW((*(all.as_ptr() as *const TOKEN_USER)).User.Sid, &mut sid).ok()?;
        let key = HSTRING::from(format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\Users\{}", sid.to_string().ok()?));
        let _ = LocalFree(Some(HLOCAL(sid.0 as _)));
        ["Image192", "Image96", "Image240", "Image448"].iter().find_map(|name| {
            let mut t = [0u16; 512];
            let mut size = size_of_val(&t) as u32;
            RegGetValueW(HKEY_LOCAL_MACHINE, &key, &HSTRING::from(*name), RRF_RT_REG_SZ, None, Some(t.as_mut_ptr() as _), Some(&mut size)).is_ok().then(|| String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(0)]))
        })
    }
    .filter(|p| Path::new(p).is_file())
}

/// Opens a program asking Windows for the rights of an administrator.
pub fn as_administrator(id: &str) -> bool {
    apps::target(id, None).is_some_and(|t| unsafe { ShellExecuteW(None, w!("runas"), &HSTRING::from(t), None, None, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL) }.0 as isize > 32)
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn what_is_not_a_program_stays_out() {
        for (id, name) in [("http://x.com/", "Site"), (r"{6D8}\Tool\manual.PDF", "Manual"), (r"{6D8}\Tool\unins000.exe", "Uninstall Tool"), ("x", "Desinstalar o Tool")] {
            assert!(!is_program(id, name), "{name}");
        }
        assert!(is_program("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Bloco de Notas") && is_program(r"{6D8}\Revo Uninstaller\r.exe", "Revo Uninstaller"));
    }

    #[test]
    fn a_pin_is_found_by_its_name_or_by_its_shortcut() {
        let list = [("Tool.App", "Ferramenta Útil"), ("Mail_x!App", "Mail")].map(|(i, n)| Program { id: i.into(), name: n.into() });
        assert_eq!(find(&list, &Pinned::Id("mail_X!app".into())).map(|p| &p.name[..]), Some("Mail"));
        assert_eq!(find(&list, &Pinned::Link(r"%APPDATA%\Microsoft\ferramenta util.lnk".into())).map(|p| &p.id[..]), Some("Tool.App"));
        assert_eq!(find(&list, &Pinned::Link(r"C:\nothing\Other.lnk".into())), None);
        assert_eq!(plain("Ação É Ü"), "acao e u");
    }
}
