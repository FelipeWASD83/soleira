//! The watcher: a second process, small and with no window, that can end the program and give the taskbar back even when
//! the program is stuck. Ending the program is enough: its windows go with it, and the piece in the Explorer undoes what
//! it did when it sees that its owner is gone.
use crate::config::{Brake, Config};
use crate::works;
use soleira_shell::bars;
use soleira_shell::tap::Tap;
use std::collections::VecDeque;
use std::os::windows::process::CommandExt;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// Two falls inside this are one too many.
const FEW_MINUTES: Duration = Duration::from_secs(5 * 60);
/// A build of Windows nobody checked is proven after running this long with no fall, and one fall before it is enough.
pub const TRIAL: Duration = Duration::from_secs(3 * 60);
/// Set by the watcher when another program already has the shortcut.
pub const NO_KEY: PCWSTR = w!("Local\\Soleira.NoKey");

/// Counts the falls of the Explorer.
struct Falls {
    since: Instant,
    careful: bool,
    list: VecDeque<Instant>,
}
impl Falls {
    fn add(&mut self, now: Instant) -> Option<Brake> {
        self.list.push_back(now);
        self.list.retain(|t| now - *t <= FEW_MINUTES);
        if self.list.len() >= 2 {
            Some(Brake::Falls)
        } else if self.careful && now - self.since <= TRIAL {
            Some(Brake::NewWindows)
        } else {
            None
        }
    }
}

pub fn processes(name: &str) -> Vec<u32> {
    let mut list = vec![];
    unsafe {
        let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return list };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(all, &mut e).is_ok();
        while more {
            let end = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            if String::from_utf16_lossy(&e.szExeFile[..end]).eq_ignore_ascii_case(name) {
                list.push(e.th32ProcessID);
            }
            more = Process32NextW(all, &mut e).is_ok();
        }
        let _ = CloseHandle(all);
    }
    list
}

/// Starts this same program with other orders, tied to nobody.
pub fn launch(args: &[&str]) -> Option<std::process::Child> {
    const DETACHED: u32 = 0x8;
    std::process::Command::new(std::env::current_exe().ok()?).args(args).creation_flags(DETACHED).spawn().ok()
}

/// Ends them and gives the taskbar back at once. Only then it waits for them to be really gone.
fn end(list: &[u32], c: &mut Config) {
    let tap = Tap::new();
    let all: Vec<HANDLE> = list.iter().filter_map(|pid| unsafe { OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, *pid) }.ok()).collect();
    for p in &all {
        let _ = unsafe { TerminateProcess(*p, 7) };
    }
    crate::log(&format!("ended {list:?}, and the piece gave it back: {:?}", tap.ok().and_then(|t| t.rescue())));
    works::give_back(c);
    for p in all {
        unsafe {
            WaitForSingleObject(p, 3000);
            let _ = CloseHandle(p);
        }
    }
}

/// `--restore`, the item in the Start menu: the taskbar of Windows comes back now, whatever state the program is in.
pub fn restore() {
    let mut c = Config::load();
    c.on = false;
    c.save();
    let me = std::process::id();
    let mut others = processes("Soleira.exe");
    others.retain(|p| *p != me);
    end(&others, &mut c);
    launch(&["--resting"]);
}

/// `--guard <process> <careful>`
pub fn run(main: u32, careful: bool) {
    let _ = unsafe { SetPriorityClass(GetCurrentProcess(), ABOVE_NORMAL_PRIORITY_CLASS) };
    let Ok(program) = (unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, main) }) else { return };
    // for as long as this lives the page has its name, and whoever comes to give the taskbar back finds it
    let _page = Tap::new();
    let stop = |why: Option<Brake>| {
        end(&[main], &mut Config::load());
        // read only now: the program could save choices until it ended
        let mut c = Config::load();
        c.on = false;
        c.brake = why;
        c.save();
        launch(&["--resting"]);
    };
    let key = unsafe { RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, VK_B.0 as u32) };
    if key.is_err()
        && let Ok(e) = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, NO_KEY) }
    {
        let _ = unsafe { SetEvent(e) };
    }
    let mut falls = Falls { since: Instant::now(), careful, list: VecDeque::new() };
    let open = |pid: u32| unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }.ok();
    let mut explorer = bars::explorer().and_then(open);
    loop {
        // without an Explorer it looks for the next one twice a second, and only then
        let handles: Vec<HANDLE> = [Some(program), explorer].into_iter().flatten().collect();
        let woke = unsafe { MsgWaitForMultipleObjects(Some(&handles), false, if explorer.is_some() { INFINITE } else { 500 }, QS_ALLINPUT) };
        if woke == WAIT_OBJECT_0 {
            // whatever way it ended, nothing of the bar stays cut
            return works::give_back(&mut Config::load());
        }
        if woke.0 == WAIT_OBJECT_0.0 + 1 && explorer.is_some() {
            let _ = unsafe { CloseHandle(explorer.take().unwrap()) };
            if let Some(why) = falls.add(Instant::now()) {
                return stop(Some(why));
            }
        }
        if explorer.is_none() {
            explorer = bars::explorer().and_then(open);
        }
        let mut m = MSG::default();
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            if m.message == WM_HOTKEY {
                return stop(None);
            }
            let _ = unsafe { DispatchMessageW(&m) };
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn two_falls_in_a_few_minutes_stop_it_and_far_ones_do_not() {
        let t = Instant::now();
        let min = |m: u64| t + Duration::from_secs(m * 60);
        let mut f = Falls { since: t, careful: false, list: VecDeque::new() };
        assert_eq!(f.add(min(1)), None);
        assert_eq!(f.add(min(20)), None);
        assert_eq!(f.add(min(23)), Some(Brake::Falls));
        // a new Windows: one is enough at the start, and later it is like any other
        let new = || Falls { since: t, careful: true, list: VecDeque::new() };
        assert_eq!(new().add(min(1)), Some(Brake::NewWindows));
        assert_eq!(new().add(min(10)), None);
    }
}
