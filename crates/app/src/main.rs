//! Soleira dresses the taskbar of Windows 11.
//!
//! With no order it opens, with its window. Orders:
//! `--startup` (with Windows), `--closed` (without the window), `--resting` (open, with the taskbar of Windows as it is),
//! `--window` (only the window, a process of its own), `--quit`, `--restore` (gives the
//! taskbar back now, even if the program is stuck) and
//! `--style <name> [--monitor <number>|all] [--set color=#102030-#304050,opacity=0.8]`, and
//! `--when window=frosted,panel=auto,change=off` for what the style becomes with a window against it or a panel open, and
//! `--icon start=house,files=box,trash=can` for the drawings of the dock (`=windows` goes back).
#![windows_subsystem = "windows"]

/// Programs that count frames look for this name and stay out: they would write their numbers over the glass, and so over the
/// taskbar. RivaTuner documents it.
#[used]
#[unsafe(no_mangle)]
pub static RTSSHooksCompatibility: u32 = 0;

#[allow(non_snake_case)]
mod app;
mod around;
mod card;
mod census;
mod config;
mod desk;
mod dock;
mod dress;
mod ears;
mod effect;
mod guard;
mod hand;
mod ink;
mod keys;
mod menu;
mod mine;
mod palette;
mod pane;
mod preview;
mod scene;
mod sheet;
mod song;
mod start_menu;
mod startup;
mod style;
mod tray;
mod under;
mod update;
mod win_key;
mod window;
mod words;
mod works;

use config::{Config, style_named};
use std::io::Write;
use std::sync::OnceLock;
use words::Lang;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDOK};
use windows::core::*;

/// A diary for the batteries, only when SOLEIRA_LOG says where.
static DIARY: OnceLock<Option<std::path::PathBuf>> = OnceLock::new();
pub fn noisy() -> bool {
    DIARY.get_or_init(|| std::env::var_os("SOLEIRA_LOG").map(Into::into)).is_some()
}
pub fn log(what: &str) {
    if noisy()
        && let Some(Some(file)) = DIARY.get()
        && let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file)
    {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() % 86_400_000;
        let _ = writeln!(f, "{:>5}.{:03} {what}", t / 1000, t % 1000);
    }
}

/// Another program dresses the same bar. True when the person closed it and wants this one.
pub fn ask_about_the_other(lang: Lang) -> bool {
    let (title, text, again, leave) = (HSTRING::from(lang.other_title()), HSTRING::from(lang.other_text()), HSTRING::from(lang.other_again()), HSTRING::from(lang.other_leave()));
    let buttons = [TASKDIALOG_BUTTON { nButtonID: IDOK.0, pszButtonText: PCWSTR(again.as_ptr()) }, TASKDIALOG_BUTTON { nButtonID: IDCANCEL.0, pszButtonText: PCWSTR(leave.as_ptr()) }];
    let c = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_USE_COMMAND_LINKS | TDF_ALLOW_DIALOG_CANCELLATION,
        pszWindowTitle: w!("Soleira"),
        pszMainInstruction: PCWSTR(title.as_ptr()),
        pszContent: PCWSTR(text.as_ptr()),
        cButtons: 2,
        pButtons: buttons.as_ptr(),
        ..Default::default()
    };
    let mut picked = 0;
    unsafe { TaskDialogIndirect(&c, Some(&mut picked), None, None) }.is_ok() && picked == IDOK.0
}

fn signal(name: PCWSTR) -> bool {
    unsafe { OpenEventW(EVENT_MODIFY_STATE, false, name).is_ok_and(|e| SetEvent(e).is_ok()) }
}

fn quit() {
    // the window is another process, and may be there alone
    let window = signal(window::QUIT);
    if !signal(app::QUIT) && !window {
        return;
    }
    let me = std::process::id();
    let others = || guard::processes("Soleira.exe").into_iter().any(|p| p != me);
    for _ in 0..50 {
        if !others() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    // stuck: ending it is as good, because the piece gives its part back by itself, and the rest is given here
    let _ = std::process::Command::new("taskkill").args(["/f", "/fi", &format!("PID ne {me}"), "/im", "Soleira.exe"]).status();
    works::give_back(&mut Config::load());
}

/// `--style ...`: writes the choice and tells the program that is open.
fn dress(args: &[String]) {
    let of = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let mut c = Config::load();
    let here = soleira_glass::monitor::all();
    here.iter().for_each(|m| {
        c.look_of(m, &here);
    });
    let which = of("--monitor").unwrap_or("all".into());
    for m in here.iter().enumerate().filter(|(i, _)| which == "all" || which == i.to_string()).map(|x| x.1) {
        let Some(l) = c.monitors.get_mut(&m.id) else { continue };
        if let Some(s) = of("--style").and_then(|s| style_named(&s)) {
            l.style = s;
        }
        for (k, v) in of("--set").iter().flat_map(|s| s.split(',')).filter_map(|x| x.split_once('=')) {
            let n = v.parse::<f32>().ok();
            l.change(|a| match k {
                "color" => a.color = v.parse().ok(),
                "opacity" => a.opacity = n,
                "blur" => a.blur = n,
                "refraction" => a.refraction = n,
                "corners" => a.corners = n,
                "height" => a.height = n,
                "gap" => a.gap = n,
                "icons" => a.icons = n,
                "tray-height" => a.tray_height = n,
                "tray-corners" => a.tray_corners = n,
                "tray-pad" => a.tray_pad = n,
                "tray-gap" => a.tray_gap = n,
                "tray-scale" => a.tray_scale = n,
                "tray-lift" => a.tray_lift = n,
                "tray-space" => a.tray_space = n,
                "tray-tail" => a.tray_tail = n,
                "tray-refraction" => a.tray_refraction = n,
                "tray-blur" => a.tray_blur = n,
                "tray-clear" => a.tray_clear = n,
                "tray-shine" => a.tray_shine = n,
                "tray-color" => a.tray_color = v.parse().ok(),
                "tray-opacity" => a.tray_opacity = n,
                "tray-halo" => a.tray_halo = n,
                "tray-glass" => a.tray_glass = (v == "off").then_some(false),
                "music" => a.music = (v == "on").then_some(true),
                "default" => *a = Default::default(),
                _ => {}
            });
        }
    }
    // an unknown style, as `auto`, is what the program does by itself
    for m in here.iter().enumerate().filter(|(i, _)| which == "all" || which == i.to_string()).map(|x| x.1) {
        let Some(l) = c.monitors.get_mut(&m.id) else { continue };
        for (k, v) in of("--when").iter().flat_map(|s| s.split(',')).filter_map(|x| x.split_once('=')) {
            match k {
                "change" => l.steady = v == "off",
                "window" => l.choose(scene::Scene::Window, style_named(v)),
                "panel" => l.choose(scene::Scene::Panel, style_named(v)),
                _ => {}
            }
        }
    }
    // an unknown drawing, as `windows`, goes back to the icon of Windows
    for (k, v) in of("--icon").iter().flat_map(|s| s.split(',')).filter_map(|x| x.split_once('=')) {
        if let Some(k) = soleira_shell::art::Kind::ALL.into_iter().find(|x| x.name() == k) {
            c.dock.wear(k, Some(v));
        }
    }
    if let Some(v) = of("--glass-icons") {
        c.dock.glass = Some(v != "off");
    }
    // what is left out of the corner of the clock; `none` shows everything
    if let Some(list) = of("--hide") {
        soleira_shell::tap::Thing::ALL.into_iter().for_each(|t| c.corner.show(t, !list.split(',').any(|h| h == t.name())));
    }
    c.save();
    signal(app::RELOAD);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |n: &str| args.iter().any(|a| a == n);
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    match args.first().map(String::as_str) {
        Some("--guard") => return guard::run(args.get(1).and_then(|a| a.parse().ok()).unwrap_or(0), args.get(2).is_some_and(|a| a == "1")),
        Some("--restore") => return guard::restore(),
        Some("--quit" | "--sair") => return quit(),
        Some("--window") => return window::run(&args[1..]),
        Some("--menu") => return menu::run(&args[1..]),
        Some("--style" | "--monitor" | "--set" | "--when" | "--icon" | "--glass-icons" | "--hide") => return dress(&args),
        _ => {}
    }
    // one at a time; the second says hello to the first
    let one = unsafe { CreateMutexW(None, true, w!("Local\\Soleira")) };
    let taken = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    // the watcher ended a stuck program and wants this one in its place, but Windows may take seconds to let the old one go
    let left = || has("--resting") && one.as_ref().is_ok_and(|m| [WAIT_OBJECT_0, WAIT_ABANDONED].contains(&unsafe { WaitForSingleObject(*m, 20_000) }));
    if taken && !left() {
        if !has("--startup") && !has("--resting") && !has("--closed") {
            signal(app::SHOW);
            window::open();
        }
        return;
    }
    log(&format!("open {args:?} on Windows {}", around::build()));
    let c = Config::load();
    // opened by hand it dresses, unless it stopped itself for a reason that the person has to read first
    let chosen = !has("--startup") && !has("--resting") && c.brake.is_none();
    let lang = Lang::of(&c.lang);
    match app::App::new(c) {
        Ok(mut a) => {
            start_menu::way_back(lang);
            a.start(chosen);
            if chosen && !has("--closed") {
                window::open();
            }
            a.run();
            signal(window::QUIT);
            a.finish();
            log("closed");
        }
        Err(e) => log(&format!("could not open: {e}")),
    }
}
