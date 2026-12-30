//! Cuts the taskbar down to its tray from outside: `SetWindowRgn` on `Shell_TrayWnd`. What is cut is not drawn and lets
//! the mouse through, and nothing of ours enters the Explorer.
use soleira_glass::gpu::fail;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// The boxes of the region a window has, if any. In build 26300 the taskbar is born with one, as big as itself.
pub fn of(h: HWND) -> Option<Vec<RECT>> {
    unsafe {
        let r = CreateRectRgn(0, 0, 0, 0);
        let kind = GetWindowRgn(h, r);
        let mut list = vec![];
        if kind != RGN_ERROR {
            let size = GetRegionData(r, 0, None) as usize;
            let mut data = vec![0u64; size.div_ceil(8)];
            GetRegionData(r, size as u32, Some(data.as_mut_ptr() as _));
            let head = &*(data.as_ptr() as *const RGNDATAHEADER);
            let first = (data.as_ptr() as *const u8).add(head.dwSize as usize) as *const RECT;
            list = (0..head.nCount as usize).map(|i| first.add(i).read_unaligned()).collect();
        }
        let _ = DeleteObject(r.into());
        (kind != RGN_ERROR).then_some(list)
    }
}
fn set(h: HWND, boxes: Option<&[RECT]>) -> bool {
    unsafe {
        let Some(boxes) = boxes else { return SetWindowRgn(h, None, true) != 0 };
        let all = CreateRectRgn(0, 0, 0, 0);
        for b in boxes {
            let one = CreateRectRgn(b.left, b.top, b.right, b.bottom);
            CombineRgn(Some(all), Some(all), Some(one), RGN_OR);
            let _ = DeleteObject(one.into());
        }
        // Windows keeps the region when it takes it
        let taken = SetWindowRgn(h, Some(all), true) != 0;
        if !taken {
            let _ = DeleteObject(all.into());
        }
        taken
    }
}

/// Leaves only the tray. A second program is watching before anything changes, and it knows what there was.
pub fn cut(tray: HWND) -> Result<Option<Vec<RECT>>> {
    let before = of(tray);
    let mut bar = RECT::default();
    unsafe { GetWindowRect(tray, &mut bar)? };
    let whole = RECT { left: 0, top: 0, right: bar.right - bar.left, bottom: bar.bottom - bar.top };
    if before.as_ref().is_some_and(|b| b[..] != [whole]) {
        return Err(fail("someone already cut the taskbar"));
    }
    let t = soleira_shell::parts::tray(tray).ok_or_else(|| fail("no tray"))?;
    let told = before.iter().flatten().map(|r| format!("{},{},{},{}", r.left, r.top, r.right, r.bottom)).collect::<Vec<_>>().join(";");
    std::process::Command::new(std::env::current_exe().unwrap()).args(["undo", &std::process::id().to_string(), &told]).spawn().map_err(|_| fail("no watcher"))?;
    std::thread::sleep(std::time::Duration::from_millis(150));
    if !set(tray, Some(&[RECT { left: t.left - bar.left, ..whole }])) {
        return Err(fail("the taskbar did not take the region"));
    }
    println!("before {before:?}, now {:?}", of(tray));
    Ok(before)
}
pub fn give_back(tray: HWND, before: &Option<Vec<RECT>>) -> bool {
    set(tray, before.as_deref());
    of(tray) == *before
}

/// `undo <process> <boxes>`: waits for it to end, in any way, and gives the taskbar back.
pub fn watch(args: &[String]) -> Result<()> {
    unsafe {
        let id = args.first().and_then(|a| a.parse().ok()).ok_or_else(|| fail("which process?"))?;
        if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, id) {
            WaitForSingleObject(p, INFINITE);
        }
        let tray = FindWindowW(w!("Shell_TrayWnd"), None)?;
        let before: Vec<RECT> = args.get(1).into_iter().flat_map(|a| a.split(';')).filter_map(|r| {
            let v: Vec<i32> = r.split(',').filter_map(|n| n.parse().ok()).collect();
            (v.len() == 4).then(|| RECT { left: v[0], top: v[1], right: v[2], bottom: v[3] })
        }).collect();
        let before = (!before.is_empty()).then_some(before);
        if of(tray) != before {
            give_back(tray, &before);
        }
    }
    Ok(())
}
