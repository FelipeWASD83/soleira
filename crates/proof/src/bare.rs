//! Makes the taskbar transparent through the piece in `tap/`, for some seconds, and checks that it goes back.
//!
//! `bare [seconds=5] [dll=path] [window=Shell_TrayWnd] [die]`: "die" ends without saying goodbye, as a crash would.
use crate::veil::{has, option};
use soleira_shell::tap::{BARE, Tap};
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub fn run(args: &[String]) -> Result<()> {
    let seconds: f64 = option(args, "seconds").unwrap_or(5.0);
    let dll: String = option(args, "dll").unwrap_or_else(|| std::env::current_dir().unwrap().join(r"build\tap\soleira_tap.dll").to_string_lossy().into_owned());
    let class: String = option(args, "window").unwrap_or("Shell_TrayWnd".into());
    unsafe {
        let window = FindWindowW(&HSTRING::from(&class), None).or_else(|_| FindWindowW(None, &HSTRING::from(&class)))?;
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        let tap = Tap::new()?;
        let start = Instant::now();
        tap.enter(pid, &dll)?;
        println!("inside after {:.0} ms", start.elapsed().as_secs_f64() * 1000.0);
        let answer = |t: u32| tap.answer(t, Duration::from_secs(5)).unwrap_or_else(|| tap.look());
        println!("bare after {:.0} ms: {:?}", start.elapsed().as_secs_f64() * 1000.0, answer(1));
        std::thread::sleep(Duration::from_secs_f64(seconds));
        if has(args, "die") {
            println!("dying");
            TerminateProcess(GetCurrentProcess(), 3)?;
        }
        let from = Instant::now();
        println!("back: {:?} in {:.0} ms", answer(tap.ask(0)), from.elapsed().as_secs_f64() * 1000.0);
        println!("bare again: {:?}", answer(tap.ask(BARE)));
        println!("back again: {:?}", answer(tap.ask(0)));
    }
    Ok(())
}
