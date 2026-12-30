//! Finds the parts of the taskbar by what they are, through the accessibility of Windows: reading only, from outside.
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::core::*;

/// Class and place of each button of a taskbar.
pub fn buttons(bar: HWND) -> Result<Vec<(String, RECT)>> {
    unsafe {
        let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let ask = ui.CreateCacheRequest()?;
        ask.AddProperty(UIA_ClassNamePropertyId)?;
        ask.AddProperty(UIA_BoundingRectanglePropertyId)?;
        let all = ui.ElementFromHandle(bar)?.FindAllBuildCache(TreeScope_Descendants, &ui.CreateTrueCondition()?, &ask)?;
        (0..all.Length()?)
            .map(|i| {
                let e = all.GetElement(i)?;
                Ok((String::from_utf16_lossy(&e.CachedClassName()?), e.CachedBoundingRectangle()?))
            })
            .collect()
    }
}

/// The programs on the taskbar, in its order: the name Windows knows each one by (AppUserModelID).
pub fn apps(bar: HWND) -> Result<Vec<String>> {
    unsafe {
        let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let ask = ui.CreateCacheRequest()?;
        ask.AddProperty(UIA_AutomationIdPropertyId)?;
        let all = ui.ElementFromHandle(bar)?.FindAllBuildCache(TreeScope_Descendants, &ui.CreateTrueCondition()?, &ask)?;
        Ok((0..all.Length()?).filter_map(|i| Some(String::from_utf16_lossy(&all.GetElement(i).ok()?.CachedAutomationId().ok()?))).filter_map(|s| Some(s.strip_prefix("Appid: ")?.to_string())).collect())
    }
}

fn around(bar: HWND, mine: impl Fn(&str) -> bool) -> Option<RECT> {
    let list = buttons(bar).ok()?;
    list.iter().filter(|(c, r)| mine(c) && r.right > r.left).map(|x| x.1).reduce(|a, b| RECT { left: a.left.min(b.left), top: a.top.min(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom) })
}
/// The box around the Start button, the search and the programs.
pub fn programs(bar: HWND) -> Option<RECT> {
    around(bar, |c| c == "ToggleButton" || (c.starts_with("Taskbar.") && c.contains("Button")))
}
/// The box around the clock, the network, the sound and the icons next to them.
pub fn tray(bar: HWND) -> Option<RECT> {
    around(bar, |c| c.starts_with("SystemTray."))
}

pub fn run() -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        for m in soleira_glass::monitor::all() {
            let Some(bar) = crate::veil::bar_of(&m) else { continue };
            let start = std::time::Instant::now();
            let list = buttons(bar)?;
            println!("{m:?}: {} parts in {:.0} ms\n  programs {:?}\n  tray {:?}", list.len(), start.elapsed().as_secs_f64() * 1000.0, programs(bar), tray(bar));
            println!("  apps {:?}", apps(bar)?);
            for (c, r) in list {
                println!("  {c} [{} {} {} {}]", r.left, r.top, r.right, r.bottom);
            }
        }
    }
    Ok(())
}
