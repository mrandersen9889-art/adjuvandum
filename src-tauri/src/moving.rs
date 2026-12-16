//! Moving a household to a new device (author, 2026-12-10: "the new device's sign-in screen has an 'Upload Data
//! from Old Device' option, by Bluetooth, Wi-Fi or USB stick; the transfer options sit in the old device's
//! Settings").
//!
//! ```text
//!  new computer: sign-in › Upload Data from Old Device › Wi-Fi or Bluetooth
//!      shows a 6-digit code, and waits (three minutes at most; nothing listens after that)
//!  old computer: Settings › Move to a new device › Wi-Fi or Bluetooth, types that code
//!      makes the household's backup file (encrypted, exactly as a backup to a stick) and looks for the new computer
//!  they meet ─► the new computer says its code ─► the old one sends the file only if the code matches
//!      ─► the new computer checks its length and SHA-256 and says OK
//!  new computer: the household's PIN from the old device (or its recovery key) opens it, as a restore does
//!  old computer: "Keep a copy" (the default), or remove the household from this computer (its PIN again)
//! ```
//!
//! What crosses the air is the backup file: the database exactly as SQLCipher wrote it, and keys.json's two sealed
//! copies of its key. Without the PIN or the recovery key nobody who catches it can open it. The code only makes
//! sure the file goes to the computer in front of the household, not to another one nearby.
//! By USB stick it is the same file, saved and opened by hand.

use crate::community::bluetooth;
use crate::community::nearby::{self, Link};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// A port of its own, beside the nearby exchange's, so neither mistakes the other's notes.
pub const PORT: u16 = nearby::PORT + 1;
pub const OPEN_FOR: Duration = Duration::from_secs(180);
const BEACON_EVERY: Duration = Duration::from_millis(1000);
const HELLO: &str = "ADJN-MOVE 1 RECEIVE";
const FILE: &str = "ADJN-MOVE 1 FILE";
/// A household with many photos is large; nothing near this is real.
const MAX_LEN: u64 = 8 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Way {
    Wifi,
    Bluetooth,
}

/// What the screen shows while the window is open.
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// "waiting", "moving", "done", "failed" or "stopped".
    pub phase: String,
    pub text: String,
    pub bytes: u64,
    pub total: u64,
    /// The new computer: where the received file is, once checked.
    pub file: Option<String>,
}

pub type Shared = Arc<Mutex<Progress>>;

fn say(p: &Shared, notify: &dyn Fn(&Progress), phase: &str, text: impl Into<String>) {
    let snap = {
        let mut g = p.lock().unwrap_or_else(|e| e.into_inner());
        g.phase = phase.into();
        g.text = text.into();
        g.clone()
    };
    notify(&snap);
}

pub struct Handle {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Handle {
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
    pub fn running(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }
}

/// Six digits, read aloud or typed: from the operating system's random source.
pub fn new_code() -> String {
    let mut b = [0u8; 4];
    getrandom::getrandom(&mut b).expect("random");
    format!("{:06}", u32::from_le_bytes(b) % 1_000_000)
}

fn clean_code(c: &str) -> String {
    c.chars().filter(|c| c.is_ascii_digit()).collect()
}

fn read_line(r: &mut dyn Read) -> std::io::Result<String> {
    let mut out = Vec::new();
    let mut b = [0u8; 1];
    while out.len() < 200 {
        if r.read(&mut b)? == 0 {
            break;
        }
        if b[0] == b'\n' {
            return Ok(String::from_utf8_lossy(&out).into_owned());
        }
        out.push(b[0]);
    }
    Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "not an Adjuvandum move"))
}

#[derive(Serialize, Deserialize)]
struct Beacon {
    adjn: u32,
    mv: u32,
    port: u16,
}

// ------------------------------------------------------------------------ the new computer: receiving

/// One connection on the new computer: say the code, take the file, check it. Ok(true) when it is here.
fn take(link: &mut dyn Link, code: &str, into: &Path, p: &Shared, notify: &dyn Fn(&Progress), stop: &AtomicBool) -> Result<bool, String> {
    link.prepare();
    link.write_all(format!("{HELLO} {code}\n").as_bytes()).map_err(|e| e.to_string())?;
    link.flush().map_err(|e| e.to_string())?;
    let head = match read_line(link) {
        Ok(h) => h,
        // Not the old computer (it did not answer, or the code was not its own): keep waiting.
        Err(_) => return Ok(false),
    };
    let rest = head.strip_prefix(FILE).map(str::trim).unwrap_or("");
    let mut parts = rest.split_whitespace();
    let (Some(len), Some(sha)) = (parts.next().and_then(|l| l.parse::<u64>().ok()), parts.next()) else { return Ok(false) };
    if len == 0 || len > MAX_LEN {
        return Err("The other computer offered a file of an impossible size.".into());
    }
    {
        let mut g = p.lock().unwrap_or_else(|e| e.into_inner());
        g.total = len;
        g.bytes = 0;
    }
    say(p, notify, "moving", format!("Receiving the household over {} ...", link.kind()));
    let tmp = into.with_extension("part");
    let mut f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut got = 0u64;
    let mut buf = vec![0u8; 64 * 1024];
    let mut last_said = Instant::now();
    while got < len {
        if stop.load(Ordering::SeqCst) {
            let _ = std::fs::remove_file(&tmp);
            return Err(String::new());
        }
        let want = ((len - got) as usize).min(buf.len());
        let n = link.read(&mut buf[..want]).map_err(|e| format!("The connection ended part way: {e}. Try again."))?;
        if n == 0 {
            let _ = std::fs::remove_file(&tmp);
            return Err("The connection ended part way. Try again.".into());
        }
        f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        h.update(&buf[..n]);
        got += n as u64;
        if last_said.elapsed() > Duration::from_millis(500) {
            last_said = Instant::now();
            let snap = {
                let mut g = p.lock().unwrap_or_else(|e| e.into_inner());
                g.bytes = got;
                g.clone()
            };
            notify(&snap);
        }
    }
    f.sync_all().map_err(|e| e.to_string())?;
    drop(f);
    let ok = h.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>() == sha;
    let _ = link.write_all(if ok { b"OK\n" } else { b"BAD\n" });
    let _ = link.flush();
    if !ok {
        let _ = std::fs::remove_file(&tmp);
        return Err("The file arrived damaged (it did not match its check). Try again.".into());
    }
    std::fs::rename(&tmp, into).map_err(|e| e.to_string())?;
    {
        let mut g = p.lock().unwrap_or_else(|e| e.into_inner());
        g.bytes = got;
        g.file = Some(into.display().to_string());
    }
    say(p, notify, "done", "The household's file is here, still encrypted. Open it with its PIN from the old device.");
    Ok(true)
}

/// The new computer waits for the old one, by Wi-Fi or Bluetooth, until the file is here, `stop`, or three minutes.
pub fn receive(way: Way, code: String, into: PathBuf, p: Shared, notify: Arc<dyn Fn(&Progress) + Send + Sync>, group: Ipv4Addr, port: u16, open_for: Duration) -> Result<Handle, String> {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    *p.lock().unwrap_or_else(|e| e.into_inner()) = Progress::default();
    let thread = match way {
        Way::Wifi => {
            let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).map_err(|e| format!("Could not open the network: {e}"))?;
            listener.set_nonblocking(true).map_err(|e| e.to_string())?;
            let tcp = listener.local_addr().map_err(|e| e.to_string())?.port();
            let addrs = nearby::local_v4();
            let sock = nearby::udp(group, port, &addrs).map_err(|e| format!("Could not reach the local network: {e}. Is Wi-Fi or a network cable connected?"))?;
            std::thread::spawn(move || {
                let began = Instant::now();
                let beacon = serde_json::to_vec(&Beacon { adjn: 1, mv: 1, port: tcp }).expect("json");
                say(&p, notify.as_ref(), "waiting", "Waiting for the old computer over Wi-Fi. On it: Settings › Move to a new device › Wi-Fi, and type the code.");
                if !addrs.iter().any(|(ip, _)| !ip.is_link_local()) {
                    say(&p, notify.as_ref(), "waiting", nearby::NO_NETWORK);
                }
                let mut last = Instant::now() - BEACON_EVERY;
                while !flag.load(Ordering::SeqCst) && began.elapsed() < open_for {
                    if last.elapsed() >= BEACON_EVERY {
                        nearby::announce(&sock, &beacon, group, port, &addrs);
                        last = Instant::now();
                    }
                    match listener.accept() {
                        Ok((s, _)) => {
                            let _ = s.set_nonblocking(false);
                            let mut s: Box<dyn Link> = Box::new(s);
                            match take(s.as_mut(), &code, &into, &p, notify.as_ref(), &flag) {
                                Ok(true) => return,
                                Ok(false) => {}
                                Err(e) if e.is_empty() => break,
                                Err(e) => say(&p, notify.as_ref(), "waiting", e),
                            }
                        }
                        // Sleeps here, on the beacon socket's short read timeout: no busy loop.
                        Err(_) => {
                            let mut b = [0u8; 256];
                            let _ = sock.recv_from(&mut b);
                        }
                    }
                }
                finish_unmet(&p, notify.as_ref(), &flag);
            })
        }
        Way::Bluetooth => bt_thread(flag.clone(), p.clone(), notify.clone(), open_for, move |link, p, notify, flag| match take(link, &code, &into, p, notify, flag) {
            Ok(true) => Some(true),
            Ok(false) => None,
            Err(e) if e.is_empty() => Some(false),
            Err(e) => {
                say(p, notify, "waiting", e);
                None
            }
        }),
    };
    Ok(Handle { stop, thread: Some(thread) })
}

fn finish_unmet(p: &Shared, notify: &dyn Fn(&Progress), flag: &AtomicBool) {
    if flag.load(Ordering::SeqCst) {
        say(p, notify, "stopped", "Stopped. Nothing was moved.");
    } else {
        say(p, notify, "failed", "Three minutes passed without the other computer. Check both are on the same Wi-Fi (or paired in Windows for Bluetooth), then try again.");
    }
}

/// Bluetooth for either side: the same search as Meet nearby (paired in Windows, Adjuvandum's own service).
fn bt_thread(
    flag: Arc<AtomicBool>,
    p: Shared,
    notify: Arc<dyn Fn(&Progress) + Send + Sync>,
    open_for: Duration,
    mut each: impl FnMut(&mut dyn Link, &Shared, &dyn Fn(&Progress), &AtomicBool) -> Option<bool> + Send + 'static,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        match bluetooth::state() {
            bluetooth::BtState::On => {}
            bluetooth::BtState::Off => {
                return say(&p, notify.as_ref(), "failed", "Bluetooth is off on this computer. Turn it on in Windows (Settings › Bluetooth & devices), then try again. Adjuvandum never switches it on itself.");
            }
            bluetooth::BtState::None => return say(&p, notify.as_ref(), "failed", "This computer has no Bluetooth. Use Wi-Fi or a USB stick."),
        }
        say(&p, notify.as_ref(), "waiting", "Looking over Bluetooth. The two computers must be paired once in Windows (Settings › Bluetooth & devices › Add device).");
        let search = bluetooth::search(flag.clone());
        let began = Instant::now();
        while !flag.load(Ordering::SeqCst) && began.elapsed() < open_for {
            if let Ok(t) = search.problems.try_recv() {
                say(&p, notify.as_ref(), "waiting", t);
            }
            if let Ok(mut link) = search.links.recv_timeout(Duration::from_millis(500)) {
                let r = each(link.as_mut(), &p, notify.as_ref(), &flag);
                link.close();
                match r {
                    Some(true) => {
                        flag.store(true, Ordering::SeqCst); // stops the Bluetooth search too
                        return;
                    }
                    Some(false) => break,
                    None => {}
                }
            }
        }
        finish_unmet(&p, notify.as_ref(), &flag);
        flag.store(true, Ordering::SeqCst);
    })
}

// ------------------------------------------------------------------------ the old computer: sending

/// One connection on the old computer: only the computer showing this code gets the file. Ok(true) when sent.
fn give(link: &mut dyn Link, code: &str, file: &Path, p: &Shared, notify: &dyn Fn(&Progress), stop: &AtomicBool) -> Result<bool, String> {
    link.prepare();
    let Ok(hello) = read_line(link) else { return Ok(false) };
    let Some(theirs) = hello.strip_prefix(HELLO).map(str::trim) else { return Ok(false) };
    if theirs != code {
        say(p, notify, "waiting", "A computer answered with a different code. Check the code on the new computer's screen.");
        return Ok(false);
    }
    let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
    let sha = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect::<String>();
    let len = bytes.len() as u64;
    {
        let mut g = p.lock().unwrap_or_else(|e| e.into_inner());
        g.total = len;
        g.bytes = 0;
    }
    say(p, notify, "moving", format!("Sending the household over {} ...", link.kind()));
    link.write_all(format!("{FILE} {len} {sha}\n").as_bytes()).map_err(|e| e.to_string())?;
    let mut last_said = Instant::now();
    for (i, chunk) in bytes.chunks(64 * 1024).enumerate() {
        if stop.load(Ordering::SeqCst) {
            return Err(String::new());
        }
        link.write_all(chunk).map_err(|e| format!("The connection ended part way: {e}. Try again."))?;
        if last_said.elapsed() > Duration::from_millis(500) {
            link.flush().map_err(|e| e.to_string())?;
            last_said = Instant::now();
            let snap = {
                let mut g = p.lock().unwrap_or_else(|e| e.into_inner());
                g.bytes = ((i + 1) * 64 * 1024).min(bytes.len()) as u64;
                g.clone()
            };
            notify(&snap);
        }
    }
    link.flush().map_err(|e| e.to_string())?;
    match read_line(link).as_deref() {
        Ok("OK") => {
            p.lock().unwrap_or_else(|e| e.into_inner()).bytes = len;
            say(p, notify, "done", "Moved. The new computer has the household; open it there with the same PIN.");
            Ok(true)
        }
        Ok("BAD") => Err("The file arrived damaged on the new computer. Try again.".into()),
        _ => Err("The new computer did not confirm. Try again.".into()),
    }
}

/// The old computer looks for the new one showing `code`, and sends it the backup file.
pub fn send(way: Way, code: &str, file: PathBuf, p: Shared, notify: Arc<dyn Fn(&Progress) + Send + Sync>, group: Ipv4Addr, port: u16, open_for: Duration) -> Result<Handle, String> {
    let code = clean_code(code);
    if code.len() != 6 {
        return Err("Type the 6-digit code the new computer shows.".into());
    }
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    *p.lock().unwrap_or_else(|e| e.into_inner()) = Progress::default();
    let thread = match way {
        Way::Wifi => {
            let addrs = nearby::local_v4();
            let sock = nearby::udp(group, port, &addrs).map_err(|e| format!("Could not reach the local network: {e}. Is Wi-Fi or a network cable connected?"))?;
            std::thread::spawn(move || {
                let began = Instant::now();
                say(&p, notify.as_ref(), "waiting", "Looking for the new computer over Wi-Fi ...");
                let mut tried: std::collections::HashMap<SocketAddr, Instant> = Default::default();
                let mut buf = [0u8; 512];
                while !flag.load(Ordering::SeqCst) && began.elapsed() < open_for {
                    let Ok((n, from)) = sock.recv_from(&mut buf) else { continue };
                    let Ok(b) = serde_json::from_slice::<Beacon>(&buf[..n]) else { continue };
                    if b.adjn != 1 || b.mv != 1 {
                        continue;
                    }
                    let to = SocketAddr::new(from.ip(), b.port);
                    if tried.get(&to).is_some_and(|t| t.elapsed() < Duration::from_secs(5)) {
                        continue;
                    }
                    tried.insert(to, Instant::now());
                    let Ok(s) = TcpStream::connect_timeout(&to, Duration::from_secs(5)) else { continue };
                    let mut s: Box<dyn Link> = Box::new(s);
                    match give(s.as_mut(), &code, &file, &p, notify.as_ref(), &flag) {
                        Ok(true) => return,
                        Ok(false) => {}
                        Err(e) if e.is_empty() => break,
                        Err(e) => say(&p, notify.as_ref(), "waiting", e),
                    }
                }
                finish_unmet(&p, notify.as_ref(), &flag);
            })
        }
        Way::Bluetooth => bt_thread(flag.clone(), p.clone(), notify.clone(), open_for, move |link, p, notify, flag| match give(link, &code, &file, p, notify, flag) {
            Ok(true) => Some(true),
            Ok(false) => None,
            Err(e) if e.is_empty() => Some(false),
            Err(e) => {
                say(p, notify, "waiting", e);
                None
            }
        }),
    };
    Ok(Handle { stop, thread: Some(thread) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quiet() -> Arc<dyn Fn(&Progress) + Send + Sync> {
        Arc::new(|_: &Progress| {})
    }

    /// The two sides over a real local connection: the right code gets the file, intact; a wrong code gets nothing.
    #[test]
    fn the_file_goes_only_to_the_computer_with_the_code() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("out.adjbackup");
        let data: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&file, &data).unwrap();
        for (theirs, should) in [("123456", true), ("654321", false)] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let at = listener.local_addr().unwrap();
            let into = d.path().join(format!("in-{theirs}.adjbackup"));
            let (pr, ps): (Shared, Shared) = Default::default();
            let into2 = into.clone();
            let rx = std::thread::spawn(move || {
                let (s, _) = listener.accept().unwrap();
                let mut s: Box<dyn Link> = Box::new(s);
                take(s.as_mut(), theirs, &into2, &pr, &|_: &Progress| {}, &AtomicBool::new(false)).unwrap_or(false)
            });
            let mut s: Box<dyn Link> = Box::new(TcpStream::connect(at).unwrap());
            let sent = give(s.as_mut(), "123456", &file, &ps, quiet().as_ref(), &AtomicBool::new(false)).unwrap();
            drop(s);
            let got = rx.join().unwrap();
            assert_eq!((sent, got), (should, should));
            assert_eq!(into.exists(), should);
            if should {
                assert_eq!(std::fs::read(&into).unwrap(), data);
                assert_eq!(ps.lock().unwrap().phase, "done");
            } else {
                assert!(ps.lock().unwrap().text.contains("different code"));
            }
        }
        assert!(send(Way::Wifi, "12 34", file, Default::default(), quiet(), Ipv4Addr::new(239, 255, 71, 99), 47190, OPEN_FOR).is_err());
        let c = new_code();
        assert_eq!((c.len(), clean_code(&c) == c), (6, true));
    }

    /// The whole way over Wi-Fi: the new computer's note on the local network finds the old one.
    #[test]
    fn over_wifi_on_this_computer() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("out.adjbackup");
        std::fs::write(&file, b"sealed household").unwrap();
        let into = d.path().join("in.adjbackup");
        let (group, port) = (Ipv4Addr::new(239, 255, 71, 98), 47191);
        let (pr, ps): (Shared, Shared) = Default::default();
        let r = receive(Way::Wifi, "424242".into(), into.clone(), pr.clone(), quiet(), group, port, Duration::from_secs(20)).unwrap();
        let s = send(Way::Wifi, "424 242", file, ps.clone(), quiet(), group, port, Duration::from_secs(20)).unwrap();
        let t = Instant::now();
        while pr.lock().unwrap().phase != "done" && t.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(100));
        }
        s.stop();
        r.stop();
        assert_eq!(std::fs::read(&into).unwrap(), b"sealed household");
        assert_eq!(pr.lock().unwrap().file.as_deref(), Some(into.display().to_string().as_str()));
    }
}
