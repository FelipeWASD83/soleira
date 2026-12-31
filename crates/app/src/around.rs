//! How Windows is now: theme, accent, the wishes of the person about movement and transparency, and its version.
use crate::style::Around;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::Win32::Foundation::TRUE;
use windows::core::*;

/// Builds where the batteries of the Sandbox and the photos of the real screen passed. Any other starts carefully.
const CHECKED: [&str; 1] = ["26300.10251"];

fn number(root: HKEY, key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let (mut v, mut size) = (0u32, 4u32);
    unsafe { RegGetValueW(root, key, name, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut size)) }.is_ok().then_some(v)
}

pub fn look() -> Around {
    let personal = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    // written as alpha, blue, green, red
    let c = number(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor")).unwrap_or(0xffd47800);
    Around {
        light: number(HKEY_CURRENT_USER, personal, w!("SystemUsesLightTheme")) == Some(1),
        solid: number(HKEY_CURRENT_USER, personal, w!("EnableTransparency")) == Some(0),
        accent: [c & 255, c >> 8 & 255, c >> 16 & 255].map(|v| v as f32 / 255.0),
        paper: None,
        song: None,
    }
}
/// The theme of the windows of the programs, which may be another than the one of the taskbar.
pub fn light_windows() -> bool {
    number(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme")) == Some(1)
}
/// The person asked for less movement.
pub fn calm() -> bool {
    let mut on = TRUE;
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as _), Default::default()) };
    !on.as_bool()
}
/// In high contrast the bar of Windows is the right one.
pub fn high_contrast() -> bool {
    let mut h = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, h.cbSize, Some(&mut h as *mut _ as _), Default::default()) }.is_ok() && h.dwFlags.contains(HCF_HIGHCONTRASTON)
}

pub fn build() -> String {
    let key = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
    let mut text = [0u16; 32];
    let mut size = size_of_val(&text) as u32;
    let _ = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key, w!("CurrentBuild"), RRF_RT_REG_SZ, None, Some(text.as_mut_ptr() as _), Some(&mut size)) };
    let end = text.iter().position(|c| *c == 0).unwrap_or(0);
    format!("{}.{}", String::from_utf16_lossy(&text[..end]), number(HKEY_LOCAL_MACHINE, key, w!("UBR")).unwrap_or(0))
}
pub fn checked(build: &str) -> bool {
    CHECKED.contains(&build)
}
