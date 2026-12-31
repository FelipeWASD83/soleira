//! A player that makes no sound, only tells Windows what it would be playing: `play <seconds of each> <song>...`, where a
//! song is a color for its cover (#rrggbb), `none` for one without a cover, or `stop`.
use soleira_glass::gpu::fail;
use std::time::Duration;
use windows::Media::Playback::MediaPlayer;
use windows::Media::{MediaPlaybackStatus, MediaPlaybackType};
use windows::Storage::Streams::*;
use windows::Win32::System::WinRT::*;
use windows::core::*;

fn cover(c: [u8; 3]) -> Result<RandomAccessStreamReference> {
    // a square of the color in a gray room: its mean is not the answer
    let img = image::RgbImage::from_fn(300, 300, |x, y| if (90..210).contains(&x) && (60..200).contains(&y) { image::Rgb(c) } else { image::Rgb([(90 + x / 6) as u8; 3]) });
    let mut png = std::io::Cursor::new(vec![]);
    img.write_to(&mut png, image::ImageFormat::Png).map_err(|_| fail("no picture"))?;
    let s = InMemoryRandomAccessStream::new()?;
    let w = DataWriter::CreateDataWriter(&s)?;
    w.WriteBytes(png.get_ref())?;
    w.StoreAsync()?.join()?;
    w.DetachStream()?;
    s.Seek(0)?;
    RandomAccessStreamReference::CreateFromStream(&s)
}

pub fn run(args: &[String]) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
    let each: f32 = args.first().and_then(|a| a.parse().ok()).unwrap_or(2.0);
    let player = MediaPlayer::new()?;
    player.CommandManager()?.SetIsEnabled(false)?;
    let c = player.SystemMediaTransportControls()?;
    c.SetIsEnabled(true)?;
    c.SetIsPlayEnabled(true)?;
    c.SetIsPauseEnabled(true)?;
    for (i, song) in args.iter().skip(1).enumerate() {
        if song == "stop" {
            c.SetPlaybackStatus(MediaPlaybackStatus::Stopped)?;
        } else {
            let d = c.DisplayUpdater()?;
            d.ClearAll()?;
            d.SetType(MediaPlaybackType::Music)?;
            d.MusicProperties()?.SetTitle(&HSTRING::from(format!("song {i}")))?;
            if let Some(n) = song.strip_prefix('#').and_then(|h| u32::from_str_radix(h, 16).ok()) {
                d.SetThumbnail(&cover([(n >> 16) as u8, (n >> 8) as u8, n as u8])?)?;
            }
            d.Update()?;
            c.SetPlaybackStatus(MediaPlaybackStatus::Playing)?;
        }
        std::thread::sleep(Duration::from_secs_f32(each));
    }
    Ok(())
}
