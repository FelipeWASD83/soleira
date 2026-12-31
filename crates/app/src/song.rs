//! The colors of the cover of what is playing, from what Windows knows about media. It is told, it does not ask. The cover
//! lives in memory for as long as it takes to find two colors in it, and goes nowhere.
use crate::ears::{Event, Mouth};
use crate::log;
use crate::palette::Palette;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::*;
use windows::Storage::Streams::*;
use windows::Win32::System::Com::*;
use windows::core::Result;

type Manager = GlobalSystemMediaTransportControlsSessionManager;
type Session = GlobalSystemMediaTransportControlsSession;

/// A cover is a small picture; more than this is something else.
const MOST: u32 = 16 << 20;
/// Going from one song to the next, programs change the name, the cover and the state one by one.
const QUIET: Duration = Duration::from_millis(250);
const LONGEST: Duration = Duration::from_millis(1500);
/// Between two songs there is a moment with none, or with one that has no cover yet.
const DOUBT: Duration = Duration::from_millis(1600);

/// Listens until it is dropped.
pub struct Song {
    poke: Sender<bool>,
}
impl Song {
    pub fn new(mouth: Mouth) -> Song {
        let (poke, heard) = channel();
        let again = poke.clone();
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            if let Err(e) = listen(&mouth, &again, &heard) {
                log(&format!("no media: {e}"));
                mouth.say(Event::Song(None));
            }
            unsafe { CoUninitialize() };
        });
        Song { poke }
    }
}
impl Drop for Song {
    fn drop(&mut self) {
        let _ = self.poke.send(false);
    }
}

/// What was asked of one session, to be taken back when it goes.
struct Told(Session, [i64; 2]);
impl Drop for Told {
    fn drop(&mut self) {
        let _ = self.0.RemoveMediaPropertiesChanged(self.1[0]);
        let _ = self.0.RemovePlaybackInfoChanged(self.1[1]);
    }
}
fn follow(s: Session, poke: &Sender<bool>) -> Result<Told> {
    let (a, b) = (poke.clone(), poke.clone());
    let one = s.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
        let _ = a.send(true);
        Ok(())
    }))?;
    let two = s.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
        let _ = b.send(true);
        Ok(())
    }))?;
    Ok(Told(s, [one, two]))
}

fn listen(mouth: &Mouth, poke: &Sender<bool>, heard: &Receiver<bool>) -> Result<()> {
    let all = Manager::RequestAsync()?.join()?;
    let (a, b) = (poke.clone(), poke.clone());
    let one = all.SessionsChanged(&TypedEventHandler::new(move |_, _| {
        let _ = a.send(true);
        Ok(())
    }))?;
    let two = all.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
        let _ = b.send(true);
        Ok(())
    }))?;
    let mut now: Option<Palette> = None;
    let mut doubt: Option<Instant> = None;
    let mut said = false;
    'life: loop {
        // the state is read after this, so what changed while nobody listened is seen too
        let _told: Vec<Told> = all.GetSessions().map(|l| l.into_iter().filter_map(|s| follow(s, poke).ok()).collect()).unwrap_or_default();
        let found = cover(&all);
        match found {
            Some(p) => {
                doubt = None;
                if !said || now.is_none_or(|n| n.differs(&p)) {
                    (now, said) = (Some(p), true);
                    mouth.say(Event::Song(now));
                }
            }
            None if now.is_some() => {
                let since = *doubt.get_or_insert_with(Instant::now);
                if since.elapsed() >= DOUBT {
                    (now, doubt) = (None, None);
                    mouth.say(Event::Song(None));
                }
            }
            None => {}
        }
        let first = match doubt {
            Some(t) => heard.recv_timeout((t + DOUBT).saturating_duration_since(Instant::now())),
            None => heard.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match first {
            Ok(true) => {}
            Err(RecvTimeoutError::Timeout) => continue,
            _ => break,
        }
        let start = Instant::now();
        loop {
            match heard.recv_timeout(QUIET) {
                Ok(true) if start.elapsed() < LONGEST => {}
                Ok(false) | Err(RecvTimeoutError::Disconnected) => break 'life,
                _ => break,
            }
        }
    }
    let _ = all.RemoveSessionsChanged(one);
    let _ = all.RemoveCurrentSessionChanged(two);
    Ok(())
}

/// Of the one in front if it plays, else of any that plays. What has no cover does not count, and that leaves out the
/// wallpapers that are videos.
fn cover(all: &Manager) -> Option<Palette> {
    let plays = |s: &Session| s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|p| p == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
    let others = all.GetSessions().map(|l| l.into_iter().collect::<Vec<_>>()).unwrap_or_default();
    all.GetCurrentSession().ok().into_iter().chain(others).filter(plays).find_map(|s| {
        let bytes = read(&s).ok()?;
        Palette::of(&soleira_shell::paper::picture(&bytes).ok()?)
    })
}
fn read(s: &Session) -> Result<Vec<u8>> {
    let from = s.TryGetMediaPropertiesAsync()?.join()?.Thumbnail()?.OpenReadAsync()?.join()?;
    let size = from.Size()?.min(MOST as u64 + 1) as u32;
    if size == 0 || size > MOST {
        return Err(soleira_glass::gpu::fail("not a cover"));
    }
    let r = DataReader::CreateDataReader(&from)?;
    let n = r.LoadAsync(size)?.join()?;
    let mut out = vec![0u8; n as usize];
    r.ReadBytes(&mut out)?;
    Ok(out)
}
