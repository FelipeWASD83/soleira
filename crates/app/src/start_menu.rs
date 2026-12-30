//! The way back that works without the program: an item in the Start menu that gives the taskbar of Windows back.
use crate::words::Lang;
use std::path::{Path, PathBuf};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::*;

fn target(file: &Path) -> Result<PathBuf> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.cast::<IPersistFile>()?.Load(&HSTRING::from(file), STGM_READ)?;
        let mut to = [0u16; 1024];
        link.GetPath(&mut to, std::ptr::null_mut(), 0)?;
        Ok(PathBuf::from(String::from_utf16_lossy(&to).trim_end_matches('\0')))
    }
}
fn write(file: &Path, exe: &Path, lang: Lang) -> Result<()> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(exe))?;
        link.SetArguments(w!("--restore"))?;
        link.SetDescription(&HSTRING::from(lang.give_back()))?;
        link.SetShowCmd(SW_SHOWNORMAL)?;
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(file), true)
    }
}

/// Puts the item there, once, in the language of the person. On a thread of its own: the disk may take long.
pub fn way_back(lang: Lang) {
    std::thread::spawn(move || {
        let (Some(roaming), Ok(exe)) = (std::env::var_os("APPDATA"), std::env::current_exe()) else { return };
        let folder = PathBuf::from(roaming).join("Microsoft\\Windows\\Start Menu\\Programs");
        let of = |l: Lang| folder.join(format!("{}.lnk", l.give_back()));
        let other = if lang == Lang::Pt { Lang::En } else { Lang::Pt };
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        // the one of the other language goes away only when it is ours
        if target(&of(other)).is_ok_and(|t| t.file_name() == exe.file_name()) {
            let _ = std::fs::remove_file(of(other));
        }
        if !target(&of(lang)).is_ok_and(|t| t == exe)
            && let Err(e) = write(&of(lang), &exe, lang)
        {
            crate::log(&format!("no item in the Start menu: {e}"));
        }
        unsafe { CoUninitialize() };
    });
}
