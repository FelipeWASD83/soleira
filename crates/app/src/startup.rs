//! Starting with Windows, for this user, the way the other apps of Desktop Glow do it: one value in the Run key. When the
//! person turns it off in the Task Manager, Windows writes that in another key, and it is respected.

use std::io;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ};

const NAME: PCWSTR = w!("Soleira");

/// Another configuration is a test.
fn elsewhere() -> bool {
    std::env::var_os("SOLEIRA_HOME").is_some_and(|v| !v.is_empty())
}
/// A Soleira that lives in another folder is a test, and never touches the one that starts with Windows.
fn root() -> &'static str {
    if elsewhere() { r"Software\SoleiraElsewhere" } else { r"Software\Microsoft\Windows\CurrentVersion" }
}

pub fn is_on() -> bool {
    is_on_in(root())
}

pub fn set(on: bool) -> io::Result<()> {
    set_in(root(), on, &format!("\"{}\" --startup", std::env::current_exe()?.display()))
}

fn run(root: &str) -> HSTRING {
    format!(r"{root}\Run").into()
}
fn approved(root: &str) -> HSTRING {
    format!(r"{root}\Explorer\StartupApproved\Run").into()
}
fn done(e: WIN32_ERROR) -> io::Result<()> {
    if e.is_ok() || e == ERROR_FILE_NOT_FOUND { Ok(()) } else { Err(io::Error::from_raw_os_error(e.0 as i32)) }
}

fn is_on_in(root: &str) -> bool {
    unsafe {
        if RegGetValueW(HKEY_CURRENT_USER, &run(root), NAME, RRF_RT_REG_SZ, None, None, None).is_err() {
            return false;
        }
        let (mut state, mut size) = ([0u8; 12], 12u32);
        let said = RegGetValueW(HKEY_CURRENT_USER, &approved(root), NAME, RRF_RT_REG_BINARY, None, Some(state.as_mut_ptr() as *mut _), Some(&mut size));
        // an odd first byte is "turned off"
        said.is_err() || state[0] & 1 == 0
    }
}

fn set_in(root: &str, on: bool, command: &str) -> io::Result<()> {
    unsafe {
        // what the Task Manager said before does not matter any more: the person has just decided here
        done(RegDeleteKeyValueW(HKEY_CURRENT_USER, &approved(root), NAME))?;
        if !on {
            return done(RegDeleteKeyValueW(HKEY_CURRENT_USER, &run(root), NAME));
        }
        let text: Vec<u16> = command.encode_utf16().chain([0]).collect();
        done(RegSetKeyValueW(HKEY_CURRENT_USER, &run(root), NAME, REG_SZ.0, Some(text.as_ptr() as *const _), text.len() as u32 * 2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Registry::{RegDeleteTreeW, REG_BINARY};

    #[test]
    fn on_off_and_turned_off_in_the_task_manager() {
        let root = format!(r"Software\SoleiraTest{}", std::process::id());
        assert!(!is_on_in(&root));
        set_in(&root, true, "\"C:\\a b\\Soleira.exe\" --startup").unwrap();
        assert!(is_on_in(&root));
        let off = [3u8, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8];
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &approved(&root), NAME, REG_BINARY.0, Some(off.as_ptr() as *const _), 12) }.ok().unwrap();
        assert!(!is_on_in(&root));
        set_in(&root, true, "x").unwrap();
        assert!(is_on_in(&root));
        set_in(&root, false, "x").unwrap();
        set_in(&root, false, "x").unwrap();
        assert!(!is_on_in(&root));
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(root.as_str())) }.ok().unwrap();
    }
}
