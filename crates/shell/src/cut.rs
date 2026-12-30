//! Cuts a taskbar down to its tray from outside, with the region every window can have. What is cut is not drawn and lets the
//! mouse through, and nothing of ours enters the Explorer.
//!
//! What the bar had before is written on the bar itself, as a property of its window: whoever comes later, even after both
//! processes died, knows what to give back, and a new bar starts clean.
use crate::bars;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

const NOTE: PCWSTR = w!("Soleira.Region");
/// the bar had no region at all
const NONE: isize = 1;
/// it had one as big as itself: in build 26300 it is born like that
const WHOLE: isize = 2;

/// The boxes of the region a window has, if any.
pub fn of(h: HWND) -> Option<Vec<RECT>> {
    unsafe {
        let r = CreateRectRgn(0, 0, 0, 0);
        let list = (GetWindowRgn(h, r) != RGN_ERROR).then(|| read(r));
        let _ = DeleteObject(r.into());
        list
    }
}
/// The boxes a region is made of: the same for the same shape, however it was built.
fn read(r: HRGN) -> Vec<RECT> {
    unsafe {
        let mut list = vec![];
        {
            let size = GetRegionData(r, 0, None) as usize;
            let mut data = vec![0u64; size.div_ceil(8)];
            if GetRegionData(r, size as u32, Some(data.as_mut_ptr() as _)) != 0 {
                let head = &*(data.as_ptr() as *const RGNDATAHEADER);
                let first = (data.as_ptr() as *const u8).add(head.dwSize as usize) as *const RECT;
                list = (0..head.nCount as usize).map(|i| first.add(i).read_unaligned()).collect();
            }
        }
        list
    }
}
fn join(boxes: &[RECT]) -> HRGN {
    unsafe {
        let all = CreateRectRgn(0, 0, 0, 0);
        for b in boxes {
            let one = CreateRectRgn(b.left, b.top, b.right, b.bottom);
            CombineRgn(Some(all), Some(all), Some(one), RGN_OR);
            let _ = DeleteObject(one.into());
        }
        all
    }
}
fn set(h: HWND, boxes: Option<&[RECT]>) -> bool {
    unsafe {
        let Some(boxes) = boxes else { return SetWindowRgn(h, None, true) != 0 };
        let all = join(boxes);
        // Windows keeps the region when it takes it
        let taken = SetWindowRgn(h, Some(all), true) != 0;
        if !taken {
            let _ = DeleteObject(all.into());
        }
        taken
    }
}
fn whole(h: HWND) -> Option<RECT> {
    bars::rect(h).map(|r| RECT { left: 0, top: 0, right: r.right - r.left, bottom: r.bottom - r.top })
}
pub fn is_cut(h: HWND) -> bool {
    !unsafe { GetPropW(h, NOTE) }.is_invalid()
}

/// Leaves only `boxes`, in pixels from the corner of the bar. It may wait for the Explorer.
pub fn keep(h: HWND, boxes: &[RECT]) -> std::result::Result<(), &'static str> {
    let now = of(h);
    if !is_cut(h) {
        let note = match &now {
            None => NONE,
            Some(b) if whole(h).is_some_and(|w| b[..] == [w]) => WHOLE,
            _ => return Err("someone else cut this bar"),
        };
        unsafe { SetPropW(h, NOTE, Some(HANDLE(note as _))) }.map_err(|_| "the bar did not take the note")?;
    }
    let same = now.is_some_and(|n| {
        let want = join(boxes);
        let same = read(want) == n;
        let _ = unsafe { DeleteObject(want.into()) };
        same
    });
    if same || set(h, Some(boxes)) { Ok(()) } else { Err("the bar did not take the region") }
}
/// The bar whole again. True when there was something to give back.
pub fn give_back(h: HWND) -> bool {
    let note = unsafe { GetPropW(h, NOTE) }.0 as isize;
    if note == 0 {
        return false;
    }
    let boxes = whole(h).filter(|_| note == WHOLE);
    set(h, boxes.as_ref().map(std::slice::from_ref));
    let _ = unsafe { RemovePropW(h, NOTE) };
    true
}
/// Every bar, whoever cut it.
pub fn give_all_back() -> usize {
    bars::all().iter().filter(|b| give_back(b.hwnd)).count()
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn a_window_gets_back_exactly_what_it_had() {
        let h = unsafe { CreateWindowExW(Default::default(), w!("STATIC"), None, WS_POPUP, -9000, -9000, 600, 48, None, None, None, None) }.unwrap();
        let tray = RECT { left: 500, top: 0, right: 600, bottom: 48 };
        let strip = RECT { left: 0, top: 0, right: 600, bottom: 2 };
        for before in [None, Some(vec![RECT { left: 0, top: 0, right: 600, bottom: 48 }])] {
            set(h, before.as_deref());
            assert_eq!(of(h), before);
            keep(h, &[tray]).unwrap();
            assert_eq!(of(h), Some(vec![tray]));
            // cut again with another shape: the first note is the one that counts
            keep(h, &[strip, RECT { top: 2, ..tray }]).unwrap();
            assert!(is_cut(h) && give_back(h));
            assert_eq!(of(h), before);
            assert!(!is_cut(h) && !give_back(h));
        }
        // a region of somebody else is not ours to change
        set(h, Some(&[tray]));
        assert!(keep(h, &[strip]).is_err() && of(h) == Some(vec![tray]));
        let _ = unsafe { DestroyWindow(h) };
    }
}
