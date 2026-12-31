//! The window drawn to files, with monitors and a wallpaper that do not exist: to be looked at, without a window on the screen
//! of anybody. Only in builds with the feature `photo`.
use super::view::View;
use crate::config::Config;
use crate::mine::Pick;
use crate::style::Style;
use crate::words::Lang;
use crate::{census, window::sample::Row};
use soleira_glass::monitor::Monitor;
use soleira_shell::art::Kind;
use soleira_shell::paper::Small;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

fn monitor(id: &str, main: bool, r: [i32; 4], scale: f32) -> Monitor {
    let rect = RECT { left: r[0], top: r[1], right: r[2], bottom: r[3] };
    Monitor { handle: Default::default(), name: id.into(), id: id.into(), model: main as u32 + 1, label: "DELL P2723".into(), main, rect, work: rect, scale, hertz: 60.0, adapter: None, luid: Default::default(), hdr: false, white: 1.0, peak: 0.0 }
}
/// Hills under a low sun: something dark, something bright and something with an edge.
fn hills(w: u32, h: u32) -> Small {
    let mut bits = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = (x as f32 / h as f32, y as f32 / h as f32);
            let sky = [0.98 - 0.55 * (1.0 - v), 0.62 - 0.25 * (1.0 - v), 0.42 + 0.22 * (1.0 - v)];
            let mut c = sky;
            for (i, (base, amp, f, k)) in [(0.52, 0.09, 3.1, [0.55, 0.36, 0.42]), (0.66, 0.07, 5.3, [0.25, 0.30, 0.38]), (0.80, 0.05, 7.7, [0.08, 0.20, 0.24])].into_iter().enumerate() {
                if v > base + amp * (u * f + i as f32 * 1.7).sin() + 0.02 * (u * 23.0 + i as f32).sin() {
                    c = k;
                }
            }
            bits.extend([c[2], c[1], c[0], 1.0].map(|v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8));
        }
    }
    Small { w, h, bits }
}

pub fn run(folder: &str) {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    std::fs::create_dir_all(folder).unwrap();
    let here = vec![monitor("A", true, [0, 0, 3440, 1440], 1.25), monitor("B", false, [3440, -200, 4520, 1720], 1.0)];
    for (theme, light) in [("dark", false), ("light", true)] {
        let mut v = View::new(Config::default()).unwrap();
        v.fake = true;
        v.ui.calm = true;
        v.lang = if light { Lang::En } else { Lang::Pt };
        v.config.lang = if light { "en" } else { "pt" }.into();
        v.ui.t = if light { super::ui::DAY } else { super::ui::NIGHT };
        v.around.light = light;
        (v.around.solid, v.around.accent) = (false, [0.0, 0.47, 0.83]);
        v.place(here.clone());
        v.hang(vec![Some(hills(1040, 440)), Some(hills(248, 440))]);
        let programs = [("folder", Kind::Files), ("books", Kind::Files), ("planet", Kind::Start), ("rocket", Kind::Start), ("drawers", Kind::Files), ("star", Kind::Start)];
        let as_they_are = programs.iter().filter_map(|(n, k)| census::thing(*k, Some(n), v.around.accent, false, false)).collect();
        v.fill(Row { plain: (Some(census::drawn(false, v.around.accent)), as_they_are), start: census::thing(Kind::Start, None, v.around.accent, false, true), programs: programs.iter().filter_map(|(n, k)| census::thing(*k, Some(n), v.around.accent, false, true)).collect(), trash: census::thing(Kind::Trash, Some("can"), v.around.accent, false, true), clock: "14:32".into() });
        let shot = |v: &mut View, name: &str, size: [f32; 2], k: f32| {
            let (w, h) = ((size[0] * k) as u32, (size[1] * k) as u32);
            let t = v.c.gpu.texture(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, 1).unwrap();
            let to = v.c.over(&t).unwrap();
            for _ in 0..4 {
                v.frame(&to, k, size, 1.0).unwrap();
            }
            let (_, _, mut b) = v.c.gpu.read(&t.tex).unwrap();
            b.chunks_exact_mut(4).for_each(|p| (p[0], p[2], p[3]) = (p[2], p[0], 255));
            image::save_buffer(format!("{folder}/{theme}-{name}.png"), &b, w, h, image::ColorType::Rgba8).unwrap();
        };
        let press = |v: &mut View, x: f32, y: f32, size: [f32; 2]| {
            let t = v.c.gpu.texture(size[0] as u32, size[1] as u32, DXGI_FORMAT_B8G8R8A8_UNORM, 1).unwrap();
            let to = v.c.over(&t).unwrap();
            for (down, up) in [(true, false), (false, true), (false, false)] {
                v.ui.i.at = Some([x, y]);
                (v.ui.i.pressed, v.ui.i.down, v.ui.i.released) = (down, down, up);
                v.frame(&to, 1.0, size, 1.0).unwrap();
            }
        };
        let s = [1200.0, 820.0];
        shot(&mut v, "1-first", s, 1.25);
        // the pointer over a style, and then the color of the one that is on
        v.ui.i.at = Some([150.0, 480.0]);
        v.wear(Pick::Ready(Style::IslandsFrosted));
        shot(&mut v, "2-worn", s, 1.25);
        for (i, name) in ["color", "scenes", "keys", "program", "corner"].into_iter().enumerate() {
            v.ui.i.at = None;
            v.part(i);
            shot(&mut v, &format!("3-{name}"), s, 1.0);
        }
        v.wear(Pick::Ready(Style::DockGlass));
        v.config.dock.only_covering = true;
        v.part(5);
        shot(&mut v, "3-dock", s, 1.0);
        v.part(6);
        shot(&mut v, "3-icons", s, 1.0);
        // the rest of the corner, further down, with its clock alone
        v.part(4);
        v.config.corner.hide = ["icons", "keyboard", "date"].map(String::from).to_vec();
        // how far down it goes is only known after it was drawn once
        shot(&mut v, "3-corner-glass", s, 1.0);
        v.ui.i.at = Some([1050.0, 500.0]);
        v.ui.i.wheel = -5.6;
        shot(&mut v, "3-corner-glass", s, 1.0);
        v.ui.i.wheel = 99.0;
        v.wear(Pick::Ready(Style::IslandsFrosted));
        v.part(0);
        // a change makes a copy, and the shelf of the person has it
        press(&mut v, 1050.0, 480.0, s);
        press(&mut v, 1010.0, 560.0, s);
        v.config.favor(Pick::Ready(Style::DockGlass), true);
        press(&mut v, 150.0, 322.0, s);
        shot(&mut v, "4-mine", s, 1.0);
        v.ui.i.keys.push((VK_TAB, 0));
        shot(&mut v, "5-small", [960.0, 640.0], 1.0);
        println!("{theme}: {} of mine, {:?}", v.config.mine.len(), v.config.mine.first().map(|m| &m.name));
    }
}
