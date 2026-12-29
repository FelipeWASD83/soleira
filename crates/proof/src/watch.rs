//! What the proofs measure about themselves.
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2};
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

/// Seconds of processor used so far.
pub fn cpu() -> f64 {
    let (mut a, mut b, mut k, mut u) = Default::default();
    let _ = unsafe { GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u) };
    let s = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e7;
    s(k) + s(u)
}
/// Private working set (what the Task Manager shows) and everything it reserved.
pub fn memory() -> String {
    let mut c = PROCESS_MEMORY_COUNTERS_EX2::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
    let _ = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS, size) };
    format!("{} MB private in memory, {} MB committed", c.PrivateWorkingSetSize >> 20, c.PrivateUsage >> 20)
}
