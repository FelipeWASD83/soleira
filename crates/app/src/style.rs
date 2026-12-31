//! The styles: what each one looks like and where its pieces go. Only numbers here, nothing of Windows.
//! Lengths are in units (1 at 100% scale); places are inside the drawing of one bar.
use serde::{Deserialize, Serialize};
use soleira_glass::material::Own;
use soleira_shell::bars::Side;

#[derive(Hash, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Style {
    Transparent,
    #[default]
    Frosted,
    Color,
    FloatingGlass,
    FloatingFrosted,
    IslandsGlass,
    IslandsFrosted,
    DockGlass,
    DockFrosted,
}
impl Style {
    pub const ALL: [Style; 9] = [Style::DockGlass, Style::DockFrosted, Style::Transparent, Style::Frosted, Style::Color, Style::FloatingGlass, Style::FloatingFrosted, Style::IslandsGlass, Style::IslandsFrosted];
    pub fn glass(self) -> bool {
        matches!(self, Style::FloatingGlass | Style::IslandsGlass | Style::DockGlass)
    }
    /// The programs leave the bar of Windows and float. Until that is done, and if it cannot be, a dock looks like islands.
    pub fn dock(self) -> bool {
        matches!(self, Style::DockGlass | Style::DockFrosted)
    }
    pub fn islands(self) -> bool {
        self.dock() || matches!(self, Style::IslandsGlass | Style::IslandsFrosted)
    }
    pub fn loose(self) -> bool {
        self.islands() || matches!(self, Style::FloatingGlass | Style::FloatingFrosted)
    }
}

/// What a person changed in a style. Nothing here means the style as it was made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Adjust {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blur: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refraction: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corners: Option<f32>,
    /// how much of the bar the pieces take, across it
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<f32>,
    /// distance from the ends of the monitor
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gap: Option<f32>,
    /// side of the icons of a dock
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icons: Option<f32>,
    /// the piece of the clock, where it is a piece of its own: across the bar, its corners, and from it to the end
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tray_height: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tray_corners: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tray_gap: Option<f32>,
    /// how much of it goes past its icons
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tray_pad: Option<f32>,
    /// false: no glass, frost or color behind it, and the text goes on the wallpaper
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tray_glass: Option<bool>,
    /// the size of what is in it, 1 is the one of Windows
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tray_scale: Option<f32>,
    /// how far from the middle of the bar, away from the edge of the monitor
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tray_lift: Option<f32>,
    /// more room between its parts, and past the last one
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tray_space: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tray_tail: Option<f32>,
    /// its glass, where it is not the one of the bar: how much it bends, blurs, shines and shows, its color and how much of it
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tray_refraction: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tray_blur: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tray_shine: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tray_clear: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tray_color: Option<Color>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tray_opacity: Option<f32>,
    /// without glass, how much of the cloud that holds the text up
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tray_halo: Option<f32>,
    /// while something plays, the color is the one of its cover
    #[serde(skip_serializing_if = "Option::is_none")]
    pub music: Option<bool>,
}
impl Adjust {
    /// A file is only data: whatever is out of the limits, or is not a number, becomes something that works.
    pub fn sane(self) -> Adjust {
        let fit = |v: Option<f32>, lo: f32, hi: f32| v.filter(|x| x.is_finite()).map(|x| x.clamp(lo, hi));
        Adjust {
            color: self.color,
            opacity: fit(self.opacity, 0.1, 1.0),
            blur: fit(self.blur, 0.0, 30.0),
            refraction: fit(self.refraction, 0.0, 2.0),
            corners: fit(self.corners, 0.0, 40.0),
            height: fit(self.height, 34.0, 110.0),
            gap: fit(self.gap, 0.0, 200.0),
            icons: fit(self.icons, 32.0, 64.0),
            tray_height: fit(self.tray_height, 20.0, AS_THE_DOCK),
            tray_corners: fit(self.tray_corners, 0.0, AS_THE_DOCK / 2.0),
            tray_gap: fit(self.tray_gap, 0.0, 1200.0),
            tray_pad: fit(self.tray_pad, 0.0, 40.0),
            tray_glass: self.tray_glass.filter(|on| !on),
            tray_scale: fit(self.tray_scale, SCALES[0], SCALES[1]),
            tray_lift: fit(self.tray_lift, -16.0, 16.0),
            tray_space: fit(self.tray_space, SPACES[0], SPACES[1]),
            tray_tail: fit(self.tray_tail, 0.0, 40.0),
            tray_refraction: fit(self.tray_refraction, 0.0, 2.0),
            tray_blur: fit(self.tray_blur, 0.0, 30.0),
            tray_shine: fit(self.tray_shine, 0.0, 2.0),
            tray_clear: fit(self.tray_clear, 0.0, 1.0),
            tray_color: self.tray_color,
            tray_opacity: fit(self.tray_opacity, 0.1, 1.0),
            tray_halo: fit(self.tray_halo, 0.0, 1.0),
            music: self.music,
        }
    }
    pub fn untouched(&self) -> bool {
        *self == Adjust::default()
    }
    /// The same, with the corner of the clock as it was made.
    pub fn without_corner(self) -> Adjust {
        Adjust { color: self.color, opacity: self.opacity, blur: self.blur, refraction: self.refraction, corners: self.corners, height: self.height, gap: self.gap, icons: self.icons, music: self.music, ..Default::default() }
    }
}

pub const SCALES: [f32; 2] = [0.5, 2.0];
/// The tallest the glass of the corner may be told to be: more than any dock, so it is always the height of the one there is.
pub const AS_THE_DOCK: f32 = 110.0;
pub const SPACES: [f32; 2] = [-8.0, 24.0];
/// How big what is on the corner may be: it is drawn inside the bar, and past it nothing would show.
pub fn biggest(thick: f32, deep: f32) -> f32 {
    (thick / deep).clamp(1.0, SCALES[1])
}
/// a piece ends this far from the end of the bar
const END: f32 = 5.0;

/// Where the corner of the clock should be and its size, in the same way for the piece behind it and for what is on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub scale: f32,
    /// from the end of the bar to the end of the piece
    pub gap: f32,
    /// how far what is on it goes from the end: up to [`END`] only the piece does
    pub along: f32,
    /// how much of that is glass past the last thing
    pub tail: f32,
    /// how far from the middle of the bar its things are, away from the edge of the monitor
    pub lift: f32,
    /// how much of that was asked for, and how far it may go to each side
    pub moved: f32,
    pub lifts: [f32; 2],
    /// how tall the piece is, how far from the edge of the monitor it stands, and its corners when nobody chose them
    pub height: f32,
    pub foot: f32,
    pub round: f32,
    pub glass: bool,
}
/// How much of the bar the things of the corner take across it. `two`: the time and the date, one over the other.
pub fn deep(side: Side, two: bool) -> f32 {
    if side.upright() { 72.0 } else if two { 34.0 } else { 22.0 }
}
/// `dock`: how far from the edge it is and how tall, when there is one. Beside it the piece may be as tall as it is.
pub fn corner(style: Style, adjust: &Adjust, thick: f32, deep: f32, dock: Option<[f32; 2]>) -> Corner {
    let scale = adjust.tray_scale.unwrap_or(1.0).min(biggest(thick, deep));
    let tail = if style.islands() { adjust.tray_tail.unwrap_or(0.0) } else { 0.0 };
    let (own, gap) = if style.dock() || !style.loose() { (None, END * style.dock() as u8 as f32) } else { (adjust.height, adjust.gap.unwrap_or(END)) };
    let height = adjust.tray_height.or(own).unwrap_or(((thick - 6.0) * scale).clamp(28.0, thick - 2.0));
    let dock = dock.filter(|d| style.dock() && d[1] > thick);
    let height = height.min(dock.map_or(thick - 2.0, |d| d[1]));
    let gap = adjust.tray_gap.unwrap_or(gap);
    let glass = !style.islands() || adjust.tray_glass != Some(false);
    // it is drawn inside the bar and nowhere else, and the piece does not go past the edge of the monitor either
    let free = ((thick - deep * scale) / 2.0).max(0.0).floor();
    // taller than the bar it goes, little by little, to where the dock stands, until it is as tall and in line with it
    let plain = thick - 6.0;
    let near = dock.map_or(0.0, |d| ((height - plain) / (d[1] - plain)).clamp(0.0, 1.0));
    let foot = dock.filter(|_| near > 0.0).map_or(((thick - height) / 2.0).clamp(1.0, thick * 0.3), |d| 3.0 + (d[0] - 3.0) * near);
    // one line alone has some air around it
    let seen = if deep < 30.0 { deep - 4.0 } else { deep } * scale;
    let most = ((thick - seen) / 2.0).max(0.0).floor();
    // a dock far from the edge: what cannot go up that much still has glass under it
    let foot = if near > 0.0 { foot.min((thick / 2.0 + most - seen / 2.0 - 3.0).max(1.0)) } else { foot };
    // and what is on it stays in its middle, as far as the bar lets it: nothing of it is seen past the bar
    let up = if glass { (foot + height / 2.0 - thick / 2.0).max(0.0) * (near > 0.0) as u8 as f32 } else { 0.0 };
    let low = if style.islands() && glass { (foot - 1.0).clamp(0.0, free) } else { free };
    let lifts = [-low.floor(), if up > 0.0 { (free - up).max(0.0).floor() } else { free }];
    let moved = adjust.tray_lift.unwrap_or(0.0).clamp(-low, lifts[1]);
    let round = dock.map_or(19.0, |d| 19.0 + (adjust.corners.unwrap_or(26.0 * (d[1] / 72.0).sqrt()).min(d[1] / 2.0) - 19.0) * near);
    let lift = if up > 0.0 { (up + moved).min(most) } else { moved };
    Corner { scale, gap, along: (gap - if style.loose() { END } else { 0.0 }).max(0.0) + tail, tail, lift, moved, lifts, height, foot: foot + moved, round, glass }
}

/// `windows` follows the accent color of Windows and `wallpaper` what is on the desktop; the others are written as
/// #rrggbb, one or two of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Color {
    Windows,
    Wallpaper,
    Plain([f32; 3]),
    Blend([f32; 3], [f32; 3]),
}
pub fn hex(s: &str) -> Option<[f32; 3]> {
    let s = s.trim().strip_prefix('#')?;
    if s.len() != 6 || !s.is_ascii() {
        return None;
    }
    let one = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok().map(|v| v as f32 / 255.0);
    Some([one(0)?, one(2)?, one(4)?])
}
impl std::str::FromStr for Color {
    type Err = String;
    fn from_str(s: &str) -> Result<Color, String> {
        let bad = || format!("not a color: {s}");
        if s == "windows" {
            return Ok(Color::Windows);
        }
        if s == "wallpaper" {
            return Ok(Color::Wallpaper);
        }
        // the > has a meaning of its own on a command line, so a dash is as good
        match s.split_once(['>', '-']) {
            Some((a, b)) => Ok(Color::Blend(hex(a).ok_or_else(bad)?, hex(b).ok_or_else(bad)?)),
            None => Ok(Color::Plain(hex(s).ok_or_else(bad)?)),
        }
    }
}
impl std::fmt::Display for Color {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let h = |c: &[f32; 3]| c.map(|v| format!("{:02x}", (v.clamp(0.0, 1.0) * 255.0).round() as u8)).concat();
        match self {
            Color::Windows => f.write_str("windows"),
            Color::Wallpaper => f.write_str("wallpaper"),
            Color::Plain(a) => write!(f, "#{}", h(a)),
            Color::Blend(a, b) => write!(f, "#{}>#{}", h(a), h(b)),
        }
    }
}
impl Serialize for Color {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}
impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Color, D::Error> {
        // a color that cannot be read is the one of Windows, not a file that does not open
        Ok(String::deserialize(d)?.parse().unwrap_or(Color::Windows))
    }
}

/// How Windows looks now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Around {
    /// the bar has dark text
    pub light: bool,
    pub accent: [f32; 3],
    /// the person turned the transparency of Windows off
    pub solid: bool,
    /// the colors of the wallpaper of this monitor, once they are known
    pub paper: Option<Pair>,
    /// and of what is playing, while it does
    pub song: Option<Pair>,
}
pub type Pair = ([f32; 3], [f32; 3]);

fn light_of(c: [f32; 3]) -> f32 {
    let l = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * l(c[0]) + 0.7152 * l(c[1]) + 0.0722 * l(c[2])
}
pub fn contrast(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (a, b) = (light_of(a), light_of(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
/// The same color, as dark (or as light) as it must be for the text that Windows puts on it.
pub fn readable(c: [f32; 3], light: bool) -> [f32; 3] {
    let (text, to) = if light { ([0.1; 3], 1.0) } else { ([1.0; 3], 0.0) };
    let mut k = 0.0;
    while k < 1.0 {
        let now = c.map(|v| v + (to - v) * k);
        if contrast(now, text) >= 5.0 {
            return now;
        }
        k += 0.02;
    }
    [to; 3]
}

pub const MOST: usize = 4;
/// Slots: what each piece is. A piece keeps its slot when the style changes, so the movement tells what became what.
pub const PROGRAMS: usize = 0;
pub const TRAY: usize = 1;

/// Where things are inside the drawing of one bar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Room {
    pub bar: [f32; 4],
    pub side: Side,
    pub programs: Vec<[f32; 4]>,
    pub tray: Option<[f32; 4]>,
    /// where the programs are when they left the bar
    pub dock: Option<[f32; 4]>,
    /// how far from the end the corner of the clock really is
    pub shift: f32,
    /// how much of the bar what is on it takes
    pub deep: f32,
}

impl Room {
    /// How far from the edge of the monitor the dock is, and how tall.
    pub fn stands(&self) -> Option<[f32; 2]> {
        let up = self.side.upright();
        let (d, b) = (split(self.dock?, up).1, split(self.bar, up).1);
        Some([if self.side.inward() < 0.0 { b[1] - d[1] } else { d[0] - b[0] }, d[1] - d[0]])
    }
}

/// Where a bar should be going.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub pieces: [Option<[f32; 4]>; MOST],
    pub radius: f32,
    /// of the piece of the clock, when it is another
    pub corner: Option<f32>,
    /// the piece of the clock is only a place: nothing is drawn behind it
    pub hollow: bool,
    /// and how much of that halo
    pub halo: f32,
    pub levels: Levels,
    pub glass: Option<Glass>,
}
impl Plan {
    pub fn round_of(&self, slot: usize) -> f32 {
        self.corner.filter(|_| slot == TRAY).unwrap_or(self.radius)
    }
}
/// How much there is of each layer, 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Levels {
    /// what is behind, blurred by Windows
    pub frost: f32,
    /// the support that only shows where the background would hide the text
    pub veil: f32,
    pub tint: f32,
    pub line: f32,
    pub shadow: f32,
    pub from: [f32; 3],
    pub to: [f32; 3],
    /// the support of the transparent style, that has no edge
    pub soft: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    pub frost: f32,
    /// 1 is the glass as it was made
    pub refraction: f32,
    pub tint: [f32; 4],
    /// the color at the other end
    pub tint_to: [f32; 3],
    /// what the piece of the clock is made of, when it is alone
    pub tray: Own,
}

/// pieces closer than this are one
const TOUCH: f32 = 14.0;
/// glass and frost around the buttons
const PAD: f32 = 9.0;

/// Along the bar and across it, whatever side it is on.
fn split(r: [f32; 4], upright: bool) -> ([f32; 2], [f32; 2]) {
    if upright { ([r[1], r[3]], [r[0], r[2]]) } else { ([r[0], r[2]], [r[1], r[3]]) }
}
fn whole(along: [f32; 2], across: [f32; 2], upright: bool) -> [f32; 4] {
    if upright { [across[0], along[0], across[1], along[1]] } else { [along[0], across[0], along[1], across[1]] }
}

fn islands(room: &Room, along: [f32; 2], across: [f32; 2], gap: f32, end: f32) -> [Option<[f32; 4]>; MOST] {
    let up = room.side.upright();
    let (first, last) = (along[0] + gap, along[1] - gap);
    let mut out = [None; MOST];
    let span = |r: &[f32; 4]| {
        let a = split(*r, up).0;
        [(a[0] - PAD).max(first), (a[1] + PAD).min(last)]
    };
    let mut blocks: Vec<(usize, [f32; 2])> = room.programs.iter().take(MOST - 1).enumerate().skip(room.dock.is_some() as usize).map(|(i, r)| (if i == 0 { PROGRAMS } else { i + 1 }, span(r))).collect();
    if let Some(t) = &room.tray {
        // the clock lives at the end of the bar, or of the room it was given, and its island goes until there
        let from = (split(*t, up).0[0] - PAD).max(first);
        blocks.push((TRAY, [from, along[1] - end]));
    }
    blocks.retain(|b| b.1[1] - b.1[0] > 1.0);
    blocks.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    let mut i = 1;
    while i < blocks.len() {
        if blocks[i].1[0] - blocks[i - 1].1[1] < TOUCH {
            let gone = blocks.remove(i);
            blocks[i - 1].0 = blocks[i - 1].0.min(gone.0);
            blocks[i - 1].1[1] = blocks[i - 1].1[1].max(gone.1[1]);
        } else {
            i += 1;
        }
    }
    for (slot, a) in blocks {
        out[slot] = Some(whole(a, across, up));
    }
    if room.dock.is_some() {
        out[PROGRAMS] = room.dock;
    }
    out
}

/// The color of a style when nobody chose one.
pub const OWN: Color = Color::Wallpaper;

pub fn plan(style: Style, adjust: &Adjust, around: &Around, room: &Room) -> Plan {
    let song = around.song.filter(|_| adjust.music == Some(true));
    let color = song.map(|(a, b)| Color::Blend(a, b)).or(adjust.color).or((style == Style::Color).then_some(OWN));
    let up = room.side.upright();
    let (along, across) = split(room.bar, up);
    let thick = across[1] - across[0];
    let mut pieces = [None; MOST];
    let (mut radius, mut round, mut hollow) = (0.0, None, false);
    // the transparent style has pieces too: nobody sees them, and what holds the text up is around them
    let bare = style == Style::Transparent && color.is_none();
    if style.loose() || bare {
        // in a dock these numbers are about the dock, and the tray beside it is a plain island
        let clock = corner(style, adjust, thick, room.deep, room.stands());
        let own = Adjust { tray_corners: adjust.tray_corners, tray_pad: adjust.tray_pad, ..Default::default() };
        let adjust = if style.dock() { &own } else { adjust };
        let inset = ((thick - adjust.height.unwrap_or(thick - 6.0)) / 2.0).clamp(1.0, thick * 0.2);
        let (edge, across) = (across, [across[0] + inset, across[1] - inset]);
        let gap = adjust.gap.unwrap_or(5.0).min((along[1] - along[0]) * 0.2);
        // until the parts of the bar are known, islands are one block
        if style.islands() || bare {
            pieces = islands(room, along, across, gap, if bare { room.shift + gap } else { (room.shift - clock.tail).max(0.0) + clock.gap.min(END) });
        }
        // the clock is alone: what was chosen for its piece counts. Joined with the programs it is part of theirs
        if style.islands()
            && let Some(p) = pieces[TRAY].as_mut()
        {
            let mut a = split(*p, up).0;
            let c = if room.side.inward() < 0.0 { [edge[1] - clock.foot - clock.height, edge[1] - clock.foot] } else { [edge[0] + clock.foot, edge[0] + clock.foot + clock.height] };
            hollow = !clock.glass;
            if let Some(g) = adjust.tray_pad {
                a[0] += PAD - g;
            }
            round = Some(adjust.tray_corners.or(adjust.corners).unwrap_or(clock.round).min((c[1] - c[0]) / 2.0));
            *p = whole(a, c, up);
        }
        if pieces.iter().all(Option::is_none) {
            pieces[PROGRAMS] = Some(whole([along[0] + gap, along[1] - gap], across, up));
        }
        radius = adjust.corners.unwrap_or(19.0).min((across[1] - across[0]) / 2.0);
    } else {
        // past the ends of the monitor, so that only the edge that faces the desktop shows a line
        let far = 3.0;
        let mut r = whole([along[0] - far, along[1] + far], [across[0] - far, across[1] + far], up);
        match room.side {
            Side::Bottom => r[1] = across[0],
            Side::Top => r[3] = across[1],
            Side::Left => r[2] = across[1],
            Side::Right => r[0] = across[0],
        }
        pieces[PROGRAMS] = Some(r);
    }

    let base = if around.light { [0.95, 0.955, 0.965] } else { [0.105, 0.11, 0.125] };
    let chosen = |c: Option<Color>| {
        let (a, b) = match c {
            None => return None,
            Some(Color::Windows) => (around.accent, around.accent),
            // not known yet: a moment without color, and not the color of something else
            Some(Color::Wallpaper) => around.paper.unwrap_or((base, base)),
            Some(Color::Plain(a)) => (a, a),
            Some(Color::Blend(a, b)) => (a, b),
        };
        Some((readable(a, around.light), readable(b, around.light)))
    };
    let mut levels = Levels { from: base, to: base, ..Default::default() };
    match style {
        Style::Transparent => {
            levels.soft = 1.0;
            if let Some((a, b)) = chosen(color) {
                levels = Levels { from: a, to: b, tint: adjust.opacity.unwrap_or(0.2), ..levels };
            }
        }
        Style::Color => {
            let (a, b) = chosen(color).unwrap();
            levels = Levels { from: a, to: b, tint: adjust.opacity.unwrap_or(0.9), veil: 1.0, line: 0.6, ..levels };
        }
        _ => {
            levels = Levels { frost: 1.0, veil: 1.0, line: 1.0, shadow: style.loose() as u8 as f32, ..levels };
            if let Some((a, b)) = chosen(color) {
                levels = Levels { from: a, to: b, tint: adjust.opacity.unwrap_or(0.45), ..levels };
            }
        }
    }
    // no transparency: every style keeps its shape and its color, and nothing is seen through it
    if around.solid && style != Style::Transparent {
        levels.frost = 0.0;
        levels.veil = 0.0;
        levels.tint = 1.0;
    }
    let glass = (style.glass() && !around.solid).then(|| Glass {
        frost: adjust.blur.unwrap_or(9.0),
        refraction: adjust.refraction.unwrap_or(1.0),
        tint: chosen(color).map_or([0.0; 4], |(a, _)| [a[0], a[1], a[2], adjust.opacity.unwrap_or(0.35)]),
        tint_to: chosen(color).map_or([0.0; 3], |(_, b)| b),
        tray: {
            let (own, common) = (chosen(adjust.tray_color), chosen(color));
            let c = own.or(common).map_or([0.0; 3], |(a, b)| std::array::from_fn(|i| a[i].midpoint(b[i])));
            let much = if own.or(common).is_some() { adjust.tray_opacity.or(adjust.opacity).unwrap_or(0.35) } else { 0.0 };
            Own { refraction: adjust.tray_refraction.or(adjust.refraction).unwrap_or(1.0), frost: adjust.tray_blur.or(adjust.blur).unwrap_or(9.0), shine: adjust.tray_shine.unwrap_or(1.0), clear: adjust.tray_clear.unwrap_or(0.0), tint: [c[0], c[1], c[2], much], alone: own.is_some() as u8 as f32 }
        },
    });
    Plan { pieces, radius, corner: round, hollow, halo: adjust.tray_halo.unwrap_or(1.0), levels, glass }
}

#[cfg(test)]
mod test {
    use super::*;

    const DARK: Around = Around { light: false, accent: [0.0, 0.47, 0.83], solid: false, paper: None, song: None };
    fn room() -> Room {
        Room { bar: [0.0, 40.0, 2752.0, 88.0], side: Side::Bottom, programs: vec![[1221.0, 40.0, 1530.0, 88.0]], tray: Some([2498.0, 40.0, 2752.0, 88.0]), dock: None, shift: 0.0, deep: 34.0 }
    }

    #[test]
    fn islands_follow_the_buttons_and_become_one_when_they_meet() {
        let p = plan(Style::IslandsGlass, &Adjust::default(), &DARK, &room());
        assert_eq!(p.pieces[PROGRAMS], Some([1212.0, 43.0, 1539.0, 85.0]));
        assert_eq!(p.pieces[TRAY], Some([2489.0, 43.0, 2747.0, 85.0]));
        assert!(p.glass.is_some() && p.radius == 19.0);
        let mut r = room();
        r.programs[0][2] = 2480.0;
        let p = plan(Style::IslandsGlass, &Adjust::default(), &DARK, &r);
        assert_eq!(p.pieces, [Some([1212.0, 43.0, 2747.0, 85.0]), None, None, None]);
        // the weather in the corner is a block of its own, and never takes the place of the programs
        let mut r = room();
        r.programs.push([4.0, 40.0, 160.0, 88.0]);
        let p = plan(Style::IslandsFrosted, &Adjust::default(), &DARK, &r);
        assert_eq!(p.pieces[2], Some([5.0, 43.0, 169.0, 85.0]));
        assert_eq!(p.pieces[PROGRAMS], Some([1212.0, 43.0, 1539.0, 85.0]));
    }

    #[test]
    fn a_dock_leaves_the_tray_and_the_weather_where_they_are() {
        let mut r = room();
        r.programs.push([4.0, 40.0, 160.0, 88.0]);
        assert_eq!(plan(Style::DockGlass, &Adjust::default(), &DARK, &r), plan(Style::IslandsGlass, &Adjust::default(), &DARK, &r));
        let at = [1100.0, 10.0, 1650.0, 82.0];
        r.dock = Some(at);
        // even when the buttons of Windows, that nobody sees now, reach the tray
        r.programs[0][2] = 2490.0;
        let p = plan(Style::DockGlass, &Adjust { height: Some(90.0), ..Default::default() }, &DARK, &r);
        assert_eq!(p.pieces, [Some(at), Some([2489.0, 43.0, 2747.0, 85.0]), Some([5.0, 43.0, 169.0, 85.0]), None]);
    }

    #[test]
    fn the_piece_of_the_clock_has_its_own_numbers() {
        let own = Adjust { height: Some(90.0), corners: Some(30.0), tray_height: Some(34.0), tray_corners: Some(8.0), tray_gap: Some(0.0), tray_pad: Some(19.0), ..Default::default() };
        let mut r = room();
        r.dock = Some([1100.0, 10.0, 1650.0, 82.0]);
        let p = plan(Style::DockGlass, &own, &DARK, &r);
        assert_eq!((p.pieces[TRAY], p.round_of(TRAY)), (Some([2479.0, 47.0, 2752.0, 81.0]), 8.0));
        // where it says nothing it goes with the others, and it never makes the bar taller
        let p = plan(Style::IslandsGlass, &Adjust { corners: Some(5.0), ..Default::default() }, &DARK, &room());
        assert_eq!((p.round_of(TRAY), p.round_of(PROGRAMS)), (5.0, 5.0));
        // joined with the programs, it is not a piece
        let mut r = room();
        r.programs[0][2] = 2480.0;
        assert_eq!(plan(Style::IslandsGlass, &own, &DARK, &r).corner, None);
    }

    #[test]
    fn the_corner_goes_where_it_is_told_with_what_is_on_it() {
        let own = Adjust { tray_gap: Some(105.0), tray_scale: Some(0.8), tray_lift: Some(4.0), ..Default::default() };
        let c = corner(Style::DockGlass, &own, 48.0, 34.0, None);
        assert_eq!((c.scale, c.along, c.lift), (0.8, 100.0, 4.0));
        // the bar is there and the reading of it already has it moved
        let mut r = room();
        (r.dock, r.shift, r.tray) = (Some([1100.0, 10.0, 1650.0, 82.0]), 100.0, Some([2449.0, 40.0, 2652.0, 88.0]));
        let p = plan(Style::DockGlass, &own, &DARK, &r).pieces[TRAY].unwrap();
        assert_eq!((p[0], p[2]), (2440.0, 2647.0));
        // up, away from the edge, and with the height of what is on it
        assert!((p[1] + p[3] - 2.0 * 60.0).abs() < 0.01 && (p[3] - p[1] - c.height).abs() < 0.01, "{p:?}");
        // it never goes past the edge of the monitor, whatever is asked
        for lift in [-16.0, 16.0] {
            for h in [28.0, 46.0] {
                let own = Adjust { tray_lift: Some(lift), tray_height: Some(h), ..Default::default() };
                let c = corner(Style::DockGlass, &own, 48.0, 34.0, None);
                assert!(c.lift.abs() <= 7.0 && (48.0 + h) / 2.0 - c.lift <= 47.5, "{lift} {h} {c:?}");
            }
        }
        // a bar that fills the monitor has no piece there, and the corner goes all the way that was asked
        assert_eq!(corner(Style::Frosted, &Adjust { tray_gap: Some(40.0), ..Default::default() }, 48.0, 34.0, None).along, 40.0);
        assert_eq!(corner(Style::Frosted, &Adjust::default(), 48.0, 34.0, None).along, 0.0);
    }

    #[test]
    fn the_corner_is_as_big_as_the_bar_lets_it_be() {
        let big = Adjust { tray_scale: Some(2.0), ..Default::default() };
        // two lines fill the bar long before one does
        assert_eq!(corner(Style::DockGlass, &big, 48.0, 22.0, None).scale, 2.0);
        let c = corner(Style::DockGlass, &big, 48.0, 34.0, None);
        assert!(c.scale * 34.0 <= 48.01 && c.scale > 1.4 && c.lift == 0.0 && c.height <= 46.0, "{c:?}");
    }

    #[test]
    fn the_glass_of_the_corner_may_be_as_tall_as_the_dock() {
        let mut r = room();
        for dock in [[10.0, 82.0], [18.0, 82.0], [-20.0, 78.0]] {
            r.dock = Some([1100.0, dock[0], 1650.0, dock[1]]);
            let stands = r.stands();
            assert_eq!(stands, Some([88.0 - dock[1], dock[1] - dock[0]]));
            let at = |h: f32| {
                let own = Adjust { tray_height: Some(h), ..Default::default() };
                (plan(Style::DockGlass, &own, &DARK, &r).pieces[TRAY].unwrap(), corner(Style::DockGlass, &own, 48.0, 22.0, stands))
            };
            // all the way it is in line with it, above and below, and one line of things is nearly in its middle
            let (p, c) = at(AS_THE_DOCK);
            assert_eq!([p[1], p[3]], dock);
            assert!(c.lift > 8.0 && c.lift <= 15.0, "{c:?}");
            // two lines stay inside the bar
            let two = corner(Style::DockGlass, &Adjust { tray_height: Some(AS_THE_DOCK), ..Default::default() }, 48.0, 34.0, stands);
            assert_eq!(two.lift, 7.0);
            assert!(24.0 + two.lift - 17.0 >= two.foot + 2.0, "{two:?}");
            // on the way there it never jumps, nor leaves the monitor
            let mut was = at(20.0);
            for h in 21..=(dock[1] - dock[0]) as i32 {
                let now = at(h as f32);
                assert!((now.0[1] - was.0[1]).abs() <= 1.6 && (now.0[3] - was.0[3]).abs() <= 1.6 && (now.1.lift - was.1.lift).abs() <= 1.6 && now.0[3] <= 87.0, "{h} {now:?}");
                was = now;
            }
        }
        // over a dock that is far from the edge nothing is left hanging out of the glass
        for (deep, gap) in [(34.0, 20.0), (34.0, 60.0), (22.0, 60.0)] {
            let c = corner(Style::DockGlass, &Adjust { tray_height: Some(AS_THE_DOCK), ..Default::default() }, 48.0, deep, Some([gap, 60.0]));
            assert!(24.0 + c.lift - deep / 2.0 >= c.foot && c.height == 60.0 && c.foot >= 1.0, "{c:?}");
        }
        // where there is no dock beside it, the bar is still the limit
        assert_eq!(corner(Style::IslandsGlass, &Adjust { tray_height: Some(AS_THE_DOCK), ..Default::default() }, 48.0, 22.0, None).height, 46.0);
    }

    #[test]
    fn the_corner_may_have_a_glass_of_its_own() {
        let mut r = room();
        r.dock = Some([1100.0, 10.0, 1650.0, 82.0]);
        let of = |a: Adjust, r: &Room| plan(Style::DockGlass, &a, &DARK, r).glass.unwrap().tray;
        // without a choice it is made of what the rest is
        let bar = Adjust { blur: Some(2.0), refraction: Some(0.5), color: Some(Color::Plain([0.1, 0.1, 0.2])), opacity: Some(0.6), ..Default::default() };
        let t = of(bar, &r);
        assert_eq!((t.frost, t.refraction, t.shine, t.tint[3], t.alone), (2.0, 0.5, 1.0, 0.6, 0.0));
        let t = of(Adjust { tray_blur: Some(20.0), tray_shine: Some(0.0), tray_color: Some(Color::Plain([0.2, 0.1, 0.1])), tray_opacity: Some(0.9), ..bar }, &r);
        assert_eq!((t.frost, t.refraction, t.shine, t.tint, t.alone), (20.0, 0.5, 0.0, [0.2, 0.1, 0.1, 0.9], 1.0));
        assert_eq!(of(Adjust { tray_opacity: Some(0.9), ..Default::default() }, &r).tint[3], 0.0);
        // room past the last thing: what is on it moves in, and the glass still ends where it did
        let tail = Adjust { tray_tail: Some(20.0), ..Default::default() };
        let c = corner(Style::DockGlass, &tail, 48.0, 34.0, None);
        assert_eq!((c.along, c.gap), (20.0, 5.0));
        let end = plan(Style::DockGlass, &Adjust::default(), &DARK, &r).pieces[TRAY].unwrap()[2];
        r.shift = c.along;
        assert_eq!(plan(Style::DockGlass, &tail, &DARK, &r).pieces[TRAY].unwrap()[2], end);
        assert_eq!(Adjust { gap: Some(9.0), ..tail }.without_corner(), Adjust { gap: Some(9.0), ..Default::default() });
    }

    #[test]
    fn a_corner_with_no_glass_keeps_its_place() {
        let mut r = room();
        r.dock = Some([1100.0, 10.0, 1650.0, 82.0]);
        let own = Adjust { tray_glass: Some(false), ..Default::default() };
        let (with, without) = (plan(Style::DockGlass, &Adjust::default(), &DARK, &r), plan(Style::DockGlass, &own, &DARK, &r));
        assert!(without.hollow && !with.hollow);
        assert_eq!(with.pieces, without.pieces);
        // alone it is a piece; joined with the programs there is nothing to take away
        let mut r = room();
        r.programs[0][2] = 2480.0;
        assert!(!plan(Style::IslandsGlass, &own, &DARK, &r).hollow);
        assert_eq!(Adjust { tray_glass: Some(true), ..Default::default() }.sane(), Adjust::default());
    }

    #[test]
    fn without_the_parts_islands_are_one_block() {
        let r = Room { programs: vec![], tray: None, ..room() };
        assert_eq!(plan(Style::IslandsGlass, &Adjust::default(), &DARK, &r).pieces, plan(Style::FloatingGlass, &Adjust::default(), &DARK, &r).pieces);
    }

    #[test]
    fn the_color_comes_from_the_wallpaper_and_music_goes_first() {
        let (red, sea) = (([0.4, 0.1, 0.1], [0.3, 0.1, 0.2]), ([0.0, 0.2, 0.3], [0.0, 0.3, 0.3]));
        let around = Around { paper: Some(red), song: Some(sea), ..DARK };
        let of = |s, a: Adjust, around: &Around| {
            let l = plan(s, &a, around, &room()).levels;
            ((l.from, l.to), l.tint)
        };
        let music = Adjust { music: Some(true), ..Default::default() };
        assert_eq!(of(Style::Color, Adjust::default(), &around), (red, 0.9));
        assert_eq!(of(Style::Color, music, &around), (sea, 0.9));
        assert_eq!(of(Style::Color, music, &Around { song: None, ..around }), (red, 0.9));
        // the others only when they are asked to
        assert_eq!(of(Style::Frosted, Adjust::default(), &around).1, 0.0);
        assert_eq!(of(Style::Frosted, Adjust { color: Some(Color::Wallpaper), ..Default::default() }, &around), (red, 0.45));
        assert_eq!(of(Style::Frosted, music, &Around { song: None, ..around }).1, 0.0);
        assert_eq!("wallpaper".parse::<Color>().unwrap().to_string(), "wallpaper");
    }

    #[test]
    fn an_upright_bar_works_the_same() {
        let r = Room { bar: [40.0, 0.0, 120.0, 1920.0], side: Side::Right, programs: vec![[40.0, 700.0, 120.0, 1100.0]], tray: Some([40.0, 1800.0, 120.0, 1920.0]), dock: None, shift: 0.0, deep: 34.0 };
        let p = plan(Style::IslandsGlass, &Adjust::default(), &DARK, &r);
        assert_eq!(p.pieces[PROGRAMS], Some([43.0, 691.0, 117.0, 1109.0]));
        assert_eq!(p.pieces[TRAY], Some([43.0, 1791.0, 117.0, 1915.0]));
        let p = plan(Style::Frosted, &Adjust::default(), &DARK, &r);
        assert_eq!(p.pieces[PROGRAMS], Some([40.0, -3.0, 123.0, 1923.0]));
    }

    #[test]
    fn text_is_readable_on_any_color() {
        for i in 0..512u32 {
            let c = [i & 7, i >> 3 & 7, i >> 6].map(|v| v as f32 / 7.0);
            assert!(contrast(readable(c, false), [1.0; 3]) >= 4.9, "{c:?}");
            assert!(contrast(readable(c, true), [0.1; 3]) >= 4.9, "{c:?}");
        }
    }

    #[test]
    fn absurd_numbers_become_something_that_works() {
        let a = Adjust { opacity: Some(f32::NAN), blur: Some(1e9), corners: Some(-4.0), height: Some(1.0), gap: Some(f32::INFINITY), ..Default::default() }.sane();
        assert_eq!((a.opacity, a.blur, a.corners, a.height, a.gap), (None, Some(30.0), Some(0.0), Some(34.0), None));
        for s in Style::ALL {
            let p = plan(s, &a, &DARK, &room());
            assert!(p.pieces.iter().flatten().all(|r| r[2] > r[0] && r[3] > r[1]));
        }
    }
}
