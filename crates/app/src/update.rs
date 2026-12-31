//! New versions, from the releases of the repository on GitHub. The update is assisted, as in the other programs of Desktop
//! Glow: the package is downloaded, its SHA-256 checked, and it waits in the Downloads folder; the installer inside of it
//! does the rest. A program without a signature that replaces an exe by itself is stopped by antivirus software.
//!
//! It asks GitHub when the person says so, or once a day when the window opens. Nothing about this computer goes along.
use crate::words::Lang;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use windows::core::{HSTRING, w};
use windows::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, ShellExecuteW, KF_FLAG_DEFAULT};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const REPOSITORY: &str = "FelipeWASD83/soleira";
const MOST: u64 = 100 * 1024 * 1024;
const DAY: i64 = 86_400;
/// What the package has to carry.
const INSIDE: [&str; 3] = ["Soleira.exe", "soleira_tap.dll", "install.ps1"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    /// one line for each thing that is new
    pub news: Vec<String>,
    name: String,
    url: String,
    sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    Offline,
    /// GitHub answers only so many questions an hour to each address
    Busy,
    /// there is a release, and nothing in it for this
    NoPackage,
    /// what came is not what was published
    BadPackage,
    Disk,
    Cancelled,
    Other(u16),
}

impl Trouble {
    pub fn text(&self, lang: Lang) -> String {
        let t = |pt: &str, en: &str| if lang == Lang::Pt { pt } else { en }.to_string();
        match self {
            Trouble::Offline => t("Sem internet agora", "No internet now"),
            Trouble::Busy => t("O GitHub pediu para tentar mais tarde", "GitHub asked to try again later"),
            Trouble::NoPackage => t("A versão nova ainda está sem o pacote", "The new version has no package yet"),
            Trouble::BadPackage => t("O pacote veio diferente do publicado, e joguei fora", "The package was not the published one, and is gone"),
            Trouble::Disk => t("Não consegui gravar na pasta Downloads", "The Downloads folder could not be written to"),
            Trouble::Cancelled => t("Parado", "Stopped"),
            Trouble::Other(n) => format!("GitHub: {n}"),
        }
    }
}

/// What is known about new versions, for the window.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Now {
    #[default]
    Quiet,
    Looking,
    Latest,
    There(Release),
    Coming(Release, f32),
    Here(PathBuf),
    Trouble(Trouble),
}

/// By itself, once a day at most. The file remembers when.
pub fn look_quietly() -> Option<Release> {
    look_by_itself(&crate::config::Config::folder().join("update.json"), clock(), look).ok().flatten()
}

fn parse(v: &str) -> Option<[u32; 3]> {
    let mut parts = v.trim().trim_start_matches(['v', 'V']).split('.').map(|p| p.parse::<u32>());
    let out = [parts.next()?.ok()?, parts.next()?.ok()?, parts.next().unwrap_or(Ok(0)).ok()?];
    parts.next().is_none().then_some(out)
}

/// The things that are new, out of the notes of a release: its list, without the marks of the writing.
fn news_of(notes: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut inside = false;
    for line in notes.lines() {
        let clean = |s: &str| s.replace("**", "").replace('`', "").split_whitespace().collect::<Vec<_>>().join(" ");
        if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            out.push(clean(item));
            inside = true;
        } else if inside && line.starts_with([' ', '\t']) && !line.trim().is_empty() {
            // an item that goes on in the next line
            if let Some(last) = out.last_mut() {
                last.push(' ');
                last.push_str(&clean(line));
            }
        } else {
            inside = false;
        }
    }
    for n in &mut out {
        if let Some((i, _)) = n.char_indices().nth(240) {
            n.truncate(i);
        }
    }
    out.truncate(12);
    out
}

fn clock() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Once a day at most, and an hour after a look that did not get an answer. The file remembers when.
fn look_by_itself(file: &Path, now: i64, look: impl FnOnce() -> Result<Option<Release>, Trouble>) -> Result<Option<Release>, Trouble> {
    let last = std::fs::read(file).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v["looked"].as_i64()).unwrap_or(0);
    // a clock that was wrong does not stop it for years
    if (0..DAY).contains(&(now - last)) {
        return Ok(None);
    }
    let found = look();
    let when = if found.is_ok() { now } else { now - DAY + 3600 };
    let _ = write_whole(file, format!("{{\"looked\":{when}}}").as_bytes());
    found
}

/// Next to its place first, and only then in it: half a file never looks like a whole one.
fn write_whole(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let new = file.with_extension("part");
    std::fs::write(&new, bytes).and_then(|_| std::fs::rename(&new, file)).inspect_err(|_| {
        let _ = std::fs::remove_file(&new);
    })
}

/// One client for the whole program. SChannel does the TLS, with the certificates Windows trusts.
fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
        ureq::Agent::config_builder()
            .tls_config(tls)
            .http_status_as_error(false)
            // the servers of the tests are on this same computer
            .https_only(!cfg!(test))
            .proxy(ureq::Proxy::try_from_env())
            .user_agent(concat!("Soleira/", env!("CARGO_PKG_VERSION")))
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_recv_response(Some(Duration::from_secs(20)))
            // a network that left without a word, in the middle
            .timeout_per_read(Some(Duration::from_secs(20)))
            .build()
            .into()
    })
}

fn get(url: &str) -> Result<ureq::Body, Trouble> {
    let answer = agent().get(url).header("Accept", "application/vnd.github+json, application/octet-stream").call().map_err(|e| {
        crate::log(&format!("update: {e}"));
        Trouble::Offline
    })?;
    match answer.status().as_u16() {
        200 => Ok(answer.into_body()),
        403 | 429 => Err(Trouble::Busy),
        n => Err(Trouble::Other(n)),
    }
}

/// The newest version, when it is newer than this one.
pub fn look() -> Result<Option<Release>, Trouble> {
    look_at(&format!("https://api.github.com/repos/{REPOSITORY}/releases/latest"), env!("CARGO_PKG_VERSION"))
}

fn look_at(url: &str, current: &str) -> Result<Option<Release>, Trouble> {
    let mut body = match get(url) {
        // no release yet
        Err(Trouble::Other(404)) => return Ok(None),
        other => other?,
    };
    let v: Value = body.read_json().map_err(|_| Trouble::BadPackage)?;
    let tag = v["tag_name"].as_str().unwrap_or("");
    let Some(new) = parse(tag).filter(|new| parse(current).is_none_or(|now| *new > now)) else { return Ok(None) };
    let version = new.map(|n| n.to_string()).join(".");
    let name = format!("Soleira-{version}-win-x64.zip");
    let asset = v["assets"].as_array().into_iter().flatten().find(|a| a["name"] == name.as_str()).ok_or(Trouble::NoPackage)?;
    let url = asset["browser_download_url"].as_str().ok_or(Trouble::NoPackage)?.to_string();
    let sha256 = asset["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).ok_or(Trouble::NoPackage)?.to_lowercase();
    Ok(Some(Release { version, news: news_of(v["body"].as_str().unwrap_or("")), name, url, sha256 }))
}

/// Downloads and checks. What comes back is the package, in the Downloads folder.
pub fn download(release: &Release, on: &dyn Fn(f32), cancel: &AtomicBool) -> Result<PathBuf, Trouble> {
    let dir = unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).map_err(|_| Trouble::Disk)?;
        let dir = PathBuf::from(String::from_utf16_lossy(p.as_wide()));
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
        dir
    };
    download_to(release, &dir, on, cancel)
}

fn download_to(release: &Release, dir: &Path, on: &dyn Fn(f32), cancel: &AtomicBool) -> Result<PathBuf, Trouble> {
    let body = get(&release.url)?;
    let size = body.content_length().unwrap_or(0);
    let mut from = body.into_with_config().limit(MOST).reader();
    let (mut bytes, mut piece) = (Vec::with_capacity(size.min(MOST) as usize), vec![0u8; 128 * 1024]);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Trouble::Cancelled);
        }
        match from.read(&mut piece) {
            Ok(0) => break,
            Ok(n) => bytes.extend_from_slice(&piece[..n]),
            Err(_) => return Err(Trouble::Offline),
        }
        if size > 0 {
            on(bytes.len() as f32 / size as f32);
        }
    }
    let sha: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if sha != release.sha256 || !carries(&bytes) {
        return Err(Trouble::BadPackage);
    }
    let file = dir.join(&release.name);
    write_whole(&file, &bytes).map_err(|_| Trouble::Disk)?;
    Ok(file)
}

fn carries(package: &[u8]) -> bool {
    let Ok(z) = zip::ZipArchive::new(std::io::Cursor::new(package)) else { return false };
    let names: Vec<String> = z.file_names().flatten().map(|n| n.into_owned()).collect();
    INSIDE.iter().all(|need| names.iter().any(|n| n.eq_ignore_ascii_case(need)))
}

/// Opens the folder with the package selected.
pub fn show(package: &Path) {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let item = ILCreateFromPathW(&HSTRING::from(package));
        if !item.is_null() {
            let _ = SHOpenFolderAndSelectItems(item, None, 0);
            ILFree(Some(item));
        }
    }
}

/// The project, in the browser of the person.
pub fn page() {
    std::thread::spawn(|| unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        ShellExecuteW(None, w!("open"), &HSTRING::from(format!("https://github.com/{REPOSITORY}")), None, None, SW_SHOWNORMAL)
            .0 as usize
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("soleira-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Answers each path with a status and a body, for as long as the test lives.
    fn server(pages: Vec<(&'static str, u16, Vec<u8>)>) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let mut asked = [0u8; 4096];
                let n = s.read(&mut asked).unwrap_or(0);
                let path = String::from_utf8_lossy(&asked[..n]).split(' ').nth(1).unwrap_or("").to_string();
                let (_, code, body) = pages.iter().find(|p| p.0 == path).cloned().unwrap_or(("", 404, vec![]));
                let _ = write!(s, "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = s.write_all(&body);
            }
        });
        at
    }

    fn package(names: &[&str]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for n in names {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"x").unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    fn sha(b: &[u8]) -> String {
        Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(parse("v1.10.0") > parse("1.9.9"));
        assert_eq!((parse("2.0"), parse("beta"), parse("1.2.3.4")), (Some([2, 0, 0]), None, None));
    }

    #[test]
    fn the_news_are_the_list_of_the_notes() {
        let notes = "## 9.1.0 (01/02/2030)\r\n\r\n**Novo**\r\n\r\n- Uma **janela** de `opções`,\r\n  em vidro.\r\n- Outra coisa.\r\n\r\nFim, sem lista.\r\n";
        assert_eq!(news_of(notes), ["Uma janela de opções, em vidro.", "Outra coisa."]);
        assert!(news_of("nada").is_empty());
        assert_eq!(news_of(&format!("- {}", "é".repeat(500)))[0].chars().count(), 240);
    }

    #[test]
    fn finds_checks_and_keeps_the_package() {
        let zip = package(&["Soleira.exe", "soleira_tap.dll", "install.ps1", "LICENSE"]);
        let files = server(vec![("/z", 200, zip.clone())]);
        let page = |digest: &str| format!(r#"{{"tag_name":"v9.1.0","body":"- Novo","assets":[{{"name":"Soleira-9.1.0-win-x64.zip","browser_download_url":"{files}/z","digest":"sha256:{digest}"}}]}}"#).into_bytes();
        let api = server(vec![("/good", 200, page(&sha(&zip))), ("/bad", 200, page(&sha(b"other"))), ("/busy", 403, vec![]), ("/odd", 200, b"<html>".to_vec()), ("/empty", 200, br#"{"tag_name":"v9.1.0","assets":[]}"#.to_vec())]);
        let dir = temp("update");
        let r = look_at(&format!("{api}/good"), "1.0.0").unwrap().unwrap();
        assert_eq!((r.version.as_str(), r.news.as_slice()), ("9.1.0", ["Novo".to_string()].as_slice()));
        let went = std::cell::Cell::new(0.0);
        let file = download_to(&r, &dir, &|p| went.set(p), &AtomicBool::new(false)).unwrap();
        assert_eq!((std::fs::read(&file).unwrap(), went.get()), (zip, 1.0));
        std::fs::remove_file(&file).unwrap();
        let stopped = AtomicBool::new(false);
        stopped.store(true, Ordering::Relaxed);
        assert_eq!(download_to(&r, &dir, &|_| {}, &stopped), Err(Trouble::Cancelled));

        let r = look_at(&format!("{api}/bad"), "1.0.0").unwrap().unwrap();
        assert_eq!(download_to(&r, &dir, &|_| {}, &AtomicBool::new(false)), Err(Trouble::BadPackage));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "a wrong package is not left behind");
        assert_eq!(look_at(&format!("{api}/good"), "9.1.0"), Ok(None));
        assert_eq!(look_at(&format!("{api}/none"), "1.0.0"), Ok(None));
        assert_eq!(look_at(&format!("{api}/busy"), "1.0.0"), Err(Trouble::Busy));
        assert_eq!(look_at(&format!("{api}/odd"), "1.0.0"), Err(Trouble::BadPackage));
        assert_eq!(look_at(&format!("{api}/empty"), "1.0.0"), Err(Trouble::NoPackage));
        assert_eq!(look_at("http://127.0.0.1:9/x", "1.0.0"), Err(Trouble::Offline));
        assert!(!carries(&package(&["Soleira.exe", "install.ps1"])) && !carries(b"not a zip"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn once_a_day() {
        let dir = temp("day");
        let (file, now) = (dir.join("update.json"), 1_900_000_000);
        let looks = |at: i64, answer: Result<Option<Release>, Trouble>| {
            let went = std::cell::Cell::new(false);
            let _ = look_by_itself(&file, at, || {
                went.set(true);
                answer
            });
            went.get()
        };
        assert!(looks(now, Ok(None)) && !looks(now + 1000, Ok(None)) && looks(now + DAY, Ok(None)));
        assert!(looks(now - DAY, Ok(None)), "a clock that was wrong does not stop it for years");
        // no internet does not spend the day, and does not ask at each opening either
        assert!(looks(now, Err(Trouble::Offline)) && !looks(now + 60, Ok(None)) && looks(now + 3601, Ok(None)) && !looks(now + 3700, Ok(None)));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// By hand, with the internet: `cargo test -p soleira -- --ignored github`. A file of a real release goes in SOLEIRA_TRY_URL.
    #[test]
    #[ignore]
    fn github_answers() {
        println!("{:?}", look().map(|r| r.map(|r| (r.version, r.news))));
        if let Ok(url) = std::env::var("SOLEIRA_TRY_URL") {
            let mut b = get(&url).unwrap();
            println!("{:?} bytes said, {} came", b.content_length(), b.with_config().limit(MOST).read_to_vec().unwrap().len());
        }
    }
}
