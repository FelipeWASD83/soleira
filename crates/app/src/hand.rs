//! A window that shows nothing and only takes the mouse, with the exact shape of what is drawn under it. What people see
//! lets every click through; what they can touch is here, and beside it the click goes to whatever is behind.
use std::cell::{Cell, RefCell};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}
/// Places are of the screen.
#[derive(Clone, Debug, PartialEq)]
pub enum Touch {
    Move(i32, i32),
    Leave,
    Down(Button, i32, i32),
    Up(Button, i32, i32),
    /// somebody took the mouse from here in the middle of a click
    Lost,
    Key(u16),
    /// it had the keyboard and another window took it
    Blur,
    /// files held over it
    Over(i32, i32),
    Away,
    Drop(i32, i32, Vec<String>),
}

thread_local! {
    static TOUCHED: RefCell<Vec<(isize, Touch)>> = const { RefCell::new(vec![]) };
    static INSIDE: Cell<isize> = const { Cell::new(0) };
    /// what would happen to files dropped now: the answer must be ready when Windows asks
    static ANSWER: Cell<DROPEFFECT> = const { Cell::new(DROPEFFECT_NONE) };
}
fn touched(h: HWND, t: Touch) {
    TOUCHED.with_borrow_mut(|l| {
        // only the last place matters
        if let (Some((o, Touch::Move(..))), Touch::Move(..)) = (l.last(), &t)
            && *o == h.0 as isize
        {
            l.pop();
        }
        l.push((h.0 as isize, t));
    });
}
/// What happened since the last time, with the window it happened on.
pub fn all() -> Vec<(isize, Touch)> {
    TOUCHED.take()
}
pub fn answer(open: bool) {
    ANSWER.set(if open { DROPEFFECT_COPY | DROPEFFECT_LINK | DROPEFFECT_MOVE } else { DROPEFFECT_NONE });
}
pub fn held(key: VIRTUAL_KEY) -> bool {
    (unsafe { GetKeyState(key.0 as i32) }) < 0
}

#[implement(IDropTarget)]
struct Target(isize);
fn files() -> FORMATETC {
    FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 }
}
impl Target_Impl {
    fn choose(&self, to: *mut DROPEFFECT, inside: bool) {
        let offered = unsafe { *to } & ANSWER.get();
        // opening leaves the file where it is: say so when the other side lets us
        let picked = [DROPEFFECT_LINK, DROPEFFECT_COPY, DROPEFFECT_MOVE].into_iter().find(|e| offered.contains(*e)).filter(|_| inside).unwrap_or(DROPEFFECT_NONE);
        unsafe { *to = picked };
    }
}
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, at: &POINTL, to: *mut DROPEFFECT) -> Result<()> {
        let good = data.as_ref().is_some_and(|d| unsafe { d.QueryGetData(&files()) } == S_OK);
        INSIDE.set(if good { self.0 } else { 0 });
        if good {
            touched(HWND(self.0 as _), Touch::Over(at.x, at.y));
        }
        self.choose(to, good);
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, at: &POINTL, to: *mut DROPEFFECT) -> Result<()> {
        let good = INSIDE.get() == self.0;
        if good {
            touched(HWND(self.0 as _), Touch::Over(at.x, at.y));
        }
        self.choose(to, good);
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        INSIDE.set(0);
        touched(HWND(self.0 as _), Touch::Away);
        Ok(())
    }
    fn Drop(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, at: &POINTL, to: *mut DROPEFFECT) -> Result<()> {
        INSIDE.set(0);
        self.choose(to, true);
        let mut list = vec![];
        if let Some(d) = data.as_ref()
            && unsafe { *to } != DROPEFFECT_NONE
        {
            unsafe {
                let mut m = d.GetData(&files())?;
                let h = HDROP(m.u.hGlobal.0);
                for i in 0..DragQueryFileW(h, u32::MAX, None).min(200) {
                    let mut name = vec![0u16; DragQueryFileW(h, i, None) as usize + 1];
                    let n = DragQueryFileW(h, i, Some(&mut name)) as usize;
                    list.push(String::from_utf16_lossy(&name[..n]));
                }
                ReleaseStgMedium(&mut m);
            }
        }
        // a move would make the other side delete the file after this: what happens to it is only ours to say
        if unsafe { *to } == DROPEFFECT_MOVE {
            unsafe { *to = DROPEFFECT_NONE };
        }
        touched(HWND(self.0 as _), if list.is_empty() { Touch::Away } else { Touch::Drop(at.x, at.y, list) });
        Ok(())
    }
}

unsafe extern "system" fn feel(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let at = || {
        let mut p = POINT { x: (l.0 & 0xffff) as i16 as i32, y: (l.0 >> 16 & 0xffff) as i16 as i32 };
        let _ = unsafe { ClientToScreen(h, &mut p) };
        (p.x, p.y)
    };
    let down = |b| {
        unsafe { SetCapture(h) };
        let (x, y) = at();
        touched(h, Touch::Down(b, x, y));
    };
    let up = |b| {
        let (x, y) = at();
        touched(h, Touch::Up(b, x, y));
        let _ = unsafe { ReleaseCapture() };
    };
    match msg {
        WM_MOUSEMOVE => {
            let _ = unsafe { TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }) };
            let (x, y) = at();
            touched(h, Touch::Move(x, y));
        }
        WM_MOUSELEAVE => touched(h, Touch::Leave),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => down(Button::Left),
        WM_RBUTTONDOWN | WM_RBUTTONDBLCLK => down(Button::Right),
        WM_MBUTTONDOWN | WM_MBUTTONDBLCLK => down(Button::Middle),
        WM_LBUTTONUP => up(Button::Left),
        WM_RBUTTONUP => up(Button::Right),
        WM_MBUTTONUP => up(Button::Middle),
        WM_CAPTURECHANGED if l.0 != h.0 as isize => touched(h, Touch::Lost),
        WM_KEYDOWN => touched(h, Touch::Key(w.0 as u16)),
        WM_KILLFOCUS => touched(h, Touch::Blur),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_SETCURSOR => {
            let _ = unsafe { SetCursor(LoadCursorW(None, IDC_ARROW).ok()) };
            return LRESULT(1);
        }
        WM_ERASEBKGND => return LRESULT(1),
        _ => return unsafe { DefWindowProcW(h, msg, w, l) },
    }
    LRESULT(0)
}

pub struct Hand {
    pub hwnd: HWND,
    place: RECT,
    shape: Vec<(RECT, i32)>,
    shown: bool,
}
impl Hand {
    /// Hidden. `name` is what assistants read.
    pub fn new(name: &str) -> Result<Hand> {
        static ONCE: std::sync::Once = std::sync::Once::new();
        let me: HINSTANCE = unsafe { GetModuleHandleW(None)? }.into();
        ONCE.call_once(|| unsafe {
            RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style: CS_DBLCLKS, lpfnWndProc: Some(feel), hInstance: me, lpszClassName: w!("SoleiraHand"), ..Default::default() });
        });
        unsafe {
            let hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("SoleiraHand"), &HSTRING::from(name), WS_POPUP, 0, 0, 8, 8, None, None, Some(me), None)?;
            let t: IDropTarget = Target(hwnd.0 as isize).into();
            let _ = RegisterDragDrop(hwnd, &t);
            Ok(Hand { hwnd, place: RECT::default(), shape: vec![], shown: false })
        }
    }
    /// Boxes with round corners, in pixels of the screen, inside `place`. Cheap when nothing changed.
    pub fn shape(&mut self, place: RECT, boxes: &[(RECT, i32)]) {
        if place != self.place {
            self.place = place;
            let _ = unsafe { SetWindowPos(self.hwnd, None, place.left, place.top, place.right - place.left, place.bottom - place.top, SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOREDRAW) };
            self.shape.clear();
        }
        if boxes != self.shape {
            self.shape = boxes.to_vec();
            unsafe {
                let all = CreateRectRgn(0, 0, 0, 0);
                for (b, round) in boxes {
                    let one = CreateRoundRectRgn(b.left - place.left, b.top - place.top, b.right - place.left + 1, b.bottom - place.top + 1, *round * 2, *round * 2);
                    CombineRgn(Some(all), Some(all), Some(one), RGN_OR);
                    let _ = DeleteObject(one.into());
                }
                if SetWindowRgn(self.hwnd, Some(all), false) == 0 {
                    let _ = DeleteObject(all.into());
                }
            }
        }
    }
    pub fn show(&mut self, on: bool) {
        if on != self.shown {
            self.shown = on;
            let _ = unsafe { ShowWindow(self.hwnd, if on { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
        }
    }
    pub fn raise(&self) {
        let _ = unsafe { SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER) };
    }
    pub fn shown(&self) -> bool {
        self.shown
    }
    /// Takes the keyboard. It works right after a click.
    pub fn focus(&self) {
        let _ = unsafe { SetForegroundWindow(self.hwnd) };
        let _ = unsafe { SetFocus(Some(self.hwnd)) };
    }
}
impl Drop for Hand {
    fn drop(&mut self) {
        let _ = unsafe { RevokeDragDrop(self.hwnd) };
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}
