//! Makes the taskbar transparent through the piece in `tap/`, for some seconds, and checks that it goes back.
//!
//! `bare [seconds=5] [dll=path] [window=Shell_TrayWnd] [die]`: "die" ends without saying goodbye, as a crash would.
use crate::veil::{has, option};
use soleira_glass::gpu::fail;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

const ME: GUID = GUID::from_u128(0x6d7e2b54_0c3a_4b0e_9c41_5a1e5f0b7a21);
/// ERROR_NOT_FOUND
const NOT_FOUND: HRESULT = HRESULT(0x80070490u32 as i32);
const BARE: u32 = 1;
const SCAN: u32 = 2;

/// The same as in tap/order.h.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Page {
    magic: u32,
    owner: u32,
    wish: u32,
    turn: u32,
    alive: u32,
    answered: u32,
    found: u32,
    bare: u32,
    failed: u32,
}

type Enter = unsafe extern "system" fn(PCWSTR, u32, PCWSTR, PCWSTR, GUID, PCWSTR) -> HRESULT;

pub fn run(args: &[String]) -> Result<()> {
    let seconds: f64 = option(args, "seconds").unwrap_or(5.0);
    let dll: String = option(args, "dll").unwrap_or_else(|| std::env::current_dir().unwrap().join(r"build\tap\soleira_tap.dll").to_string_lossy().into_owned());
    let class: String = option(args, "window").unwrap_or("Shell_TrayWnd".into());
    unsafe {
        let window = FindWindowW(&HSTRING::from(&class), None).or_else(|_| FindWindowW(None, &HSTRING::from(&class)))?;
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        let map = CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, size_of::<Page>() as u32, w!("Local\\Soleira.Tap.Page"))?;
        let page = MapViewOfFile(map, FILE_MAP_WRITE | FILE_MAP_READ, 0, 0, size_of::<Page>()).Value as *mut Page;
        let turn = CreateEventW(None, false, false, w!("Local\\Soleira.Tap.Turn"))?;
        let done = CreateEventW(None, false, false, w!("Local\\Soleira.Tap.Done"))?;
        page.write_volatile(Page { magic: 0x4C4F5331, owner: GetCurrentProcessId(), wish: BARE | SCAN, turn: 1, ..Default::default() });

        let start = Instant::now();
        let xaml = LoadLibraryExW(w!("Windows.UI.Xaml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
        let enter: Enter = std::mem::transmute(GetProcAddress(xaml, s!("InitializeXamlDiagnosticsEx")).ok_or_else(|| fail("no door"))?);
        // each tool of this kind has its own connection, and the first ones may be taken
        let mut last = HRESULT(0);
        for i in 1..64 {
            let (name, file) = (HSTRING::from(format!("VisualDiagConnection{i}")), HSTRING::from(&dll));
            last = enter(PCWSTR(name.as_ptr()), pid, PCWSTR::null(), PCWSTR(file.as_ptr()), ME, PCWSTR::null());
            if last != NOT_FOUND {
                println!("connection {i}: {last:?} after {:.0} ms", start.elapsed().as_secs_f64() * 1000.0);
                break;
            }
        }
        last.ok()?;
        let ask = |wish: u32| {
            let t = page.read_volatile().turn + 1;
            (&raw mut (*page).wish).write_volatile(wish);
            (&raw mut (*page).turn).write_volatile(t);
            let _ = SetEvent(turn);
            t
        };
        let answer = |t: u32| {
            let from = Instant::now();
            while page.read_volatile().answered != t && from.elapsed().as_secs() < 5 {
                WaitForSingleObject(done, 100);
            }
            page.read_volatile()
        };
        println!("bare after {:.0} ms: {:?}", start.elapsed().as_secs_f64() * 1000.0, answer(1));
        std::thread::sleep(Duration::from_secs_f64(seconds));
        if has(args, "die") {
            println!("dying");
            TerminateProcess(GetCurrentProcess(), 3)?;
        }
        let from = Instant::now();
        println!("back: {:?} in {:.0} ms", answer(ask(0)), from.elapsed().as_secs_f64() * 1000.0);
        println!("bare again: {:?}", answer(ask(BARE)));
        println!("back again: {:?}", answer(ask(0)));
    }
    Ok(())
}
