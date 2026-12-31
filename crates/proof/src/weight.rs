//! `weight [monitor=0] [peeks=3]`: what each thing of the glass weighs: memory of the process, its biggest block, and memory of the
//! card. Nothing shows. `peeks`: how many times who looks under the dock comes and goes.
use soleira_glass::card::Order;
use soleira_glass::eye::Eye;
use soleira_glass::gpu::{Gpu, fail};
use soleira_glass::material::{Behind, Look, Material, Piece};
use soleira_glass::peek::Peek;
use soleira_glass::surface::Chain;
use std::time::Duration;
use windows::Win32::Foundation::{HANDLE, RECT};
use windows::Win32::Graphics::Dxgi::{DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO, IDXGIAdapter1, IDXGIAdapter3};
use windows::Win32::System::Memory::{MEM_COMMIT, MEM_PRIVATE, MEMORY_BASIC_INFORMATION, VirtualQuery};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{GetCurrentProcess, WaitForSingleObject};
use windows::core::Interface;

const MB: f64 = 1048576.0;

/// Private, in RAM, the biggest private block.
fn process() -> [f64; 3] {
    let mut c = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
    let (mut at, mut most, mut base, mut sum) = (0usize, 0usize, 0usize, 0usize);
    unsafe {
        let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
        let mut m = MEMORY_BASIC_INFORMATION::default();
        while VirtualQuery(Some(at as _), &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) != 0 {
            if m.State == MEM_COMMIT && m.Type == MEM_PRIVATE {
                if m.AllocationBase as usize != base {
                    (base, sum) = (m.AllocationBase as usize, 0);
                }
                sum += m.RegionSize;
                most = most.max(sum);
            }
            at = m.BaseAddress as usize + m.RegionSize;
        }
    }
    [c.PrivateUsage as f64 / MB, c.WorkingSetSize as f64 / MB, most as f64 / MB]
}
fn card(a: Option<&IDXGIAdapter1>) -> f64 {
    let mut i = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
    let _ = a.and_then(|a| a.cast::<IDXGIAdapter3>().ok()).map(|a| unsafe { a.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut i) });
    i.CurrentUsage as f64 / MB
}
fn wait(e: HANDLE) {
    unsafe { WaitForSingleObject(e, 300) };
}

pub fn run(args: &[String]) -> windows::core::Result<()> {
    unsafe {
        windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED).ok()?;
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let all = soleira_glass::monitor::all();
    let m = all.get(crate::veil::option::<usize>(args, "monitor").unwrap_or(0)).ok_or_else(|| fail("no monitor"))?;
    println!("{m:?}\n  private  in RAM  biggest    card");
    let say = |what: &str| {
        std::thread::sleep(Duration::from_millis(700));
        let [p, r, b] = process();
        println!("{p:9.1}{r:8.1}{b:9.1}{:8.1}  {what}", card(m.adapter.as_ref()));
    };
    say("nothing yet");
    let bare = Gpu::new(m.adapter.as_ref())?;
    say("a device");
    let made = Order::of(m).make()?;
    let gpu = made.gpu.share();
    say("a card made ready");
    drop(bare);
    say("the bare one goes away");
    let area = RECT { top: m.rect.bottom - (130.0 * m.scale) as i32, ..m.rect };
    let (w, h) = ((area.right - area.left) as u32, (area.bottom - area.top) as u32);
    let mut chain = Chain::new(&gpu, w, h, false)?;
    let mut material = Material::new(&gpu)?;
    say("the chain and the material");
    let mut eye = Eye::open(&gpu, m, area, 60.0)?;
    say("the eye opens");
    eye.start()?;
    wait(eye.bell());
    eye.blink(&gpu, &[area], &area)?;
    say("and sees");
    for _ in 0..3 {
        let to = chain.target(&gpu)?;
        let behind = Behind { strip: &eye.strip, from: [0.0, 0.0], linear: m.hdr.then_some(m.white) };
        let piece = Piece::new([20.0, 45.0, w as f32 - 20.0, h as f32 - 5.0], 16.0);
        material.draw(&gpu, &to, (w, h), m.scale, &behind, &[piece], &Look::bar(42.0), None, &[], 1.0, true)?;
        chain.present().ok()?;
        wait(eye.bell());
        eye.blink(&gpu, &[area], &area)?;
    }
    say("three frames");
    for n in 1..=crate::veil::option(args, "peeks").unwrap_or(3) {
        let mut peek = Peek::open(m, area, &[])?;
        for _ in 0..4 {
            wait(peek.bell());
            peek.see(&[area], &[])?;
        }
        say(&format!("who looks under it comes, {n}"));
        drop(peek);
        say("and goes");
    }
    drop(eye);
    say("the eye closes");
    drop((chain, material));
    say("the glass goes away");
    drop((gpu, made));
    say("and the card");
    Ok(())
}
