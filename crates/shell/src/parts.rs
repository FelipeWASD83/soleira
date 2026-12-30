//! Finds the parts of the taskbar by what they are, through the accessibility of Windows: reading only, from outside.
//! It asks the Explorer and waits for it, so it belongs on a thread that may wait.
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::core::*;

/// Class and place of each part of a taskbar.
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

/// What the bar is made of, in blocks. In pixels from its corner, so that it is still true when the bar slides away.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Parts {
    /// Start, search and programs. Far from each other they are more than one block: the weather in the corner, for
    /// example. The one with the Start button comes first.
    pub programs: Vec<RECT>,
    /// clock, network, sound and the icons next to them
    pub tray: Option<RECT>,
}

fn is_program(class: &str) -> bool {
    class == "ToggleButton" || (class.starts_with("Taskbar.") && class.contains("Button"))
}
fn is_tray(class: &str) -> bool {
    class.starts_with("SystemTray.")
}
fn join(a: RECT, b: RECT) -> RECT {
    RECT { left: a.left.min(b.left), top: a.top.min(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom) }
}

impl Parts {
    /// `apart`: how far two buttons must be to belong to different blocks.
    pub fn from(list: &[(String, RECT)], bar: &RECT, apart: i32) -> Parts {
        // what does not fit on the bar is in its tree too, with no size or out of it
        let here = |r: &RECT| r.right > r.left && r.bottom > r.top && r.left < bar.right && r.right > bar.left && r.top < bar.bottom && r.bottom > bar.top;
        let upright = bar.bottom - bar.top > bar.right - bar.left;
        let from = |r: &RECT| if upright { r.top } else { r.left };
        let to = |r: &RECT| if upright { r.bottom } else { r.right };
        let mut all: Vec<_> = list.iter().filter(|(c, r)| is_program(c) && here(r)).collect();
        // the first of them is Start, wherever it is
        let start = all.iter().find(|(c, _)| c == "ToggleButton").map(|x| x.1);
        all.sort_by_key(|x| from(&x.1));
        let mut programs: Vec<RECT> = vec![];
        for (_, r) in all {
            match programs.last_mut() {
                Some(l) if from(r) - to(l) < apart => *l = join(*l, *r),
                _ => programs.push(*r),
            }
        }
        if let Some(s) = start {
            programs.sort_by_key(|b| !(from(b) <= from(&s) && to(b) >= to(&s)));
        }
        Parts { programs, tray: list.iter().filter(|(c, r)| is_tray(c) && here(r)).map(|x| x.1).reduce(join) }
    }
    /// Where the programs will stop. While the buttons slide to their places one end is already right and the other is
    /// not, and a taskbar in the middle of the monitor stays in the middle: so the right end tells the other. `old` is
    /// what was seen before this. Who sees the same thing twice should believe it as it is.
    pub fn settled(&self, old: &Parts, bar: &RECT) -> Parts {
        let upright = bar.bottom - bar.top > bar.right - bar.left;
        let ends = |r: &RECT| if upright { (r.top, r.bottom) } else { (r.left, r.right) };
        let (first, last) = ends(bar);
        let (middle, thick) = ((first + last) / 2, if upright { bar.right - bar.left } else { bar.bottom - bar.top });
        let centered = |r: &RECT| (ends(r).0 + ends(r).1 - 2 * middle).abs() <= 6;
        let (Some(was), Some(now)) = (old.programs.first(), self.programs.first()) else { return self.clone() };
        if !centered(was) || centered(now) {
            return self.clone();
        }
        let (a, b) = ends(now);
        let more = (b - a) - (ends(was).1 - ends(was).0);
        let half = if more.abs() < thick / 4 {
            (ends(was).1 - ends(was).0) / 2
        } else if more > 0 {
            (middle - a).max(b - middle)
        } else {
            (middle - a).min(b - middle)
        };
        let mut to = self.clone();
        let r = &mut to.programs[0];
        if upright { (r.top, r.bottom) = (middle - half, middle + half) } else { (r.left, r.right) = (middle - half, middle + half) }
        to
    }
    /// None when the bar is hidden or on the move: Windows says nonsense about its buttons then.
    pub fn read(bar: HWND, monitor: &RECT, apart: i32) -> Option<Parts> {
        let at = crate::bars::rect(bar).filter(|r| !crate::bars::away(r, monitor))?;
        let list = buttons(bar).ok()?;
        if crate::bars::rect(bar) != Some(at) {
            return None;
        }
        let home = |r: RECT| RECT { left: r.left - at.left, top: r.top - at.top, right: r.right - at.left, bottom: r.bottom - at.top };
        let list: Vec<_> = list.into_iter().map(|(c, r)| (c, home(r))).collect();
        Some(Parts::from(&list, &home(at), apart))
    }
}

/// The box around the Start button, the search and the programs.
pub fn programs(bar: HWND) -> Option<RECT> {
    buttons(bar).ok()?.into_iter().filter(|(c, r)| is_program(c) && r.right > r.left).map(|x| x.1).reduce(join)
}
/// The box around the clock, the network, the sound and the icons next to them.
pub fn tray(bar: HWND) -> Option<RECT> {
    buttons(bar).ok()?.into_iter().filter(|(c, r)| is_tray(c) && r.right > r.left).map(|x| x.1).reduce(join)
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn programs_and_tray_are_told_apart_by_what_they_are() {
        let r = |l, rr| RECT { left: l, top: 1380, right: rr, bottom: 1440 };
        let bar = r(0, 3440);
        let n = |c: &str, a, b| (c.to_string(), r(a, b));
        let list = [n("Taskbar.TaskbarFrameAutomationPeer", 0, 3440), n("Taskbar.WidgetsButton", 5, 200), n("ToggleButton", 1527, 1583), n("ToggleButton", 1583, 1638), n("Taskbar.TaskListButtonAutomationPeer", 1638, 1693), n("SystemTray.NormalButton", 3123, 3163), n("SystemTray.ShowDesktopButton", 3425, 3440), n("SystemTray.NormalButton", 0, 0), n("TrayNotifyWnd", 3000, 3440)];
        let p = Parts::from(&list, &bar, 60);
        assert_eq!(p.programs, [r(1527, 1693), r(5, 200)]);
        assert_eq!(p.tray, Some(r(3123, 3440)));
        assert_eq!(Parts::from(&[], &bar, 60), Parts::default());
    }

    #[test]
    fn the_end_that_stopped_tells_where_the_other_will() {
        // numbers of a real taskbar where a program was opened
        let bar = RECT { left: 0, top: 1042, right: 2734, bottom: 1102 };
        let p = |l, r| Parts { programs: vec![RECT { left: l, top: 1042, right: r, bottom: 1102 }], tray: None };
        assert_eq!(p(1109, 1645).settled(&p(1116, 1618), &bar), p(1089, 1645));
        assert_eq!(p(1110, 1615).settled(&p(1116, 1618), &bar), p(1116, 1618));
        assert_eq!(p(1116, 1618).settled(&p(1089, 1645), &bar), p(1116, 1618));
        // buttons on the left: nothing to guess
        assert_eq!(p(0, 600).settled(&p(0, 540), &bar), p(0, 600));
    }
}
