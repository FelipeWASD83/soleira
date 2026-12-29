//! Takes a picture of the bottom of a monitor the way other programs do, to see whether the glass is in it.
//!
//! `shot <picture.png> [monitor=0] [tall=260] [way=wgc|gdi|dup]`
use crate::mirror::save;
use crate::veil::option;
use soleira_glass::gpu::{Gpu, fail};
use soleira_glass::monitor;
use std::time::{Duration, Instant};
use windows::Graphics::Capture::*;
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::Dxgi::{DXGI_OUTDUPL_FRAME_INFO, IDXGIDevice, IDXGIOutput1};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::WinRT::Direct3D11::*;
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::HiDpi::*;
use windows::core::*;

pub fn run(args: &[String]) -> Result<()> {
    let path = args.first().cloned().unwrap_or("shot.png".into());
    let tall: i32 = option(args, "tall").unwrap_or(260);
    let way: String = option(args, "way").unwrap_or("wgc".into());
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        RoInitialize(RO_INIT_MULTITHREADED)?;
        let all = monitor::all();
        let m = all.get(option::<usize>(args, "monitor").unwrap_or(0)).cloned().ok_or_else(|| fail("no monitor"))?;
        let r = m.rect;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        match way.as_str() {
            "gdi" => {
                let screen = GetDC(None);
                let dc = CreateCompatibleDC(Some(screen));
                let bmp = CreateCompatibleBitmap(screen, w, tall);
                let old = SelectObject(dc, bmp.into());
                BitBlt(dc, 0, 0, w, tall, Some(screen), r.left, r.bottom - tall, SRCCOPY | CAPTUREBLT)?;
                SelectObject(dc, old);
                let mut head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -tall, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
                let mut bits = vec![0u8; (w * tall * 4) as usize];
                GetDIBits(dc, bmp, 0, tall as u32, Some(bits.as_mut_ptr() as _), &mut head, DIB_RGB_COLORS);
                let _ = DeleteObject(bmp.into());
                let _ = DeleteDC(dc);
                ReleaseDC(None, screen);
                for p in bits.chunks_exact_mut(4) {
                    p.swap(0, 2);
                    p[3] = 255;
                }
                image::RgbaImage::from_raw(w as u32, tall as u32, bits).unwrap().save(&path).map_err(|_| fail("save"))?;
            }
            "dup" => {
                let gpu = Gpu::new(m.adapter.as_ref())?;
                let out = m.adapter.as_ref().and_then(|a| (0..).map_while(|i| a.EnumOutputs(i).ok()).find(|o| o.GetDesc().is_ok_and(|d| d.Monitor == m.handle))).ok_or_else(|| fail("no output"))?;
                let dup = out.cast::<IDXGIOutput1>()?.DuplicateOutput(&gpu.device)?;
                // the first picture is empty when nothing moved yet
                for _ in 0..20 {
                    let (mut info, mut res) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
                    if dup.AcquireNextFrame(100, &mut info, &mut res).is_ok() {
                        if info.LastPresentTime != 0 {
                            save(&gpu.device, &gpu.ctx, &res.unwrap().cast()?, &path, h - tall)?;
                            break;
                        }
                        dup.ReleaseFrame()?;
                    }
                }
            }
            _ => {
                let gpu = Gpu::new(m.adapter.as_ref())?;
                let winrt: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&gpu.device.cast::<IDXGIDevice>()?)?.cast()?;
                let item: GraphicsCaptureItem = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForMonitor(m.handle)?;
                let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&winrt, if m.hdr { DirectXPixelFormat::R16G16B16A16Float } else { DirectXPixelFormat::B8G8R8A8UIntNormalized }, 2, item.Size()?)?;
                let session = pool.CreateCaptureSession(&item)?;
                let _ = session.SetIsBorderRequired(false);
                let _ = session.SetIsCursorCaptureEnabled(false);
                session.StartCapture()?;
                let start = Instant::now();
                while start.elapsed().as_secs() < 3 {
                    if let Ok(f) = pool.TryGetNextFrame() {
                        let tex: ID3D11Texture2D = f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
                        if m.hdr {
                            bright(&gpu, &tex, m.white, tall as u32, &path)?;
                        } else {
                            save(&gpu.device, &gpu.ctx, &tex, &path, h - tall)?;
                        }
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
                session.Close()?;
                pool.Close()?;
            }
        }
    }
    println!("{way}: {path}");
    Ok(())
}

/// With HDR on, the desktop comes in linear light and white is `white`: brings it to what the eye sees.
fn bright(gpu: &Gpu, tex: &ID3D11Texture2D, white: f32, tall: u32, path: &str) -> Result<()> {
    let (w, h, bits) = gpu.read(tex)?;
    let half = |b: &[u8]| {
        let v = u16::from_le_bytes([b[0], b[1]]) as u32;
        let (s, e, m) = (v >> 15, (v >> 10) & 31, v & 1023);
        let x = if e == 0 { m as f32 / 16777216.0 } else { f32::from_bits(((e + 112) << 23) | (m << 13)) };
        if s == 1 { -x } else { x }
    };
    let eye = |x: f32| {
        let x = (x / white).clamp(0.0, 1.0);
        ((if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }) * 255.0 + 0.5) as u8
    };
    image::RgbaImage::from_fn(w, tall, |x, y| {
        let i = (((h - tall + y) * w + x) * 8) as usize;
        image::Rgba([eye(half(&bits[i..])), eye(half(&bits[i + 2..])), eye(half(&bits[i + 4..])), 255])
    })
    .save(path)
    .map_err(|_| fail("save"))
}
