//! A window that is only light: no frame, no background, invisible to the mouse. What is drawn on it goes straight to the
//! compositor of Windows. It lives right behind the taskbar, or on top of everything when it is the dock.

use crate::gpu::{factory, fail, Gpu};
use windows::core::{w, Interface, Result, HRESULT};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The frames that go to the compositor, whoever shows them.
pub struct Chain {
    pub width: u32,
    pub height: u32,
    pub swap: IDXGISwapChain2,
    waitable: HANDLE,
    view: Option<ID3D11RenderTargetView>,
}

/// The window and what the compositor shows in it.
pub struct Surface {
    pub hwnd: HWND,
    pub chain: Chain,
    // released in this order: what shows, then where it shows, then the device
    visual: IDCompositionVisual,
    _target: IDCompositionTarget,
    device: IDCompositionDevice,
    /// the place of the window and the part of it that shows, as last told to Windows
    at: (i32, i32),
    clip: [i32; 4],
}

unsafe extern "system" fn quiet(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_ERASEBKGND => LRESULT(1),
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}

/// Goes right behind another window (the taskbar), without touching anything else.
pub fn behind(me: HWND, other: HWND) -> Result<()> {
    unsafe { SetWindowPos(me, Some(other), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOSENDCHANGING) }
}

/// Whether the next window under `other`, of the ones that show, is this one.
pub fn is_behind(me: HWND, other: HWND) -> bool {
    let mut next = unsafe { GetWindow(other, GW_HWNDNEXT) };
    while let Ok(h) = next {
        if h == me {
            return true;
        }
        if unsafe { IsWindowVisible(h) }.as_bool() {
            return false;
        }
        next = unsafe { GetWindow(h, GW_HWNDNEXT) };
    }
    false
}

const CLASS: windows::core::PCWSTR = w!("SoleiraGlass");

fn class() -> HINSTANCE {
    static ONCE: std::sync::Once = std::sync::Once::new();
    let me: HINSTANCE = unsafe { GetModuleHandleW(None) }.map(Into::into).unwrap_or_default();
    ONCE.call_once(|| unsafe {
        let wc = WNDCLASSEXW { cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(quiet), hInstance: me, lpszClassName: CLASS, ..Default::default() };
        RegisterClassExW(&wc);
    });
    me
}

const FLAGS: DXGI_SWAP_CHAIN_FLAG = DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT;

impl Chain {
    /// `hdr` takes linear light in 16-bit floats.
    pub fn new(gpu: &Gpu, width: u32, height: u32, hdr: bool) -> Result<Chain> {
        let (width, height) = (width.max(8), height.max(8));
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: width,
            Height: height,
            Format: if hdr { DXGI_FORMAT_R16G16B16A16_FLOAT } else { DXGI_FORMAT_B8G8R8A8_UNORM },
            Stereo: false.into(),
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            Flags: FLAGS.0 as u32,
        };
        unsafe {
            let swap: IDXGISwapChain2 = factory()?.CreateSwapChainForComposition(&gpu.device, &desc, None)?.cast()?;
            if hdr {
                swap.cast::<IDXGISwapChain3>()?.SetColorSpace1(DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709)?;
            }
            swap.SetMaximumFrameLatency(1)?;
            let waitable = swap.GetFrameLatencyWaitableObject();
            // it is born already signalled. Taking that one away leaves the count simple: it rings once for each frame
            // that was given, and only for that. One ring too many and Windows is always "ready", the wait moves into
            // Present, and the driver burns a whole core there (measured: 100% before, 5% after).
            WaitForSingleObject(waitable, 0);
            Ok(Chain { width, height, swap, waitable, view: None })
        }
    }

    /// Rings once for each frame given to [`Chain::present`], when Windows took it and is ready for another. Waiting
    /// for it, and only then reading the clock and drawing, is what keeps the movement close to the hand.
    pub fn ready(&self) -> HANDLE {
        self.waitable
    }

    pub fn target(&mut self, gpu: &Gpu) -> Result<ID3D11RenderTargetView> {
        if self.view.is_none() {
            let back: ID3D11Texture2D = unsafe { self.swap.GetBuffer(0)? };
            let mut v = None;
            unsafe { gpu.device.CreateRenderTargetView(&back, None, Some(&mut v))? };
            self.view = v;
        }
        self.view.clone().ok_or_else(|| fail("no back buffer"))
    }

    /// Shows what was drawn at the next refresh. It does not block, because the program waits on [`Chain::ready`]
    /// before each frame. The 1 matters: with 0 a frame may replace the one before without any refresh, Windows says it
    /// is ready at once, and the program would draw thousands of frames nobody sees (measured: 4,800 per second).
    pub fn present(&self) -> HRESULT {
        unsafe { self.swap.Present(1, DXGI_PRESENT(0)) }
    }

    pub fn resize(&mut self, width: u32, height: u32) -> Result<()> {
        let (width, height) = (width.max(8), height.max(8));
        if (width, height) != (self.width, self.height) {
            self.view = None;
            unsafe { self.swap.ResizeBuffers(0, width, height, DXGI_FORMAT_UNKNOWN, FLAGS)? };
            (self.width, self.height) = (width, height);
        }
        Ok(())
    }
}
impl Drop for Chain {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.waitable) };
    }
}

impl Surface {
    /// Creates it hidden. `hdr` draws in linear light with 16-bit floats.
    pub fn new(gpu: &Gpu, rect: RECT, hdr: bool) -> Result<Surface> {
        let (width, height) = ((rect.right - rect.left).max(8) as u32, (rect.bottom - rect.top).max(8) as u32);
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASS,
                w!("Soleira"),
                WS_POPUP,
                rect.left,
                rect.top,
                width as i32,
                height as i32,
                None,
                None,
                Some(class()),
                None,
            )?;
            let made = (|| -> Result<Surface> {
                let chain = Chain::new(gpu, width, height, hdr)?;
                let device: IDCompositionDevice = DCompositionCreateDevice(&gpu.device.cast::<IDXGIDevice>()?)?;
                let target = device.CreateTargetForHwnd(hwnd, true)?;
                let visual = device.CreateVisual()?;
                visual.SetContent(&chain.swap)?;
                target.SetRoot(&visual)?;
                device.Commit()?;
                Ok(Surface { hwnd, chain, visual, _target: target, device, at: (rect.left, rect.top), clip: [0, 0, width as i32, height as i32] })
            })();
            if made.is_err() {
                let _ = DestroyWindow(hwnd);
            }
            made
        }
    }

    pub fn ready(&self) -> HANDLE {
        self.chain.ready()
    }
    pub fn target(&mut self, gpu: &Gpu) -> Result<ID3D11RenderTargetView> {
        self.chain.target(gpu)
    }
    pub fn present(&self) -> HRESULT {
        self.chain.present()
    }

    /// The old way of not seeing itself, for a Windows whose capture cannot leave windows out: the window disappears from
    /// every capture of the screen, screenshots included.
    pub fn hide_from_captures(&self, on: bool) -> bool {
        unsafe { SetWindowDisplayAffinity(self.hwnd, if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }).is_ok() }
    }

    pub fn behind(&self, other: HWND) -> Result<()> {
        behind(self.hwnd, other)
    }
    pub fn is_behind(&self, other: HWND) -> bool {
        is_behind(self.hwnd, other)
    }

    /// Moves and resizes the window. The picture in it is stretched until the next frame, so draw right after.
    pub fn place(&mut self, rect: RECT) -> Result<()> {
        let (w, h) = ((rect.right - rect.left).max(8) as u32, (rect.bottom - rect.top).max(8) as u32);
        unsafe {
            self.chain.resize(w, h)?;
            self.at = (rect.left, rect.top);
            SetWindowPos(self.hwnd, None, rect.left, rect.top, w as i32, h as i32, SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOZORDER)
        }
    }

    /// Takes the window to another place without touching its size. Whatever hangs over the end of `monitor` is not shown:
    /// the shadow of a glass in a corner does not fall on the monitor next to it.
    pub fn slide(&mut self, x: i32, y: i32, monitor: &RECT) -> Result<()> {
        let (w, h) = (self.chain.width as i32, self.chain.height as i32);
        let clip = [(monitor.left - x).clamp(0, w), (monitor.top - y).clamp(0, h), (monitor.right - x).clamp(0, w), (monitor.bottom - y).clamp(0, h)];
        unsafe {
            if clip != self.clip {
                self.clip = clip;
                self.visual.SetClip2(&D2D_RECT_F { left: clip[0] as f32, top: clip[1] as f32, right: clip[2] as f32, bottom: clip[3] as f32 })?;
                self.device.Commit()?;
            }
            if (x, y) != self.at {
                self.at = (x, y);
                SetWindowPos(self.hwnd, None, x, y, 0, 0, SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSIZE | SWP_NOZORDER)?;
            }
        }
        Ok(())
    }

    pub fn show(&self, on: bool) {
        unsafe {
            if on {
                let _ = self.device.Commit();
            }
            let _ = ShowWindow(self.hwnd, if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
