//! A plain window of ours under the taskbar, so that a proof knows what is behind the glass and that it stands still.
use std::cell::{Cell, RefCell};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

thread_local!(static AT: Cell<i32> = const { Cell::new(0) });
thread_local!(static BITS: RefCell<(i32, i32, Vec<u8>)> = const { RefCell::new((0, 0, Vec::new())) });

pub struct Cover(HWND);

unsafe extern "system" fn paint(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                BITS.with_borrow(|(w, h, bits)| {
                    let head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: *w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
                    for x in [-AT.get(), w - AT.get()] {
                        SetDIBitsToDevice(dc, x, 0, *w as u32, *h as u32, 0, 0, 0, *h as u32, bits.as_ptr() as _, &head, DIB_RGB_COLORS);
                    }
                });
                let _ = EndPaint(h, &p);
                LRESULT(0)
            }
            WM_TIMER => {
                AT.set((AT.get() + 3) % BITS.with_borrow(|b| b.0.max(1)));
                let _ = InvalidateRect(Some(h), None, false);
                LRESULT(0)
            }
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            _ => DefWindowProcW(h, msg, w, l),
        }
    }
}

impl Cover {
    /// `what`: flat, color, dark, light or text. `moving`: it scrolls to the left without stopping.
    pub fn new(what: &str, r: RECT, moving: bool) -> Cover {
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let img = crate::picture::wall(what, w as u32, h as u32);
        BITS.set((w, h, img.pixels().flat_map(|p| [p[2], p[1], p[0], 255]).collect()));
        unsafe {
            let me: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
            let class = WNDCLASSW { lpfnWndProc: Some(paint), hInstance: me, lpszClassName: w!("SoleiraCover"), ..Default::default() };
            RegisterClassW(&class);
            let made = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.lpszClassName, w!("Soleira"), WS_POPUP, r.left, r.top, w, h, None, None, Some(me), None).unwrap_or_default();
            let _ = SetWindowPos(made, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
            let _ = UpdateWindow(made);
            if moving {
                SetTimer(Some(made), 1, 10, None);
            }
            Cover(made)
        }
    }
}
impl Drop for Cover {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}
