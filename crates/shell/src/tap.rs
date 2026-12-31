//! The talk with the piece in `tap/`, the only one that enters the Explorer. The page is the same as in `tap/order.h`.
//!
//! The piece belongs to the process that asked: when it ends, in any way, the backgrounds go back by themselves.
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Threading::*;
use windows::core::*;

const ME: GUID = GUID::from_u128(0x6d7e2b54_0c3a_4b0e_9c41_5a1e5f0b7a21);
/// ERROR_NOT_FOUND
const NOT_FOUND: HRESULT = HRESULT(0x80070490u32 as i32);
const MAGIC: u32 = 0x4C4F5331;
/// the backgrounds are transparent
pub const BARE: u32 = 1;
/// look for backgrounds again: a monitor came, the bar was made again
pub const SCAN: u32 = 2;
/// of the piece this program talks to
const VERSION: u32 = 3;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Page {
    magic: u32,
    owner: u32,
    pub wish: u32,
    pub turn: u32,
    /// version of the piece, 0 while it is not there
    pub alive: u32,
    /// the last turn it finished
    pub answered: u32,
    /// backgrounds it knows, and how many of them are transparent now
    pub found: u32,
    pub bare: u32,
    /// errors it swallowed
    pub failed: u32,
}

type Enter = unsafe extern "system" fn(PCWSTR, u32, PCWSTR, PCWSTR, GUID, PCWSTR) -> HRESULT;

/// The page and its two bells. One for each process, for as long as it lives.
#[derive(Clone, Copy)]
pub struct Tap {
    page: *mut Page,
    turn: HANDLE,
    done: HANDLE,
}
// numbers and shared memory: every field is read and written whole
unsafe impl Send for Tap {}
unsafe impl Sync for Tap {}

impl Tap {
    pub fn new() -> Result<Tap> {
        unsafe {
            let map = CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, size_of::<Page>() as u32, w!("Local\\Soleira.Tap.Page"))?;
            let page = MapViewOfFile(map, FILE_MAP_WRITE | FILE_MAP_READ, 0, 0, size_of::<Page>()).Value as *mut Page;
            if page.is_null() {
                return Err(Error::from_thread());
            }
            Ok(Tap { page, turn: CreateEventW(None, false, false, w!("Local\\Soleira.Tap.Turn"))?, done: CreateEventW(None, false, false, w!("Local\\Soleira.Tap.Done"))? })
        }
    }

    /// Puts the piece inside a process, already asking for transparent backgrounds. It waits for that process, which may
    /// be frozen: never on the thread of a window.
    pub fn enter(&self, pid: u32, dll: &str) -> Result<()> {
        unsafe {
            self.page.write_volatile(Page { magic: MAGIC, owner: GetCurrentProcessId(), wish: BARE | SCAN, turn: 1, ..Default::default() });
            // it stays there after its program ends: one that is already inside is called, and nobody enters twice
            if let Ok(knock) = OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(format!("Local\\Soleira.Tap.Knock.{VERSION}.{pid}"))) {
                let rang = SetEvent(knock);
                let _ = CloseHandle(knock);
                return rang;
            }
            let xaml = LoadLibraryExW(w!("Windows.UI.Xaml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
            let enter: Enter = std::mem::transmute(GetProcAddress(xaml, s!("InitializeXamlDiagnosticsEx")).ok_or_else(|| Error::new(E_FAIL, "no door"))?);
            // each tool of this kind has its own connection, and the first ones may be taken
            let mut last = HRESULT(0);
            for i in 1..64 {
                let (name, file) = (HSTRING::from(format!("VisualDiagConnection{i}")), HSTRING::from(dll));
                last = enter(PCWSTR(name.as_ptr()), pid, PCWSTR::null(), PCWSTR(file.as_ptr()), ME, PCWSTR::null());
                if last != NOT_FOUND {
                    break;
                }
            }
            last.ok()
        }
    }

    pub fn ask(&self, wish: u32) -> u32 {
        unsafe {
            let t = self.look().turn.wrapping_add(1);
            (&raw mut (*self.page).wish).write_volatile(wish);
            (&raw mut (*self.page).turn).write_volatile(t);
            let _ = SetEvent(self.turn);
            t
        }
    }

    /// For who ended a stuck program: the backgrounds go back now. The piece would do it by itself, but only when Windows is
    /// done with the dead one, and with a busy card that takes many seconds. This one has to be made while that program lives:
    /// the name of the page goes with the last who has it, and a new page is one that the piece does not read.
    pub fn rescue(&self) -> Option<Page> {
        let there = self.look().magic == MAGIC && self.look().alive != 0;
        there.then(|| self.answer(self.ask(0), Duration::from_millis(1500))).flatten()
    }

    /// Waits until a turn is done. The first one, the one of [`Tap::enter`], is 1.
    pub fn answer(&self, turn: u32, most: Duration) -> Option<Page> {
        let from = Instant::now();
        loop {
            let p = self.look();
            if p.answered == turn {
                return Some(p);
            }
            let left = most.checked_sub(from.elapsed())?;
            unsafe { WaitForSingleObject(self.done, left.as_millis().min(100) as u32) };
        }
    }

    pub fn look(&self) -> Page {
        unsafe { self.page.read_volatile() }
    }
}
