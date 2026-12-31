//! A style seen small: the wallpaper of the person, and the bar over it as the program would dress it. The places and the
//! colors come from the same arithmetic of the bar (`plan`), the frost from the same matrices and the glass from the same
//! shaders, so what is shown is what will be worn.
use super::canvas::*;
use crate::dock::{Sizes, fit};
use crate::effect::{support, wash};
use crate::ink::{bake, margin, small};
use crate::style::{Adjust, Around, Room, Style, TRAY, corner, deep, plan};
use soleira_glass::material::{Behind, Look, Material, Own, Piece};
use soleira_shell::bars::Side;
use soleira_shell::icon::Icon;
use std::collections::HashMap;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::core::*;

/// What goes on the bar: Start, the programs, and the Recycle Bin of the docks.
#[derive(Clone, Default)]
pub struct Row {
    pub start: Option<Icon>,
    pub programs: Vec<Icon>,
    /// the same two as the bar of Windows shows them, that is not ours to draw
    pub plain: (Option<Icon>, Vec<Icon>),
    pub trash: Option<Icon>,
    pub clock: String,
}

#[derive(Clone, Debug)]
pub struct Shot {
    pub style: Style,
    pub adjust: Adjust,
    pub around: Around,
    /// how much of a monitor it shows, in units, and its size in pixels
    pub units: [f32; 2],
    pub px: [u32; 2],
    pub programs: usize,
}

pub struct Painter {
    material: Material,
    /// icons ready in a size: which one, its side, whether it has a shadow, and the theme
    baked: HashMap<(usize, u32, bool, bool), ID2D1Bitmap1>,
}

const BAR: f32 = 48.0;

fn set(e: &ID2D1Effect, i: i32, kind: D2D1_PROPERTY_TYPE, v: &[u8]) -> Result<()> {
    unsafe { e.SetValue(i as u32, kind, v) }
}
fn matrix(c: &Canvas, from: &ID2D1Effect, m: crate::effect::Matrix) -> Result<ID2D1Effect> {
    unsafe {
        let e = c.c.CreateEffect(&CLSID_D2D1ColorMatrix)?;
        e.SetInput(0, &from.GetOutput()?, true);
        set(&e, D2D1_COLORMATRIX_PROP_COLOR_MATRIX.0, D2D1_PROPERTY_TYPE_MATRIX_5X4, bytemuck_of(&m))?;
        set(&e, D2D1_COLORMATRIX_PROP_CLAMP_OUTPUT.0, D2D1_PROPERTY_TYPE_BOOL, &1i32.to_le_bytes())?;
        Ok(e)
    }
}
fn bytemuck_of(m: &crate::effect::Matrix) -> &[u8] {
    // plain numbers, one after the other
    unsafe { std::slice::from_raw_parts(m.as_ptr() as *const u8, size_of_val(m)) }
}
fn blur(c: &Canvas, of: &ID2D1Bitmap1, much: f32) -> Result<ID2D1Effect> {
    unsafe {
        let e = c.c.CreateEffect(&CLSID_D2D1GaussianBlur)?;
        e.SetInput(0, of, true);
        set(&e, D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0, D2D1_PROPERTY_TYPE_FLOAT, &much.to_le_bytes())?;
        set(&e, D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0, D2D1_PROPERTY_TYPE_ENUM, &(D2D1_BORDER_MODE_HARD.0 as u32).to_le_bytes())?;
        Ok(e)
    }
}
fn lay(c: &Canvas, e: &ID2D1Effect) -> Result<()> {
    unsafe {
        c.c.DrawImage(&e.GetOutput()?, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
        Ok(())
    }
}

impl Painter {
    pub fn new(c: &Canvas) -> Result<Painter> {
        Ok(Painter { material: Material::new(&c.gpu)?, baked: HashMap::new() })
    }
    pub fn forget_icons(&mut self) {
        self.baked.clear();
    }
    fn icon(&mut self, c: &Canvas, n: usize, i: &Icon, side: u32, shadow: bool, light: bool) -> Option<(ID2D1Bitmap1, f32)> {
        let side = side.max(4);
        let key = (n, side, shadow, light);
        if !self.baked.contains_key(&key) {
            let m = if shadow { margin(side) } else { 0 };
            let all = side + 2 * m;
            let bits = if shadow { bake(i, side, light) } else { small(i, side) };
            self.baked.insert(key, c.picture(all, all, &bits).ok()?);
        }
        Some((self.baked[&key].clone(), if shadow { margin(side) as f32 } else { 0.0 }))
    }

    /// The wallpaper filling a size, seen from its bottom.
    fn cover(c: &Canvas, paper: Option<&ID2D1Bitmap1>, around: &Around, w: f32, h: f32) -> Result<()> {
        unsafe {
            let Some(p) = paper else {
                // nobody could read it: the colors that Windows has
                let (a, b) = around.paper.unwrap_or(if around.light { ([0.76, 0.82, 0.86], [0.60, 0.68, 0.74]) } else { ([0.16, 0.22, 0.28], [0.07, 0.10, 0.14]) });
                c.c.FillRectangle(&rect([0.0, 0.0, w, h]), &c.blend(&[(0.0, a, 1.0), (1.0, b, 1.0)], [0.0, 0.0], [w * 0.4, h])?);
                return Ok(());
            };
            let s = p.GetSize();
            let k = (w / s.width).max(h / s.height);
            let (sw, sh) = (w / k, h / k);
            let from = D2D_RECT_F { left: (s.width - sw) / 2.0, top: s.height - sh, right: (s.width + sw) / 2.0, bottom: s.height };
            c.c.DrawBitmap(p, Some(&rect([0.0, 0.0, w, h])), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, Some(&from), None);
            Ok(())
        }
    }

    pub fn draw(&mut self, c: &Canvas, paper: Option<&ID2D1Bitmap1>, row: &Row, s: &Shot) -> Result<ID2D1Bitmap1> {
        let [pw, ph] = s.px.map(|v| v.max(8));
        let z = pw as f32 / s.units[0];
        let (w, h) = (s.units[0], ph as f32 / z);
        let light = s.around.light;

        // where things would be on a real bar of this width
        let clock = corner(s.style, &s.adjust, BAR, deep(Side::Bottom, false), Some(Sizes::stands(&s.adjust)));
        // a sample is much narrower than a bar
        let (long, shift) = (78.0 * clock.scale, clock.along.min(w * 0.12));
        let tray = [w - shift - long, h - BAR, w - shift, h];
        let mut room = Room { bar: [0.0, h - BAR, w, h], side: Side::Bottom, programs: vec![], tray: Some(tray), dock: None, shift, deep: deep(Side::Bottom, false) };
        let mut places: Vec<(usize, [f32; 3])> = vec![];
        let mut dock_line = None;
        let mut dock_round = 0.0;
        if s.style.dock() {
            let space = w - 2.0 * (shift + long + 9.0 + 12.0);
            let (side, n) = fit(s.programs.min(row.programs.len()), space, s.adjust.icons.unwrap_or(44.0), s.adjust.height);
            let sizes = Sizes::of(side, s.adjust.height.map(|x| x * side / s.adjust.icons.unwrap_or(44.0)));
            let long = sizes.width(n + 2, 1);
            let base = h - s.adjust.gap.unwrap_or(6.0).min(60.0);
            room.dock = Some([(w - long) / 2.0, base - sizes.height, (w + long) / 2.0, base]);
            let mut x = (w - long) / 2.0 + sizes.pad;
            let y = base - sizes.under - side;
            for i in 0..=n {
                places.push((i, [x, y, side]));
                x += sizes.step();
            }
            dock_line = Some([x - sizes.gap / 2.0 + sizes.line() / 2.0 - 0.75, y + side * 0.12, 1.5, side * 0.76]);
            places.push((100, [x + sizes.line(), y, side]));
            dock_round = s.adjust.corners.unwrap_or(26.0 * (side / 44.0).sqrt()).min(sizes.height / 2.0);
        } else {
            // on a narrow monitor Windows puts the ones that do not fit away
            let most = ((w - 2.0 * (78.0 + 9.0)) / 44.0).max(1.0) as usize;
            let n = (s.programs.min(row.programs.len()) + 1).min(most);
            let from = (w - n as f32 * 44.0) / 2.0;
            room.programs = vec![[from, h - BAR, from + n as f32 * 44.0, h]];
            places.extend((0..n).map(|i| (i, [from + i as f32 * 44.0 + 10.0, h - BAR + 12.0, 24.0])));
        }
        let clock = corner(s.style, &s.adjust, BAR, room.deep, room.stands());
        let plan = plan(s.style, &s.adjust, &s.around, &room);
        let rounds: Vec<f32> = (0..plan.pieces.len()).map(|i| if i == 0 && s.style.dock() { dock_round } else { plan.round_of(i) }).collect();
        let ends = room.dock.map_or([0.0, w], |d| [d[0], d[2]]);
        let boxes: Vec<(Box, f32)> = plan.pieces.iter().zip(&rounds).enumerate().filter(|(i, _)| !(plan.hollow && *i == TRAY)).filter_map(|(_, (p, r))| p.map(|p| ([p[0], p[1], p[2] - p[0], p[3] - p[1]], *r))).collect();

        // what is behind, as a texture that both Direct2D and the glass can read
        let back = c.gpu.texture(pw, ph, DXGI_FORMAT_B8G8R8A8_UNORM, 1)?;
        let behind = c.over(&back)?;
        c.on(&behind, z, |c| Self::cover(c, paper, &s.around, w, h))?;
        let out = c.sheet(pw, ph)?;

        let glass = match &plan.glass {
            Some(g) => {
                let front = c.gpu.texture(pw, ph, DXGI_FORMAT_B8G8R8A8_UNORM, 1)?;
                let tall = boxes.first().map_or(42.0, |b| b.0[3]);
                let mut look = Look::bar(tall);
                look.frost = g.frost;
                look.tint = g.tint;
                look.tint_to = g.tint_to;
                look.ends = ends.map(|v| v * z);
                look.pale = light as u8 as f32;
                let common = Own { refraction: g.refraction, frost: g.frost, shine: 1.0, clear: 0.0, tint: g.tint, alone: 0.0 };
                let of_clock = plan.pieces[TRAY].filter(|_| !plan.hollow).map(|t| [t[0], t[1], t[2] - t[0], t[3] - t[1]]);
                let pieces: Vec<Piece> = boxes.iter().map(|(b, r)| Piece::new([b[0] * z, b[1] * z, (b[0] + b[2]) * z, (b[1] + b[3]) * z], (r * z).max(1.0)).made_of(if of_clock == Some(*b) { g.tray } else { common })).collect();
                self.material.draw(&c.gpu, &front.levels[0], (pw, ph), z, &Behind { strip: &back, from: [0.0, 0.0], linear: None }, &pieces, &look, None, &[], 1.0, true)?;
                Some(c.over(&front)?)
            }
            None => None,
        };
        // the outline of the pieces out of focus, for the shadow and for the support with no edge
        let cloud = c.sheet(pw, ph)?;
        let soft = plan.levels.soft > 0.0;
        c.on(&cloud, z, |c| {
            boxes.iter().for_each(|(b, r)| c.fill(*b, *r, [0.0; 3], 1.0));
            Ok(())
        })?;
        let hazy = c.sheet(pw, ph)?;
        c.on(&hazy, 1.0, |c| lay(c, &blur(c, &cloud, if soft { 12.0 } else { 6.0 } * z)?))?;

        let l = plan.levels;
        // everything that takes the wallpaper through a matrix, ready before the drawing
        let through = |m: crate::effect::Matrix, far: f32, mask: Option<&ID2D1Bitmap1>| -> Result<ID2D1Bitmap1> {
            let to = c.sheet(pw, ph)?;
            c.on(&to, 1.0, |c| {
                lay(c, &matrix(c, &blur(c, &behind, far * z)?, m)?)?;
                if let Some(m) = mask {
                    unsafe { c.c.DrawImage(m, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_DESTINATION_IN) };
                }
                Ok(())
            })?;
            Ok(to)
        };
        let plain = glass.is_none();
        let hold = (plain && soft).then(|| through(if light { support(1.0, -2.2, 1.7) } else { support(0.0, 2.2, -0.5) }, 22.0, Some(&hazy))).transpose()?;
        let frost = (plain && l.frost > 0.0).then(|| through(if light { wash(1.35, 0.46, [0.50, 0.505, 0.515]) } else { wash(1.4, 0.56, [0.040, 0.043, 0.052]) }, 24.0, None)).transpose()?;
        let veil = (plain && l.veil > 0.0).then(|| through(if light { support(1.0, -1.1, 0.55) } else { support(0.0, 1.25, -0.5) }, 24.0, None)).transpose()?;
        let ink: Rgb = if light { [0.1; 3] } else { [1.0; 3] };
        let icons: Vec<_> = places
            .iter()
            .filter_map(|(n, [x, y, side])| {
                let i = match n {
                    0 if s.style.dock() => row.start.as_ref()?,
                    0 => row.plain.0.as_ref()?,
                    100 => row.trash.as_ref()?,
                    n if s.style.dock() => row.programs.get(n - 1)?,
                    n => row.plain.1.get(n - 1)?,
                };
                let (b, m) = self.icon(c, *n, i, (side * z).round() as u32, s.style.dock(), light)?;
                let m = m / z;
                Some((b, [x - m, y - m, side + 2.0 * m, side + 2.0 * m]))
            })
            .collect();
        c.on(&out, z, |c| unsafe {
            c.image(&behind, [0.0, 0.0, w, h], 1.0);
            if let Some(g) = &glass {
                c.image(g, [0.0, 0.0, w, h], 1.0);
            } else {
                if let Some(hold) = &hold {
                    c.image(hold, [0.0, 0.0, w, h], l.soft * 0.69);
                }
                if l.shadow > 0.0 {
                    c.image(&hazy, [0.0, 2.5, w, h], if light { 0.30 } else { 0.55 } * l.shadow * 0.8);
                }
                for (b, r) in &boxes {
                    c.inside(*b, *r)?;
                    for (i, much) in [(&frost, l.frost), (&veil, l.veil)] {
                        if let Some(i) = i {
                            c.image(i, [0.0, 0.0, w, h], much);
                        }
                    }
                    if l.tint > 0.0 {
                        c.c.FillRectangle(&rect(*b), &c.blend(&[(0.0, l.from, l.tint), (1.0, l.to, l.tint)], [ends[0], 0.0], [ends[1], 0.0])?);
                    }
                    c.free();
                    if l.line > 0.0 {
                        let e = 1.0 / z;
                        let (a, z2) = if light { (([1.0; 3], 0.95), ([0.0; 3], 0.10)) } else { (([1.0; 3], 0.24), ([1.0; 3], 0.07)) };
                        let brush = c.blend(&[(0.0, a.0, a.1 * l.line), (1.0, z2.0, z2.1 * l.line)], [0.0, b[1]], [0.0, b[1] + b[3]])?;
                        c.c.DrawRoundedRectangle(&round([b[0] + e / 2.0, b[1] + e / 2.0, b[2] - e, b[3] - e], r - e / 2.0), &brush, e, None);
                    }
                }
            }
            if let Some(b) = dock_line {
                c.fill(b, 0.75, ink, 0.28);
            }
            for (i, b) in &icons {
                c.image(i, *b, 1.0);
            }
            c.write_in(&row.clock, Font::Text, 12.5 * clock.scale, ink, 1.0, [tray[0], tray[1] - clock.lift, 66.0 * clock.scale, BAR], At::Right);
            Ok(())
        })?;
        Ok(out)
    }
}
