//! The menu drawn to files over a picture, with the programs of this computer and files that do not exist.
use super::book::{self, Ask, Came};
use super::view::{ICON, SIZE, Tab, View};
use crate::words::Lang;
use soleira_shell::programs::Recent;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant, SystemTime};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub fn run(folder: &str) {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    std::fs::create_dir_all(folder).unwrap();
    for (theme, light) in [("dark", false), ("light", true)] {
        let mut v = View::new(if light { Lang::En } else { Lang::Pt }).unwrap();
        let k = 1.25;
        let side = (ICON * k) as u32;
        v.dress(light, side, true);
        let (ask, asked) = channel();
        let (to, from) = channel();
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            book::read(asked, |c| {
                let _ = to.send(c);
            });
        });
        ask.send(Ask::Look { side, light, pins: v.kept.pins.is_none() }).unwrap();
        let start = Instant::now();
        while let Ok(c) = from.recv_timeout(Duration::from_secs(5)) {
            match c {
                Came::Programs(p) => {
                    println!("{} programs in {} ms", p.len(), start.elapsed().as_millis());
                    v.programs = p;
                }
                Came::Pins(p) => v.kept.pins = Some(p),
                Came::Picture(n, s, b) => v.picture(n, s, &b),
                Came::Person(_) => v.person = "Ana Souza".into(),
                Came::Recents(_) => {}
            }
        }
        println!("everything in {} ms", start.elapsed().as_millis().saturating_sub(5000));
        let files = ["Orçamento 2027.xlsx", "Roteiro do vídeo.docx", "Notas da reunião.txt", "Mapa.pdf"];
        let recents: Vec<Recent> = files.iter().enumerate().map(|(i, n)| Recent { name: n.to_string(), path: format!(r"C:\Users\Ana\Documents\{n}"), when: SystemTime::now() - Duration::from_secs(400 * 9u64.pow(i as u32)) }).collect();
        let shot = |v: &mut View, name: &str| {
            let tall = v.tall();
            let (w, h) = ((SIZE[0] * k) as u32, (tall * k) as u32);
            let t = v.c.gpu.texture(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, 1).unwrap();
            let to = v.c.over(&t).unwrap();
            for _ in 0..4 {
                v.frame(&to, k, [SIZE[0], tall], 0.0, 1.0).unwrap();
            }
            let (_, _, mut b) = v.c.gpu.read(&t.tex).unwrap();
            for (i, p) in b.chunks_exact_mut(4).enumerate() {
                let y = i as f32 / (w * h) as f32;
                let back = if light { [0.83 - 0.05 * y, 0.85 - 0.04 * y, 0.90 - 0.02 * y] } else { [0.14 + 0.05 * y, 0.16 + 0.04 * y, 0.23 - 0.03 * y] };
                let a = p[3] as f32 / 255.0;
                let to = |c: u8, b: f32| (c as f32 + b * 255.0 * (1.0 - a)).min(255.0) as u8;
                (p[0], p[1], p[2], p[3]) = (to(p[2], back[0]), to(p[1], back[1]), to(p[0], back[2]), 255);
            }
            image::save_buffer(format!("{folder}/{theme}-{name}.png"), &b, w, h, image::ColorType::Rgba8).unwrap();
        };
        v.ui.i.at = Some([170.0, 180.0]);
        shot(&mut v, "1-pins");
        v.ui.i.at = Some([170.0, 180.0]);
        v.ui.i.right = true;
        shot(&mut v, "2-of");
        v.ui.i.keys.push((VK_ESCAPE, 0));
        v.tab = Tab::All;
        v.ui.i.at = Some([580.0, 607.0]);
        shot(&mut v, "3-all");
        v.tab = Tab::Recent;
        v.recents = Some(recents);
        shot(&mut v, "4-recent");
        v.tab = Tab::Pins;
        v.ui.i.at = None;
        v.ui.i.text = if light { "s" } else { "con" }.into();
        shot(&mut v, "5-found");
        v.ui.i.keys.push((VK_ESCAPE, 0));
        for (down, up) in [(true, false), (false, true)] {
            v.ui.i.at = Some([634.0 - 20.0, v.tall() - 31.0]);
            (v.ui.i.pressed, v.ui.i.down, v.ui.i.released) = (down, down, up);
            shot(&mut v, "6-power");
        }
    }
}
