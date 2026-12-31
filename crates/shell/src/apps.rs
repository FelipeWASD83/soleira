//! The programs with windows, grouped the way the taskbar groups them, and what can be asked of them. Asking may take as
//! long as another program wants, so all of this belongs on a thread that may wait.
use std::collections::HashMap;
use std::path::Path;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{HMONITOR, MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub hwnd: isize,
    /// the name Windows knows the program by (AppUserModelID), the same one its button on the taskbar has
    pub id: String,
    pub title: String,
    pub monitor: isize,
}
impl Window {
    pub fn on(&self) -> HMONITOR {
        HMONITOR(self.monitor as _)
    }
}

/// The part of Windows that gives each window the name of its button. It is not documented; without it the documented
/// ways below find nearly every program, only not the ones that Windows knows by their shortcut.
#[interface("de25675a-72de-44b4-9373-05170450c140")]
unsafe trait IResolver: IUnknown {
    fn of_shortcut(&self) -> HRESULT;
    fn of_shortcut_object(&self) -> HRESULT;
    fn of_window(&self, h: HWND, id: *mut PWSTR, a: *mut BOOL, b: *mut BOOL, c: *mut BOOL) -> HRESULT;
}
const RESOLVER: GUID = GUID::from_u128(0x660b90c8_73a9_4b58_8cae_355b7f55341b);

/// Takes a text that Windows made for us.
pub(crate) fn taken(p: PWSTR) -> Option<String> {
    if p.is_null() {
        return None;
    }
    let s = unsafe { p.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(p.0 as _)) };
    s.filter(|s| !s.is_empty())
}
pub(crate) fn text(store: &IPropertyStore, key: &PROPERTYKEY) -> Option<String> {
    unsafe { taken(PropVariantToStringAlloc(&store.GetValue(key).ok()?).ok()?) }
}

/// The file of a process, of an administrator too.
pub fn file_of(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut name, mut n) = ([0u16; 1024], 1024);
        let got = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        got.ok().map(|_| String::from_utf16_lossy(&name[..n as usize]))
    }
}
pub fn process_of(h: isize) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(HWND(h as _), Some(&mut pid)) };
    pid
}
fn package_of(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut id, mut n) = ([0u16; 256], 256);
        let got = GetApplicationUserModelId(p, &mut n, Some(PWSTR(id.as_mut_ptr())));
        let _ = CloseHandle(p);
        (got == ERROR_SUCCESS && n > 1).then(|| String::from_utf16_lossy(&id[..n as usize - 1]))
    }
}

/// Whether the taskbar would have a button for a window.
pub(crate) fn has_button(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() {
            return false;
        }
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        let wants = ex & WS_EX_APPWINDOW.0 != 0;
        if !wants && (ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid())) {
            return false;
        }
        // in another desktop, or a program of the Store that sleeps
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
        cloaked == 0
    }
}
pub fn title(h: HWND) -> String {
    let mut t = [0u16; 300];
    let n = unsafe { GetWindowTextW(h, &mut t) } as usize;
    String::from_utf16_lossy(&t[..n])
}

/// Knows the windows. Lives on one thread, that must have COM.
pub struct Census {
    resolver: Option<IResolver>,
    known: HashMap<isize, (u32, String)>,
}
impl Census {
    pub fn new() -> Census {
        Census { resolver: unsafe { CoCreateInstance(&RESOLVER, None, CLSCTX_INPROC_SERVER | CLSCTX_INPROC_HANDLER) }.ok(), known: HashMap::new() }
    }
    pub fn resolves(&self) -> bool {
        self.resolver.is_some()
    }
    /// The same question without the undocumented part.
    pub fn plain(h: HWND, pid: u32) -> Option<String> {
        let own = unsafe { SHGetPropertyStoreForWindow::<IPropertyStore>(h) }.ok().and_then(|s| text(&s, &PKEY_AppUserModel_ID));
        own.or_else(|| package_of(pid)).or_else(|| file_of(pid))
    }
    fn id(&self, h: HWND, pid: u32) -> Option<String> {
        if let Some(r) = &self.resolver {
            let (mut id, mut no) = (PWSTR::null(), [BOOL(0); 3]);
            let [a, b, c] = &mut no;
            if unsafe { r.of_window(h, &mut id, a, b, c) }.is_ok()
                && let Some(id) = taken(id)
            {
                return Some(id);
            }
        }
        Census::plain(h, pid)
    }
    /// Every window with a button, from the one on top down.
    pub fn look(&mut self) -> Vec<Window> {
        unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
            if has_button(h) {
                unsafe { &mut *(l.0 as *mut Vec<HWND>) }.push(h);
            }
            TRUE
        }
        let mut all: Vec<HWND> = vec![];
        let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize)) };
        let mut next = HashMap::new();
        let list = all
            .into_iter()
            .filter_map(|h| {
                let (at, pid) = (h.0 as isize, process_of(h.0 as isize));
                // a program may say who it is after its window is there, so a new window is asked twice
                let id = match self.known.get(&at) {
                    Some((p, id)) if *p == pid => id.clone(),
                    _ => self.id(h, pid)?,
                };
                Some(Window { hwnd: at, id, title: title(h), monitor: unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) }.0 as isize })
            })
            .collect::<Vec<_>>();
        for w in &list {
            next.insert(w.hwnd, (process_of(w.hwnd), w.id.clone()));
        }
        self.known = next;
        list
    }
    /// Asks every window again who it is.
    pub fn forget(&mut self) {
        self.known.clear();
    }
}
impl Default for Census {
    fn default() -> Census {
        Census::new()
    }
}

/// Of the programs on the taskbar, the ones that are pinned there. Windows keeps that list for itself, and this only looks
/// whether each name is in it.
pub fn pinned(on_the_bar: &[String]) -> Vec<String> {
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Taskband");
    let mut size = 0;
    let mut bytes = vec![];
    unsafe {
        if RegGetValueW(HKEY_CURRENT_USER, key, w!("Favorites"), RRF_RT_REG_BINARY, None, None, Some(&mut size)).is_ok() {
            bytes = vec![0u8; size as usize];
            let _ = RegGetValueW(HKEY_CURRENT_USER, key, w!("Favorites"), RRF_RT_REG_BINARY, None, Some(bytes.as_mut_ptr() as _), Some(&mut size));
        }
    }
    among(on_the_bar, &bytes)
}
fn among(ids: &[String], bytes: &[u8]) -> Vec<String> {
    let read = |b: &[u8]| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).to_lowercase();
    // the names start at any byte
    let texts = [read(bytes), read(bytes.get(1..).unwrap_or_default())];
    let mut out: Vec<String> = vec![];
    for id in ids {
        let name = id.rsplit('\\').next().unwrap_or(id).to_lowercase();
        if !name.is_empty() && !out.contains(id) && texts.iter().any(|t| t.contains(&name)) {
            out.push(id.clone());
        }
    }
    out
}

/// A program as something of the shell: its name, its icon, how it opens.
pub fn item(id: &str, file: Option<&str>) -> Option<IShellItem> {
    let of = |p: &str| unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(p), None) }.ok();
    of(&format!(r"shell:AppsFolder\{id}")).or_else(|| of(file?)).or_else(|| id.contains(":\\").then(|| of(id)).flatten())
}
pub fn name(id: &str, file: Option<&str>) -> Option<String> {
    let n = unsafe { taken(item(id, file)?.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?) }?;
    Some(n.strip_suffix(".exe").unwrap_or(&n).to_string())
}
/// What the shortcut of a program opens, whatever it is.
pub fn opens(id: &str) -> Option<String> {
    let i: IShellItem2 = item(id, None)?.cast().ok()?;
    unsafe { taken(i.GetString(&PKEY_Link_TargetParsingPath).ok()?) }
}
/// The file that runs, when the program has one that others can start.
pub fn target(id: &str, file: Option<&str>) -> Option<String> {
    opens(id).or_else(|| file.map(String::from)).filter(|p| Path::new(p).extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && Path::new(p).is_file())
}

fn run(what: &str, with: &str, from: Option<&str>) -> bool {
    let from = from.map(HSTRING::from).unwrap_or_default();
    unsafe { ShellExecuteW(None, None, &HSTRING::from(what), &HSTRING::from(with), &from, SW_SHOWNORMAL) }.0 as isize > 32
}
/// Opens a program, or one more window of it.
pub fn launch(id: &str, file: Option<&str>) -> bool {
    // by its name it only shows the window that is already there
    if id.eq_ignore_ascii_case("Microsoft.Windows.Explorer") {
        return run("explorer.exe", "", None);
    }
    run(&format!(r"shell:AppsFolder\{id}"), "", None) || file.is_some_and(|f| run(f, "", None)) || (id.contains(":\\") && run(id, "", None))
}
pub fn start(file: &str, with: &str, from: Option<&str>) -> bool {
    run(file, with, from)
}
/// Opens files with a program: what dropping them on it means.
pub fn open_with(id: &str, file: Option<&str>, files: &[String]) -> bool {
    if id.eq_ignore_ascii_case("Microsoft.Windows.Explorer") {
        return files.iter().all(|f| if Path::new(f).is_dir() { run(f, "", None) } else { run("explorer.exe", &format!("/select,\"{f}\""), None) });
    }
    if id.contains('!') && !id.contains('\\') {
        let sent = || -> Result<()> {
            unsafe {
                let ids = files.iter().map(|f| SHGetIDListFromObject(&SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(f), None)?)).collect::<Result<Vec<_>>>()?;
                let list = SHCreateShellItemArrayFromIDLists(&ids.iter().map(|p| *p as *const _).collect::<Vec<_>>());
                ids.iter().for_each(|p| CoTaskMemFree(Some(*p as _)));
                let boss: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL)?;
                boss.ActivateForFile(&HSTRING::from(id), &list?, w!("open")).map(|_| ())
            }
        };
        return sent().is_ok();
    }
    // a name of a file cannot have quotes, so these are enough
    let all = files.iter().map(|f| format!("\"{f}\"")).collect::<Vec<_>>().join(" ");
    target(id, file).is_some_and(|t| run(&t, &all, None))
}

fn tell(h: HWND, what: u32) -> bool {
    unsafe { PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(what as usize), LPARAM(0)) }.is_ok()
}
/// Brings a window to the front. It only works for a program that just received a click or a key.
pub fn activate(h: isize) {
    let h = HWND(h as _);
    unsafe {
        if IsIconic(h).as_bool() && !tell(h, SC_RESTORE) {
            let _ = ShowWindowAsync(h, SW_RESTORE);
        }
        let top = GetLastActivePopup(h);
        let to = if IsWindowVisible(top).as_bool() { top } else { h };
        if !SetForegroundWindow(to).as_bool() {
            SwitchToThisWindow(to, true);
        }
    }
}
pub fn minimize(h: isize) {
    // a window of an administrator takes no messages from here, but this one door is open
    if !tell(HWND(h as _), SC_MINIMIZE) {
        let _ = unsafe { ShowWindowAsync(HWND(h as _), SW_MINIMIZE) };
    }
}
/// False when Windows did not let us ask.
pub fn close(h: isize) -> bool {
    tell(HWND(h as _), SC_CLOSE)
}
pub fn minimized(h: isize) -> bool {
    unsafe { IsIconic(HWND(h as _)) }.as_bool()
}

/// How many items the Recycle Bin has.
pub fn trash() -> i64 {
    let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut i) }.map(|_| i.i64NumItems).unwrap_or(0)
}

/// The number that a program writes before its title, as in "(3) Inbox".
pub fn count_in(title: &str) -> Option<u32> {
    let (n, rest) = title.trim_start().strip_prefix('(')?.split_once(')')?;
    let n = n.trim_end_matches('+');
    (n.len() <= 4 && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && !rest.trim().is_empty()).then(|| n.parse().ok()).flatten().filter(|n| *n > 0)
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn only_what_is_in_the_list_of_windows_is_pinned() {
        let mut b = vec![7u8];
        for s in ["File Explorer.lnk\0Microsoft.Windows.Explorer", "Tool.lnk\0C:\\Apps\\Tool.EXE\0", "Mail_abc!App"] {
            b.extend(s.encode_utf16().flat_map(u16::to_le_bytes));
            b.push(0);
        }
        let ids = ["Mail_abc!App", "Browser", "C:\\Apps\\tool.exe", "Microsoft.Windows.Explorer", "Mail_abc!App"].map(String::from);
        assert_eq!(among(&ids, &b), ["Mail_abc!App", "C:\\Apps\\tool.exe", "Microsoft.Windows.Explorer"]);
        assert!(among(&ids, &[]).is_empty());
    }

    #[test]
    fn a_number_before_the_title_is_a_count() {
        assert_eq!(count_in("(3) Inbox"), Some(3));
        assert_eq!(count_in("(99+) Chat"), Some(99));
        for t in ["(2)", "(a) list", "Chapter (3) of it", "(0) Inbox", "(20261) x", "( ) x", ""] {
            assert_eq!(count_in(t), None, "{t}");
        }
    }
}
