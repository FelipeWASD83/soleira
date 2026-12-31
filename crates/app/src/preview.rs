//! A style that is only being tried. The window is another process, so it says what to try in a file of its own, with who it
//! is: the program wears it without writing anything, and goes back when the file goes away or the window ends.
use crate::config::Config;
use serde_json::{Value, json};
use std::path::PathBuf;
use windows::Win32::Foundation::{CloseHandle, WAIT_TIMEOUT};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};

fn file() -> PathBuf {
    Config::folder().join("preview.json")
}
fn alive(pid: u32) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return false };
        let on = WaitForSingleObject(p, 0) == WAIT_TIMEOUT;
        let _ = CloseHandle(p);
        on
    }
}
/// Whole or not at all, as the other files.
fn put(file: PathBuf, v: &Value) {
    let new = file.with_extension(format!("{}.new", std::process::id()));
    if std::fs::write(&new, v.to_string()).is_ok() {
        let _ = std::fs::rename(&new, file);
    }
}

/// What is being tried now, if the one who asked is still there.
pub fn read() -> Option<Config> {
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(file()).ok()?).ok()?;
    if !alive(v["pid"].as_u64()? as u32) {
        end();
        return None;
    }
    let mut c: Config = serde_json::from_value(v["config"].take()).ok()?;
    c.tidy();
    c.preview = true;
    Some(c)
}
pub fn ask(c: &Config) {
    put(file(), &json!({ "pid": std::process::id(), "config": c }));
}
/// True when there was one.
pub fn end() -> bool {
    std::fs::remove_file(file()).is_ok()
}

fn other() -> PathBuf {
    Config::folder().join("state.json")
}
/// For the window: the shortcuts that did not work.
pub fn refused(names: &[String]) {
    put(other(), &json!({ "refused": names }));
}
pub fn refused_ones() -> Vec<String> {
    std::fs::read_to_string(other()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| serde_json::from_value(v["refused"].clone()).ok()).unwrap_or_default()
}
