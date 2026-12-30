//! `overlay [seconds=5]`: whether a program that counts frames writes its numbers over ours. Black frames go to a swap chain that no window
//! has, and what comes back is read: anything that is not black was written by somebody else.
use soleira_glass::gpu::{Gpu, fail};
use soleira_glass::surface::Chain;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, w};

pub fn run(args: &[String]) -> windows::core::Result<()> {
    let m = soleira_glass::monitor::all().into_iter().next().ok_or_else(|| fail("no monitor"))?;
    let gpu = Gpu::new(m.adapter.as_ref())?;
    let (w, h) = (1200, 200);
    let mut chain = Chain::new(&gpu, w, h, false)?;
    // they come in with the messages of a window; this one never shows
    let window = unsafe { CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), w!("proof"), WS_POPUP, 0, 0, 8, 8, None, None, None, None)? };
    let mut worst = 0;
    let frames = (crate::veil::option::<f32>(args, "seconds").unwrap_or(5.0) * 60.0) as u32;
    for _ in 0..frames {
        unsafe {
            let _ = PostMessageW(Some(window), WM_NULL, Default::default(), Default::default());
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
        }
        let to = chain.target(&gpu)?;
        let tex: ID3D11Texture2D = unsafe { to.GetResource()? }.cast()?;
        let mut d = D3D11_TEXTURE2D_DESC::default();
        unsafe { tex.GetDesc(&mut d) };
        let d = D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: 0, ..d };
        let mut copy = None;
        unsafe {
            gpu.device.CreateTexture2D(&d, None, Some(&mut copy))?;
            let copy = copy.ok_or_else(|| fail("no copy"))?;
            gpu.ctx.CopyResource(&copy, &tex);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            gpu.ctx.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            let all = std::slice::from_raw_parts(map.pData as *const u8, (map.RowPitch * h) as usize);
            worst = worst.max(all.chunks(map.RowPitch as usize).flat_map(|r| r[..w as usize * 4].chunks(4)).filter(|p| p[..3] != [0, 0, 0]).count());
            gpu.ctx.Unmap(&copy, 0);
            gpu.ctx.ClearRenderTargetView(&to, &[0.0, 0.0, 0.0, 1.0]);
        }
        chain.present().ok()?;
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    let inside = unsafe { GetModuleHandleW(w!("RTSSHooks64.dll")) }.is_ok();
    println!("{worst} points were written by somebody else; RivaTuner is {}", if inside { "inside" } else { "not inside" });
    Ok(())
}
