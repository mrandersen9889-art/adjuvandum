//! Swap news nearby, and Meet nearby (author, 2026-11-27: "a simple Bluetooth/LAN/Wi-Fi model").
//!
//! ```text
//!  both households press the button ─► each announces itself on the local network
//!      (a small UDP note to a local multicast group, once a second, only while the window is open)
//!  a note from a paired household ─► the household with the lower ID connects (TCP), so it never
//!      matters who pressed first; both send their sealed package at once, and each opens the other's
//!  Meet nearby ─► the same, carrying each household's card instead; the six words are still read aloud
//!  Go to the Table ─► the same search for one paired household; news is swapped on arrival and
//!      the connection stays open while the Table window is open (community/table.rs)
//!  stop ─► the button, or three minutes ─► the sockets close; nothing listens after that
//! ```
//!
//! What crosses the network is the same sealed, signed package the stick carries: a listener on the
//! network can neither read nor change it, and a household pretending to be a neighbor gets only a
//! package it cannot open. Bluetooth comes next, as a second way under the same button.

use super::table::{self, Input, Msg, Side, Table};
use super::{courier, identity};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use socket2::{Domain, Protocol, Socket, Type};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const GROUP: Ipv4Addr = Ipv4Addr::new(239, 255, 71, 17);
pub const PORT: u16 = 47117;
/// The window closes itself after this long, so nothing is left listening.
pub const OPEN_FOR: Duration = Duration::from_secs(180);
const BEACON_EVERY: Duration = Duration::from_millis(1000);
/// Nothing heard from any other computer after this long: say what to check.
const SILENCE_HINT_AFTER: Duration = Duration::from_secs(30);
/// The other household was heard but has not called us after this long: we call it instead (a
/// firewall may block one direction only), and if that fails too, say so.
const DIAL_BACK_AFTER: Duration = Duration::from_secs(20);
/// A household we could not reach is called again this often, not on every note it sends.
const DIAL_RETRY_EVERY: Duration = Duration::from_secs(10);

/// Shown at once when the computer is on no network.
pub const NO_NETWORK: &str = "This computer is not connected to Wi-Fi or a network cable. Turn Wi-Fi on in Windows (the Wi-Fi icon at the bottom right of the screen; check that airplane mode is off), join the same network as the other household, then press the button again. Adjuvandum never switches Wi-Fi or Bluetooth on or off itself.";

fn silence_hint(addrs: &[(Ipv4Addr, Option<Ipv4Addr>)]) -> String {
    format!(
        "Nothing heard from another computer yet. This computer's network address is {}. On the other computer the first three numbers should be the same (for example 192.168.0.something). If they are not, the two are on different networks. Also check that neither is on a guest Wi-Fi, and that Windows was allowed to let Adjuvandum through its firewall.",
        addresses_in_words(addrs)
    )
}
const IO_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_FRAME: u64 = 8 * 1024 * 1024;
/// At the table: a sign of life this often, so a dropped connection is noticed within the read timeout.
const ALIVE_EVERY: Duration = Duration::from_secs(5);
/// A sitting ends by itself after this long.
const SIT_FOR: Duration = Duration::from_secs(4 * 60 * 60);

/// The database, reached the way the app reaches it (locked or open).
pub trait Db: Send + Sync + 'static {
    fn run(&self, f: &mut dyn FnMut(&Connection) -> Result<(), String>) -> Result<(), String>;
}

/// Where progress goes: the screen, or a test.
pub trait Sink: Send + Sync + 'static {
    fn event(&self, e: Event);
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Event {
    /// Looking: announcing ourselves and listening.
    Looking { seconds: u64 },
    /// Swapped with a paired household. `got` = their news was opened; `note` says why not.
    Swapped { name: String, got: bool, sent: bool, note: Option<String> },
    /// Meet nearby: another household's card arrived, kept in the encrypted database (path = card:<id>).
    /// `number`: the matching number both screens should show; different numbers mean a third computer answered.
    Card { id: String, name: String, path: String, paired: bool, words: Vec<String>, number: String },
    /// Something went wrong with one household; the search goes on.
    Problem { text: String },
    /// The network adapters changed while the window was open, or more than one is connected
    /// (author, 2026-12-01). Adjuvandum changes no network setting; this tells the person to check.
    Network { text: String },
    /// Closed: by the button, or after three minutes.
    Stopped { reason: String },
    /// Go to the Table: the table as it stands now.
    Table { view: table::TableView },
    /// A Village meeting: how many households at the table are not paired with this one.
    Unpaired { count: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Swap,
    Meet,
    Table,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub mode: Mode,
    pub today: String,
    pub group: Ipv4Addr,
    pub port: u16,
    pub open_for: Duration,
    /// Go to the Table: the one household to sit down with.
    pub table: Option<Arc<Table>>,
    /// Several households at one table (a Fellowship table or a Village meeting): a place is made for
    /// each paired household that comes, each pair on its own sealed table, until the window closes.
    pub seats: Option<Arc<table::Seats>>,
    /// Tests only: sees (and may change) every sealed message at the table as it goes out.
    pub wire: Option<Wire>,
    /// Look over Bluetooth too, beside Wi-Fi (the app: yes; the tests: no, so no real radio is used).
    pub bluetooth: bool,
}

/// A hook on the wire, for tests: every sealed table message passes through it on the way out.
#[derive(Clone)]
pub struct Wire(pub Arc<dyn Fn(&str) -> String + Send + Sync>);

impl std::fmt::Debug for Wire {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Wire")
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
struct Beacon {
    adjn: u32,
    id: String,
    mode: Mode,
    port: u16,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(tag = "t", rename_all = "lowercase")]
enum Frame {
    Hello { id: String, mode: Mode },
    Pkg { body: String },
    Card { body: String },
    /// Nothing for you (not paired, or revoked).
    No { why: String },
    /// At the table: one sealed message (community/table.rs).
    Msg { body: String },
    Alive,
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

/// This computer's IPv4 addresses, with each one's broadcast address: every adapter but loopback.
///
/// Windows may rank a virtual adapter (Wi-Fi Direct, a VPN) ahead of the real Wi-Fi, so "the
/// default adapter" can be one that reaches no one (hand-test 2026-11-30: two Wi-Fi Direct
/// adapters ahead of the Wi-Fi). We go out on every adapter instead. Self-assigned 169.254
/// addresses stay in: a Bluetooth network between two laptops uses them.
pub fn local_v4() -> Vec<(Ipv4Addr, Option<Ipv4Addr>)> {
    if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match i.addr {
            if_addrs::IfAddr::V4(a) if !a.ip.is_loopback() => Some((a.ip, a.broadcast)),
            _ => None,
        })
        .collect()
}

/// The adapters connected to a network now: their names ("Wi-Fi", "Wi-Fi 2", "Ethernet"), those with a
/// real address (not loopback, not a self-assigned 169.254 one). Only read, never changed.
pub fn connected_adapters() -> BTreeSet<String> {
    if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| matches!(&i.addr, if_addrs::IfAddr::V4(a) if !a.ip.is_loopback() && !a.ip.is_link_local()))
        .map(|i| i.name)
        .collect()
}

const CHECK_ADAPTER: &str = "To check, open Windows Settings › Network & internet (or Device Manager › Network adapters) and make sure the adapter you rely on, such as a USB Wi-Fi adapter, is the one connected.";

/// What to tell the person when the window closes (author, 2026-12-01: the second laptop's own
/// Wi-Fi adapter came back on beside its USB adapter). Adjuvandum never switches adapters, Wi-Fi or
/// Bluetooth; Windows sometimes does, on its own or when Wi-Fi is turned off and on. A change while
/// the window was open is said plainly; more than one adapter connected gets a short reminder.
pub fn adapter_note(before: &BTreeSet<String>, after: &BTreeSet<String>) -> Option<String> {
    let quote = |v: Vec<&String>| v.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", ");
    let came: Vec<&String> = after.difference(before).collect();
    let went: Vec<&String> = before.difference(after).collect();
    if !came.is_empty() || !went.is_empty() {
        let mut parts = vec![];
        if !came.is_empty() {
            parts.push(format!("{} connected", quote(came)));
        }
        if !went.is_empty() {
            parts.push(format!("{} disconnected", quote(went)));
        }
        return Some(format!(
            "Your network changed while this window was open: {}. Adjuvandum does not change network, Wi-Fi or Bluetooth settings, but Windows sometimes switches adapters on its own. {CHECK_ADAPTER}",
            parts.join(", and ")
        ));
    }
    if after.len() > 1 {
        return Some(format!("This computer has more than one network adapter connected ({}). {CHECK_ADAPTER}", quote(after.iter().collect())));
    }
    None
}

/// "192.168.0.16 and 10.0.0.4", for the hint that helps two people compare their networks. The
/// self-assigned 169.254 addresses are left out of it when there is a real one: they only confuse.
fn addresses_in_words(addrs: &[(Ipv4Addr, Option<Ipv4Addr>)]) -> String {
    let real: Vec<_> = addrs.iter().filter(|(ip, _)| !ip.is_link_local()).collect();
    let shown: Vec<_> = if real.is_empty() { addrs.iter().collect() } else { real };
    let v: Vec<String> = shown.iter().map(|(ip, _)| ip.to_string()).collect();
    match v.len() {
        0 => "no network".into(),
        1 => v[0].clone(),
        _ => format!("{} and {}", v[..v.len() - 1].join(", "), v[v.len() - 1]),
    }
}

/// Announce on every adapter: the multicast group through each one, and each network's broadcast
/// address too (some home routers drop multicast on Wi-Fi but pass broadcast).
pub(crate) fn announce(sock: &UdpSocket, beacon: &[u8], group: Ipv4Addr, port: u16, addrs: &[(Ipv4Addr, Option<Ipv4Addr>)]) {
    let r = socket2::SockRef::from(sock);
    if addrs.is_empty() {
        let _ = sock.send_to(beacon, SocketAddrV4::new(group, port));
        return;
    }
    for (ip, bc) in addrs {
        if r.set_multicast_if_v4(ip).is_ok() {
            let _ = sock.send_to(beacon, SocketAddrV4::new(group, port));
        }
        if let Some(b) = bc {
            let _ = sock.send_to(beacon, SocketAddrV4::new(*b, port));
        }
    }
}

pub(crate) fn udp(group: Ipv4Addr, port: u16, addrs: &[(Ipv4Addr, Option<Ipv4Addr>)]) -> std::io::Result<UdpSocket> {
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    // Several copies of the app on one computer (testing) share the port.
    s.set_reuse_address(true)?;
    s.set_broadcast(true)?;
    s.bind(&SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port)).into())?;
    // Listen on every adapter; the default one alone may be a virtual adapter that hears no one.
    let mut joined = s.join_multicast_v4(&group, &Ipv4Addr::UNSPECIFIED).is_ok();
    for (ip, _) in addrs {
        joined |= s.join_multicast_v4(&group, ip).is_ok();
    }
    if !joined {
        s.join_multicast_v4(&group, &Ipv4Addr::UNSPECIFIED)?;
    }
    s.set_multicast_loop_v4(true)?;
    // Stay on the local network: never routed further.
    s.set_multicast_ttl_v4(1)?;
    let u: UdpSocket = s.into();
    u.set_read_timeout(Some(Duration::from_millis(200)))?;
    Ok(u)
}

/// One two-way connection between the households: Wi-Fi (TCP) or Bluetooth (RFCOMM). The exchange
/// and the Table are the same over either (author, 2026-11-30: Bluetooth groundwork).
pub trait Link: Read + Write + Send + 'static {
    /// A second handle on the same connection, for writing while another thread reads.
    fn split(&self) -> std::io::Result<Box<dyn Link>>;
    /// Timeouts and the like, before the first frame.
    fn prepare(&self) {}
    /// Close both directions (the other side sees the connection end).
    fn close(&self);
    /// "Wi-Fi" or "Bluetooth", for the words on screen.
    fn kind(&self) -> &'static str;
}

impl Link for TcpStream {
    fn split(&self) -> std::io::Result<Box<dyn Link>> {
        Ok(Box::new(self.try_clone()?))
    }
    fn prepare(&self) {
        self.set_read_timeout(Some(IO_TIMEOUT)).ok();
        self.set_write_timeout(Some(IO_TIMEOUT)).ok();
        self.set_nodelay(true).ok();
    }
    fn close(&self) {
        let _ = self.shutdown(std::net::Shutdown::Both);
    }
    fn kind(&self) -> &'static str {
        "Wi-Fi"
    }
}

type FrameReader = BufReader<std::io::Take<Box<dyn Link>>>;

fn send_frame(w: &mut dyn Write, f: &Frame) -> std::io::Result<()> {
    let mut line = serde_json::to_string(f).expect("json");
    line.push('\n');
    w.write_all(line.as_bytes())?;
    w.flush()
}

fn read_frame(r: &mut FrameReader) -> Result<Frame, String> {
    let mut line = String::new();
    r.read_line(&mut line).map_err(|e| format!("The connection dropped: {e}"))?;
    serde_json::from_str(line.trim()).map_err(|_| "The other computer sent something unreadable.".to_string())
}

/// What one household knows of itself for an exchange.
#[derive(Clone)]
struct Me {
    id: String,
    card: String,
}

fn me(db: &dyn Db) -> Result<Me, String> {
    let mut out = None;
    db.run(&mut |c| {
        let m = identity::require_me(c).map_err(|e| e.to_string())?;
        out = Some(Me { id: m.household_id, card: serde_json::to_string(&identity::card(c).map_err(|e| e.to_string())?).expect("json") });
        Ok(())
    })?;
    out.ok_or_else(|| "Set up this household for the village first.".into())
}

fn paired(db: &dyn Db, id: &str) -> bool {
    let mut yes = false;
    let _ = db.run(&mut |c| {
        yes = c.query_row("SELECT COUNT(*) FROM community_peer WHERE id = ?1 AND revoked_on IS NULL", [id], |r| r.get::<_, i64>(0)).unwrap_or(0) > 0;
        Ok(())
    });
    yes
}

/// One exchange over one connection, the same on both ends. Returns the other household's ID when done.
fn exchange(db: &dyn Db, sink: &dyn Sink, cfg: &Config, me: &Me, stream: Box<dyn Link>, stop: &AtomicBool) -> Result<String, String> {
    stream.prepare();
    let mut w = stream.split().map_err(|e| e.to_string())?;
    let limit = if cfg.mode == Mode::Table { MAX_FRAME * 8 } else { MAX_FRAME };
    let mut r = BufReader::new(stream.take(limit));
    send_frame(&mut w, &Frame::Hello { id: me.id.clone(), mode: cfg.mode }).map_err(|e| e.to_string())?;
    let Frame::Hello { id: theirs, mode } = read_frame(&mut r)? else { return Err("The other computer did not say hello.".into()) };
    if mode != cfg.mode || theirs == me.id {
        return Err("The other computer is doing something else.".into());
    }
    if let Some(t) = &cfg.table {
        if theirs != t.peer_id {
            let _ = send_frame(&mut w, &Frame::No { why: "another table".into() });
            return Err(format!("{} came to the table, but this table is set for {}.", peer_name(db, &theirs), t.view().peer));
        }
    }
    // Seats: a place for this household, if it is paired, invited and there is room.
    let seat: Option<Arc<Table>> = match &cfg.seats {
        Some(s) if paired(db, &theirs) => match s.seat(&theirs, &peer_name(db, &theirs)) {
            Ok(t) if !t.seated() && t.view().phase == "looking" => Some(t),
            Ok(_) => {
                let _ = send_frame(&mut w, &Frame::No { why: "already seated".into() });
                return Err(String::new());
            }
            Err(why) => {
                let _ = send_frame(&mut w, &Frame::No { why: "no seat".into() });
                return Err(why);
            }
        },
        _ => None,
    };
    let cfg = &Config { table: seat.or_else(|| cfg.table.clone()), ..cfg.clone() };
    // Ours: written from its own thread, so two large packages never wait on each other.
    let ours = match cfg.mode {
        Mode::Meet => Frame::Card { body: me.card.clone() },
        Mode::Swap | Mode::Table => {
            let mut f = Frame::No { why: "not paired".into() };
            if paired(db, &theirs) {
                db.run(&mut |c| {
                    f = Frame::Pkg { body: courier::package_for(c, &theirs, &cfg.today).map_err(|e| e.to_string())?.to_text() };
                    Ok(())
                })?;
            }
            f
        }
    };
    let sent = matches!(ours, Frame::Pkg { .. } | Frame::Card { .. });
    let writer = std::thread::spawn(move || send_frame(&mut w, &ours).map(|_| w));
    let got = read_frame(&mut r);
    let wrote = writer.join().map_err(|_| "Sending failed.".to_string())?.map_err(|e| format!("Sending failed: {e}"));
    let got = got?;
    let w = wrote?;
    let swapping = matches!(cfg.mode, Mode::Swap | Mode::Table);
    match (swapping, cfg.mode, got) {
        (true, _, Frame::Pkg { body }) => {
            let mut res: Result<String, String> = Err(String::new());
            db.run(&mut |c| {
                res = courier::accept(c, &body, &cfg.today);
                Ok(())
            })?;
            let name = peer_name(db, &theirs);
            if res.is_ok() {
                if let Some(t) = &cfg.table {
                    t.set(|v| v.news = true);
                }
            }
            match res {
                Ok(n) => sink.event(Event::Swapped { name: n, got: true, sent, note: None }),
                Err(why) => sink.event(Event::Swapped { name, got: false, sent, note: Some(why) }),
            }
        }
        (true, _, Frame::No { .. }) => {
            sink.event(Event::Swapped { name: peer_name(db, &theirs), got: false, sent, note: Some("They have no pairing with this household (it may have been revoked): meet again.".into()) });
        }
        (false, Mode::Meet, Frame::Card { body }) => {
            let c = identity::check_card(&body).map_err(|e| e.to_string())?;
            // Kept in the encrypted database, where Meet finds it (review finding 6).
            let mut kept: Result<courier::FoundCard, String> = Err(String::new());
            db.run(&mut |conn| {
                kept = courier::keep_card(conn, &body).map_err(|e| format!("Could not keep their card: {e}"));
                Ok(())
            })?;
            let path = kept?.path;
            let words = {
                let k = |s: &str| -> [u8; 32] { super::unb64(s).ok().and_then(|v| v.try_into().ok()).unwrap_or([0; 32]) };
                identity::fingerprint(&k(&c.card.sign_pk), &k(&c.card.box_pk))
            };
            let mine: identity::Card = serde_json::from_str(&me.card).map_err(|e| e.to_string())?;
            let number = identity::meet_number(&mine, &c.card);
            sink.event(Event::Card { paired: paired(db, &c.card.id), id: c.card.id, name: c.card.name, path, words, number });
        }
        _ => return Err("The other computer answered out of turn.".into()),
    }
    if let Some(t) = &cfg.table {
        sit(db, sink, cfg, t, &theirs, w, r, stop);
        sink.event(Event::Table { view: t.view() });
    }
    Ok(theirs)
}

/// Seated at the table: keep the connection open and carry each sealed message both ways,
/// until one side leaves, the window closes, or the connection drops. Returns why it ended.
fn sit(db: &dyn Db, sink: &dyn Sink, cfg: &Config, t: &Arc<Table>, peer: &str, mut w: Box<dyn Link>, r: FrameReader, stop: &AtomicBool) -> String {
    let Some(rx) = t.take_receiver() else { return "This table was already used: close it and go to the Table again.".into() };
    let tx = t.sender();
    let reader = std::thread::spawn(move || {
        let mut r = r;
        loop {
            let i = match read_frame(&mut r) {
                Ok(Frame::Msg { body }) => Input::Peer(body),
                Ok(_) => Input::Alive,
                Err(e) => {
                    let _ = tx.send(Input::Gone(e));
                    break;
                }
            };
            if tx.send(i).is_err() {
                break;
            }
        }
    });
    sink.event(Event::Table {
        view: t.set(|v| {
            v.phase = "seated".into();
            v.note = None;
            v.link = Some(w.kind().into());
        }),
    });
    let name = t.view().peer;
    let lost = |e: &dyn std::fmt::Display| format!("The connection to {name} was lost ({e}). Go to the Table again to sit back down.");
    let (mut n_out, mut n_in) = (0i64, 0i64);
    let began = Instant::now();
    let mut alive = Instant::now();
    let today = cfg.today.clone();
    let say = |w: &mut Box<dyn Link>, m: &Msg, n: &mut i64| -> Result<(), String> {
        *n += 1;
        let mut body = String::new();
        db.run(&mut |c| {
            body = table::seal_msg(c, peer, *n, m)?;
            Ok(())
        })?;
        if let Some(Wire(f)) = &cfg.wire {
            body = f(&body);
        }
        send_frame(w, &Frame::Msg { body }).map_err(|e| lost(&e))
    };
    // Each side's prepared lists cross first ("They have"): words only, no notes.
    let mut lists = table::Lists::default();
    let _ = db.run(&mut |c| {
        lists = super::exchange::my_lists(c, peer, &today).unwrap_or_default();
        Ok(())
    });
    if let Err(e) = say(&mut w, &Msg::Lists { lists }, &mut n_out) {
        let _ = w.close();
        let _ = reader.join();
        return e;
    }
    // After a message is applied on this computer: keep the record, the handovers, a cancel.
    let keep = |from: Side, m: &Msg| {
        let v = t.view();
        let res = db.run(&mut |c| {
            let r = match m {
                Msg::Accept { .. } if v.agreed.is_some() => {
                    let seal = t.their_seal.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default();
                    let private = t.private.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    super::exchange::save_agreed(c, &v, &private, &seal).map(|_| ())
                }
                Msg::Handed { id, on } if from == Side::Theirs => super::exchange::handed_by_them(c, id, on, &today),
                Msg::Reopen { .. } => match &v.reopened {
                    Some(d) => super::exchange::withdraw(c, &d[..32]),
                    None => Ok(()),
                },
                Msg::Cancel { reason } => match &v.agreed {
                    Some(a) => super::exchange::cancel(c, &a.digest[..32], reason).or(Ok(())),
                    None => Ok(()),
                },
                _ => Ok(()),
            };
            r.map_err(|e| e.to_string())
        });
        if let Err(e) = res {
            sink.event(Event::Problem { text: format!("Could not keep the record of the table: {e}") });
        }
    };
    let reason = loop {
        let stopped = stop.load(Ordering::SeqCst);
        if stopped || began.elapsed() >= SIT_FOR {
            let _ = say(&mut w, &Msg::Bye, &mut n_out);
            t.set(|v| v.apply(Side::Ours, &Msg::Bye));
            break if stopped { "You left the table.".to_string() } else { "The table closed after four hours.".to_string() };
        }
        if alive.elapsed() >= ALIVE_EVERY {
            if let Err(e) = send_frame(&mut w, &Frame::Alive) {
                break lost(&e);
            }
            alive = Instant::now();
        }
        match rx.recv_timeout(Duration::from_millis(400)) {
            Ok(Input::Ui(m)) => match say(&mut w, &m, &mut n_out) {
                Ok(()) => {
                    let v = t.set(|v| v.apply(Side::Ours, &m));
                    keep(Side::Ours, &m);
                    sink.event(Event::Table { view: v });
                    if m == Msg::Bye {
                        break "You left the table.".into();
                    }
                }
                Err(e) => break e,
            },
            Ok(Input::Peer(body)) => {
                let mut got: Result<(i64, Msg), String> = Err(String::new());
                let _ = db.run(&mut |c| {
                    got = table::open_msg(c, peer, n_in, &body);
                    Ok(())
                });
                match got {
                    Ok((seq, m)) => {
                        n_in = seq;
                        if matches!(m, Msg::Propose { .. } | Msg::Accept { .. }) {
                            *t.their_seal.lock().unwrap_or_else(|e| e.into_inner()) = Some(body.clone());
                        }
                        let v = t.set(|v| v.apply(Side::Theirs, &m));
                        keep(Side::Theirs, &m);
                        sink.event(Event::Table { view: v });
                        if m == Msg::Bye {
                            break format!("{name} left the table.");
                        }
                    }
                    Err(e) => {
                        // Refused, and the Table says so; nothing in it was applied.
                        let v = t.set(|v| v.note = Some(e.clone()));
                        sink.event(Event::Problem { text: e });
                        sink.event(Event::Table { view: v });
                    }
                }
            }
            Ok(Input::Alive) | Err(RecvTimeoutError::Timeout) => {}
            Ok(Input::Gone(e)) => break lost(&e),
            Err(RecvTimeoutError::Disconnected) => break "The table closed.".into(),
        }
    };
    let _ = w.close();
    let _ = reader.join();
    t.set(|v| {
        if v.phase == "seated" || v.phase == "looking" {
            v.phase = "closed".into();
            v.note = Some(reason.clone());
        }
    });
    reason
}

fn peer_name(db: &dyn Db, id: &str) -> String {
    let mut name = id.to_string();
    let _ = db.run(&mut |c| {
        if let Ok(n) = c.query_row("SELECT name FROM community_peer WHERE id = ?1", [id], |r| r.get::<_, String>(0)) {
            name = n;
        }
        Ok(())
    });
    name
}

/// Open the window: announce, listen, exchange with each household found, until stopped.
pub fn start(db: Arc<dyn Db>, sink: Arc<dyn Sink>, cfg: Config) -> Result<Handle, String> {
    let me = me(db.as_ref())?;
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).map_err(|e| format!("Could not open the network: {e}"))?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let tcp_port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let addrs = local_v4();
    let adapters_before = connected_adapters();
    let sock = udp(cfg.group, cfg.port, &addrs).map_err(|e| format!("Could not reach the local network: {e}. Is Wi-Fi or a network cable connected?"))?;
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let thread = std::thread::spawn(move || {
        let began = Instant::now();
        let mut last = Instant::now() - BEACON_EVERY;
        let mut done: BTreeSet<String> = BTreeSet::new();
        let beacon = serde_json::to_vec(&Beacon { adjn: 1, id: me.id.clone(), mode: cfg.mode, port: tcp_port }).expect("json");
        sink.event(Event::Looking { seconds: cfg.open_for.as_secs() });
        // No network at all (Wi-Fi off, airplane mode): say so at once. The app never switches
        // Wi-Fi or Bluetooth on or off itself (author, 2026-11-30); the person does, in Windows.
        if !addrs.iter().any(|(ip, _)| !ip.is_link_local()) {
            sink.event(Event::Problem { text: NO_NETWORK.into() });
        }
        // Plain-words hints when nothing happens: said once each.
        let mut heard_anyone = false;
        let mut hinted_silence = false;
        let mut hinted_no_reach = false;
        // A household that should call us: its name, its ID, since when, and where to call it back.
        let mut waiting_for: Option<(String, String, Instant, SocketAddr)> = None;
        let mut dialed_back = false;
        let mut last_dial: std::collections::HashMap<String, Instant> = std::collections::HashMap::new();
        let mut buf = [0u8; 1024];
        // One exchange over a connection, whoever placed the call. True when the Table is seated
        // and this search is over.
        let run = |stream: Box<dyn Link>, done: &mut BTreeSet<String>| -> bool {
            if let Some(seats) = cfg.seats.clone() {
                // Several at the table: this household sits on its own thread; the search goes on.
                let (db, sink, cfg, me, flag) = (db.clone(), sink.clone(), cfg.clone(), me.clone(), flag.clone());
                std::thread::spawn(move || {
                    match exchange(db.as_ref(), sink.as_ref(), &cfg, &me, stream, &flag) {
                        Ok(id) => {
                            // Left or dropped: the place is freed, so they can sit down again.
                            if let Some(t) = seats.get(&id) {
                                if t.view().phase != "seated" {
                                    seats.remove(&id);
                                }
                            }
                        }
                        Err(e) if !e.is_empty() => sink.event(Event::Problem { text: e }),
                        Err(_) => {}
                    }
                });
                return false;
            }
            match exchange(db.as_ref(), sink.as_ref(), &cfg, &me, stream, &flag) {
                Ok(id) => {
                    done.insert(id);
                    cfg.table.is_some()
                }
                Err(e) => {
                    sink.event(Event::Problem { text: e });
                    false
                }
            }
        };
        let no_reach = |name: &str| {
            format!("{name} is on the network, but the two computers cannot reach each other yet. Windows Firewall is probably blocking Adjuvandum on one of them: see the Village Guide, \"If the other household is not found\". Still trying.")
        };
        // Bluetooth beside Wi-Fi (Windows), while this search is open: the first connection wins.
        #[cfg(windows)]
        let bt_stop = Arc::new(AtomicBool::new(false));
        #[cfg(windows)]
        let bt = cfg.bluetooth.then(|| super::bluetooth::search(bt_stop.clone()));
        let reason = loop {
            if flag.load(Ordering::SeqCst) {
                break "Stopped.".to_string();
            }
            if began.elapsed() >= cfg.open_for {
                break format!("Closed after {} minutes, to save the battery. Press the button again if you need it.", cfg.open_for.as_secs() / 60);
            }
            if last.elapsed() >= BEACON_EVERY {
                announce(&sock, &beacon, cfg.group, cfg.port, &addrs);
                last = Instant::now();
            }
            if !heard_anyone && !hinted_silence && began.elapsed() >= SILENCE_HINT_AFTER {
                hinted_silence = true;
                sink.event(Event::Problem { text: silence_hint(&addrs) });
            }
            // They should have called us by now: call them instead (only one firewall needs to let us in).
            if let Some((name, id, since, addr)) = &waiting_for {
                if !dialed_back && !done.contains(id) && since.elapsed() >= DIAL_BACK_AFTER {
                    dialed_back = true;
                    match TcpStream::connect_timeout(addr, Duration::from_secs(5)) {
                        Ok(stream) => {
                            if run(Box::new(stream), &mut done) {
                                break t_reason(&cfg);
                            }
                        }
                        Err(_) if !hinted_no_reach => {
                            hinted_no_reach = true;
                            sink.event(Event::Problem { text: no_reach(name) });
                        }
                        Err(_) => {}
                    }
                }
            }
            // Over Bluetooth: a call in or out, and anything to say about Bluetooth itself.
            #[cfg(windows)]
            if let Some(b) = &bt {
                if let Ok(text) = b.problems.try_recv() {
                    sink.event(Event::Problem { text });
                }
                if let Ok(link) = b.links.try_recv() {
                    if run(link, &mut done) {
                        break t_reason(&cfg);
                    }
                }
            }
            // A household that calls us.
            if let Ok((stream, _)) = listener.accept() {
                let _ = stream.set_nonblocking(false);
                if run(Box::new(stream), &mut done) {
                    break t_reason(&cfg);
                }
            }
            // A note from a household near us: the lower ID calls.
            let Ok((n, from)) = sock.recv_from(&mut buf) else { continue };
            let Ok(b) = serde_json::from_slice::<Beacon>(&buf[..n]) else { continue };
            if b.adjn != 1 || b.id == me.id {
                continue;
            }
            heard_anyone = true;
            if b.mode != cfg.mode || done.contains(&b.id) {
                continue;
            }
            if cfg.mode != Mode::Meet && !paired(db.as_ref(), &b.id) {
                // At a Village meeting, households not paired with this one are counted, not called.
                if let Some(s) = &cfg.seats {
                    if s.unpaired.lock().unwrap_or_else(|e| e.into_inner()).insert(b.id.clone()) {
                        sink.event(Event::Unpaired { count: s.unpaired.lock().unwrap_or_else(|e| e.into_inner()).len() });
                    }
                }
                continue;
            }
            // Seats: a household already sitting at the table is not called again.
            if cfg.seats.as_ref().is_some_and(|s| s.get(&b.id).is_some_and(|t| t.view().phase != "looking")) {
                continue;
            }
            if cfg.table.as_ref().is_some_and(|t| t.peer_id != b.id) {
                continue;
            }
            let addr = SocketAddr::new(from.ip(), b.port);
            let name = || if cfg.mode == Mode::Meet { "Another household".to_string() } else { peer_name(db.as_ref(), &b.id) };
            if me.id > b.id {
                // They call us; remember where they are, in case they never manage to.
                if waiting_for.is_none() {
                    waiting_for = Some((name(), b.id.clone(), Instant::now(), addr));
                }
                continue;
            }
            // We call them, but not on every note: a failed call waits a while before the next.
            if last_dial.get(&b.id).is_some_and(|t| t.elapsed() < DIAL_RETRY_EVERY) {
                continue;
            }
            last_dial.insert(b.id.clone(), Instant::now());
            match TcpStream::connect_timeout(&addr, Duration::from_secs(5)) {
                Ok(stream) => {
                    if run(Box::new(stream), &mut done) {
                        break t_reason(&cfg);
                    }
                }
                Err(_) if !hinted_no_reach => {
                    hinted_no_reach = true;
                    sink.event(Event::Problem { text: no_reach(&name()) });
                }
                Err(_) => {}
            }
        };
        for t in cfg.table.iter().cloned().chain(cfg.seats.iter().flat_map(|s| s.all())) {
            let v = t.set(|v| {
                if v.phase == "looking" {
                    v.phase = "closed".into();
                    v.note = Some(reason.clone());
                }
            });
            sink.event(Event::Table { view: v });
        }
        #[cfg(windows)]
        bt_stop.store(true, Ordering::SeqCst);
        if let Some(text) = adapter_note(&adapters_before, &connected_adapters()) {
            sink.event(Event::Network { text });
        }
        sink.event(Event::Stopped { reason });
    });
    Ok(Handle { stop, thread: Some(thread) })
}

fn t_reason(cfg: &Config) -> String {
    cfg.table.as_ref().and_then(|t| t.view().note).unwrap_or_else(|| "The table closed.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_search_goes_out_on_every_adapter_but_loopback_and_shows_the_real_address() {
        let a = local_v4();
        assert!(a.iter().all(|(ip, _)| !ip.is_loopback()));
        assert_eq!(addresses_in_words(&[]), "no network");
        // A self-assigned address is called on, but not shown beside a real one.
        let mixed = [(Ipv4Addr::new(169, 254, 80, 199), None), (Ipv4Addr::new(192, 168, 0, 16), None)];
        assert_eq!(addresses_in_words(&mixed), "192.168.0.16");
        assert_eq!(addresses_in_words(&mixed[..1]), "169.254.80.199");
        let two = [(Ipv4Addr::new(192, 168, 0, 16), None), (Ipv4Addr::new(10, 0, 0, 4), None)];
        assert_eq!(addresses_in_words(&two), "192.168.0.16 and 10.0.0.4");
        assert!(silence_hint(&two[..1]).contains("192.168.0.16"));
    }
    use std::sync::Mutex;

    struct TestDb(Mutex<Connection>);
    impl Db for TestDb {
        fn run(&self, f: &mut dyn FnMut(&Connection) -> Result<(), String>) -> Result<(), String> {
            f(&self.0.lock().unwrap())
        }
    }
    #[derive(Default)]
    struct Log(Mutex<Vec<Event>>);
    impl Sink for Log {
        fn event(&self, e: Event) {
            self.0.lock().unwrap().push(e);
        }
    }

    fn cfg(mode: Mode, port: u16, _dir: &std::path::Path) -> Config {
        Config { mode, today: "2026-11-27".into(), group: GROUP, port, open_for: Duration::from_secs(8), table: None, seats: None, wire: None, bluetooth: false }
    }

    fn wait(log: &Log, n: usize, pred: impl Fn(&Event) -> bool) -> bool {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(8) {
            if log.0.lock().unwrap().iter().filter(|e| pred(e)).count() >= n {
                return true;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        false
    }

    /// Two households on one computer, as `npm run app:both` runs them.
    #[test]
    fn two_households_swap_news_both_ways_whoever_presses_first() {
        let (a, b) = super::super::tests::paired_pub();
        let id_b = identity::view(&b.1).unwrap().unwrap().household_id;
        // A posts a need; nothing else is turned on either way.
        super::super::requests::post(&a.1, &super::super::requests::PostInput { kind: "need".into(), what: "Water".into(), to: vec![id_b], ..Default::default() }, &a.2, "2026-11-27").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let port = 47200 + (std::process::id() % 200) as u16;
        let (da, db_): (Arc<dyn Db>, Arc<dyn Db>) = (Arc::new(TestDb(Mutex::new(a.1))), Arc::new(TestDb(Mutex::new(b.1))));
        let (la, lb) = (Arc::new(Log::default()), Arc::new(Log::default()));
        let ha = start(da.clone(), la.clone(), cfg(Mode::Swap, port, dir.path())).unwrap();
        std::thread::sleep(Duration::from_millis(1500));
        let hb = start(db_.clone(), lb.clone(), cfg(Mode::Swap, port, dir.path())).unwrap();
        let ok_a = wait(&la, 1, |e| matches!(e, Event::Swapped { .. }));
        let ok_b = wait(&lb, 1, |e| matches!(e, Event::Swapped { .. }));
        ha.stop();
        hb.stop();
        assert!(ok_a && ok_b, "both sides swapped: {:?} / {:?}", la.0.lock().unwrap(), lb.0.lock().unwrap());
        let mut incoming = 0;
        db_.run(&mut |c| {
            incoming = super::super::requests::incoming(c, "2026-11-27").unwrap().len();
            Ok(())
        })
        .unwrap();
        assert_eq!(incoming, 1, "the need reached Jones");
        assert!(la.0.lock().unwrap().iter().any(|e| matches!(e, Event::Swapped { got: true, .. })), "Smith got Jones's package too");
    }

    #[test]
    fn meet_nearby_brings_each_card_with_its_six_words() {
        let a = super::super::tests::house_pub("Smith", "John", "Mary");
        let b = super::super::tests::house_pub("Jones", "Tom", "Ann");
        let words_b = identity::view(&b.1).unwrap().unwrap().fingerprint;
        let (da, db_) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let port = 47400 + (std::process::id() % 200) as u16;
        let (la, lb) = (Arc::new(Log::default()), Arc::new(Log::default()));
        let ha = start(Arc::new(TestDb(Mutex::new(a.1))), la.clone(), cfg(Mode::Meet, port, da.path())).unwrap();
        let hb = start(Arc::new(TestDb(Mutex::new(b.1))), lb.clone(), cfg(Mode::Meet, port, db_.path())).unwrap();
        let ok = wait(&la, 1, |e| matches!(e, Event::Card { .. })) && wait(&lb, 1, |e| matches!(e, Event::Card { .. }));
        ha.stop();
        hb.stop();
        assert!(ok, "{:?} / {:?}", la.0.lock().unwrap(), lb.0.lock().unwrap());
        let num = |l: &Log| l.0.lock().unwrap().iter().find_map(|e| if let Event::Card { number, .. } = e { Some(number.clone()) } else { None }).unwrap();
        assert_eq!(num(&la), num(&lb), "both screens show the same number");
        assert_eq!(num(&la).len(), 7, "482 913");
        let got = la.0.lock().unwrap().iter().find_map(|e| if let Event::Card { name, words, path, paired, .. } = e { Some((name.clone(), words.clone(), path.clone(), *paired)) } else { None }).unwrap();
        assert_eq!((got.0.as_str(), got.3), ("Jones", false));
        assert_eq!(got.1, words_b, "the words to compare with what they read aloud");
        assert!(got.2.starts_with(courier::KEPT), "kept in the encrypted database, where Meet finds cards");
    }

    fn until(t: &Table, pred: impl Fn(&table::TableView) -> bool) -> bool {
        let s = Instant::now();
        while s.elapsed() < Duration::from_secs(10) {
            if pred(&t.view()) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        false
    }


    use super::super::exchange as xc;
    use std::sync::atomic::AtomicUsize;

    const T: &str = "2026-11-29";

    fn day(n: i64) -> String {
        (crate::inventory::parse_date(T).unwrap() + time::Duration::days(n)).to_string()
    }

    /// Every sealed message one side sends, as it goes out (the wire hook), optionally altered.
    fn tap(log: Arc<Mutex<Vec<String>>>, alter_nth: Option<usize>) -> Wire {
        let n = Arc::new(AtomicUsize::new(0));
        Wire(Arc::new(move |body: &str| {
            let i = n.fetch_add(1, Ordering::SeqCst) + 1;
            let out = if alter_nth == Some(i) {
                let mut c: Vec<char> = body.chars().collect();
                let m = c.len() / 2;
                c[m] = if c[m] == 'A' { 'B' } else { 'A' };
                c.into_iter().collect()
            } else {
                body.to_string()
            };
            log.lock().unwrap().push(out.clone());
            out
        }))
    }

    struct Sitting {
        ha: Handle,
        hb: Handle,
        ta: Arc<Table>,
        tb: Arc<Table>,
    }

    fn hid(d: &Arc<TestDb>) -> String {
        with(d, |c| identity::view(c).unwrap().unwrap().household_id)
    }

    fn sit_down(da: &Arc<TestDb>, db_: &Arc<TestDb>, port: u16, wa: Option<Wire>, wb: Option<Wire>) -> Sitting {
        let (ia, ib) = (hid(da), hid(db_));
        let dir = std::env::temp_dir();
        let (ta, tb) = (Arc::new(Table::new(&ia, &ib, "Jones, Oak Ave.")), Arc::new(Table::new(&ib, &ia, "Smith, Elm St.")));
        let c = |t: &Arc<Table>, w: Option<Wire>| Config { table: Some(t.clone()), wire: w, open_for: Duration::from_secs(20), today: T.into(), ..cfg(Mode::Table, port, &dir) };
        let ha = start(da.clone(), Arc::new(Log::default()), c(&ta, wa)).unwrap();
        let hb = start(db_.clone(), Arc::new(Log::default()), c(&tb, wb)).unwrap();
        assert!(until(&ta, |v| v.phase == "seated") && until(&tb, |v| v.phase == "seated"), "both sat down: {:?} / {:?}", ta.view(), tb.view());
        // Which way they are joined, shown on the card (for the Bluetooth test, 2026-12-01).
        assert_eq!(ta.view().link.as_deref(), Some("Wi-Fi"));
        Sitting { ha, hb, ta, tb }
    }

    fn with<R: Default>(d: &Arc<TestDb>, f: impl Fn(&Connection) -> R) -> R {
        let mut out = R::default();
        d.run(&mut |c| {
            out = f(c);
            Ok(())
        })
        .unwrap();
        out
    }

    /// Place a line from this household (through the same checks as the screen).
    fn put(d: &Arc<TestDb>, t: &Table, input: xc::PutInput) -> String {
        let (item, private) = with(d, |c| Some(xc::place(c, &input, T))).unwrap().unwrap();
        t.set_private(&item.id, private);
        t.send(Msg::Put { item: item.clone() }).unwrap();
        item.id
    }

    /// Propose from one side, accept from the other; both computers keep the record.
    fn agree(s: &Sitting, n: usize, da: &Arc<TestDb>, db_: &Arc<TestDb>, a_heads: &[String], b_heads: &[String]) {
        assert!(until(&s.ta, |v| v.ours.len() + v.theirs.len() == n) && until(&s.tb, |v| v.ours.len() + v.theirs.len() == n), "both tables read the same");
        assert_eq!(s.ta.view().digest(), s.tb.view().digest(), "the same digest on both computers");
        let v = s.ta.view();
        let by = with(da, |c| Some(table::approve(c, &v, a_heads, T))).unwrap().unwrap();
        s.ta.send(Msg::Propose { digest: v.digest(), by }).unwrap();
        assert!(until(&s.tb, |v| v.status == "proposed_by_them"), "{:?}", s.tb.view());
        let vb = s.tb.view();
        let by = with(db_, |c| Some(table::approve(c, &vb, b_heads, T))).unwrap().unwrap();
        s.tb.send(Msg::Accept { digest: vb.proposal.unwrap().digest, by, on: T.into() }).unwrap();
        assert!(until(&s.ta, |v| v.status == "agreed") && until(&s.tb, |v| v.status == "agreed"));
        let (na, nb) = (s.ta.view().agreed.unwrap().number, s.tb.view().agreed.unwrap().number);
        assert_eq!(na, nb, "both screens show the same six-digit number");
        let saved = |d: &Arc<TestDb>| {
            let s = Instant::now();
            while s.elapsed() < Duration::from_secs(5) {
                if with(d, |c| c.query_row("SELECT COUNT(*) FROM exchange WHERE number = ?1", [&na], |r| r.get::<_, i64>(0)).unwrap()) == 1 {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            false
        };
        assert!(saved(da) && saved(db_), "both households keep the agreed record");
    }

    fn hand(d: &Arc<TestDb>, t: &Table, other: &Table, id: &str) {
        with(d, |c| Some(xc::hand_over(c, id, T, T))).unwrap().unwrap();
        t.send(Msg::Handed { id: id.into(), on: T.into() }).unwrap();
        assert!(until(other, |v| v.ours.iter().chain(v.theirs.iter()).any(|p| p.item.id == id && p.handed_on.is_some())));
    }

    type Row = (String, String, String, String, String, Option<String>, String);

    fn ledger_rows(d: &Arc<TestDb>) -> Vec<Row> {
        with(d, |c| {
            c.prepare("SELECT id, direction, kind, what, on_date, return_due, author FROM aid_entry WHERE deleted = 0 ORDER BY id")
                .unwrap()
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))
                .unwrap()
                .collect::<Result<Vec<Row>, _>>()
                .unwrap()
        })
    }

    fn settled(d: &Arc<TestDb>, rows: usize) -> bool {
        let s = Instant::now();
        while s.elapsed() < Duration::from_secs(5) {
            if ledger_rows(d).len() == rows {
                return true;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        false
    }

    /// §11/§12: two live exchanges over the local network (a loan, then a gift); both ledgers match
    /// with no balances; a loan reminds both sides; nothing beyond what was placed crosses.
    #[test]
    fn two_live_exchanges_a_loan_and_a_gift_leave_matching_ledgers() {
        let (a, b) = super::super::tests::paired_pub();
        let (a_heads, b_heads) = (a.2.clone(), b.2.clone());
        // Smith's ladder, kept on a basement shelf; ten cans of beans.
        let home = crate::inventory::create_location(&a.1, None, "Home", "place").unwrap();
        let shelf = crate::inventory::create_location(&a.1, Some(&home), "Basement shelf 3", "storage").unwrap();
        let ladder = crate::inventory::create_entry(
            &a.1,
            &crate::inventory::ProductInput { name: "Extension ladder".into(), category_id: "ca000000-0000-4000-8000-000000000008".into(), ..Default::default() },
            Some(&crate::inventory::LotInput { quantity: 1.0, acquired_on: "2026-01-01".into(), ..Default::default() }),
            &[crate::inventory::Split { location_id: Some(shelf.clone()), quantity: 1.0 }],
        )
        .unwrap();
        let beans = super::super::table_tests::stock(&a.1, "Beans", 1, Some("Canned"), serde_json::json!({ "servings_per_container": 3, "calories": 110 }), 10.0);
        let (da, db_) = (Arc::new(TestDb(Mutex::new(a.1))), Arc::new(TestDb(Mutex::new(b.1))));
        let (id_a, id_b) = (hid(&da), hid(&db_));
        let (wire_a, wire_b) = (Arc::new(Mutex::new(vec![])), Arc::new(Mutex::new(vec![])));
        let port = 47600 + (std::process::id() % 200) as u16;

        // First sitting: Smith lends the ladder for two weeks; Jones will help split firewood.
        let s = sit_down(&da, &db_, port, Some(tap(wire_a.clone(), None)), Some(tap(wire_b.clone(), None)));
        assert!(s.ta.view().news && s.tb.view().news, "news swapped on arrival");
        let loan = put(&da, &s.ta, xc::PutInput { item: table::TableItem { kind: "loan".into(), what: "Extension ladder".into(), quantity: Some(1.0), due: Some(day(14)), ..Default::default() }, product_id: Some(ladder.clone()), reason: None });
        assert!(until(&s.tb, |v| v.theirs.len() == 1), "Jones sees the ladder");
        let help = put(&db_, &s.tb, xc::PutInput { item: table::TableItem { kind: "service".into(), what: "Help split firewood".into(), due: Some(day(3)), ..Default::default() }, product_id: None, reason: None });
        agree(&s, 2, &da, &db_, &a_heads, &b_heads);
        hand(&da, &s.ta, &s.tb, &loan);
        assert_eq!(with(&da, |c| crate::inventory::on_hand(c, &ladder).unwrap() as i64), 0, "lent: out of the count");
        hand(&db_, &s.tb, &s.ta, &help);
        assert!(until(&s.ta, |v| v.status == "completed") && until(&s.tb, |v| v.status == "completed"));
        assert!(settled(&da, 2) && settled(&db_, 2));
        assert_eq!(ledger_rows(&da), ledger_rows(&db_), "both ledgers hold the same entries");
        s.ha.stop();
        s.hb.stop();

        // Second sitting: a gift of beans, under the floor, with the reason recorded at home.
        let s = sit_down(&da, &db_, port + 1, Some(tap(wire_a.clone(), None)), Some(tap(wire_b.clone(), None)));
        let gift = put(&da, &s.ta, xc::PutInput { item: table::TableItem { kind: "good".into(), what: "Beans".into(), quantity: Some(4.0), ..Default::default() }, product_id: Some(beans.clone()), reason: Some("Their pantry flooded".into()) });
        assert!(until(&s.tb, |v| v.theirs.len() == 1));
        agree(&s, 1, &da, &db_, &a_heads, &b_heads);
        hand(&da, &s.ta, &s.tb, &gift);
        assert!(settled(&da, 3) && settled(&db_, 3));
        assert_eq!(ledger_rows(&da), ledger_rows(&db_), "both ledgers still match");
        assert_eq!(with(&da, |c| crate::inventory::on_hand(c, &beans).unwrap() as i64), 6);
        s.ha.stop();
        s.hb.stop();

        // No balances anywhere: the ledger and the record carry none.
        for d in [&da, &db_] {
            let rows = with(d, |c| serde_json::to_string(&super::super::ledger::list(c, None, T).unwrap()).unwrap());
            let ex = with(d, |c| serde_json::to_string(&xc::list(c, None, T).unwrap()).unwrap());
            assert!(!rows.to_lowercase().contains("balance") && !ex.to_lowercase().contains("balance"));
            assert_eq!(with(d, |c| xc::list(c, None, T).unwrap().iter().filter(|e| e.status == "completed").count()), 2);
        }

        // A loan reminds both sides as its date nears.
        let soon = day(10);
        for d in [&da, &db_] {
            let keys = with(d, |c| crate::attention::attention(c, &soon).unwrap().caution.into_iter().map(|a| a.key).collect::<Vec<_>>());
            assert!(keys.iter().any(|k| k == &format!("loan-soon:{loan}")), "{keys:?}");
        }

        // Every sealed message that crossed: nothing beyond what was placed (no location, no
        // inventory ids, nothing about how many are left, not the private reason).
        let opened = |d: &Arc<TestDb>, from: &str, bodies: &Arc<Mutex<Vec<String>>>| -> Vec<String> {
            let all = bodies.lock().unwrap().clone();
            all.iter().map(|b| with(d, |c| serde_json::to_string(&table::open_msg(c, from, 0, b).unwrap().1).unwrap())).collect()
        };
        let all: Vec<String> = opened(&db_, &id_a, &wire_a).into_iter().chain(opened(&da, &id_b, &wire_b)).collect();
        assert!(all.len() >= 10, "{all:?}");
        for m in &all {
            for secret in ["Basement", ladder.as_str(), beans.as_str(), shelf.as_str(), "flooded", "on_hand", "onHand"] {
                assert!(!m.contains(secret), "{secret} crossed the table: {m}");
            }
        }
        assert!(all.iter().any(|m| m.contains("Extension ladder")), "what was placed did cross");
    }

    /// An altered message on the live link is refused, and the Table says so.
    #[test]
    fn an_altered_message_at_the_table_is_refused_and_shown() {
        let (a, b) = super::super::tests::paired_pub();
        let (da, db_) = (Arc::new(TestDb(Mutex::new(a.1))), Arc::new(TestDb(Mutex::new(b.1))));
        let port = 47850 + (std::process::id() % 100) as u16;
        // Smith's first message is the prepared lists; the second is altered on the way.
        let s = sit_down(&da, &db_, port, Some(tap(Arc::new(Mutex::new(vec![])), Some(2))), None);
        s.ta.send(Msg::Say { text: "Ten gallons of water".into() }).unwrap();
        assert!(until(&s.tb, |v| v.note.as_deref().is_some_and(|n| n.contains("refused"))), "{:?}", s.tb.view());
        assert!(!s.tb.view().said.iter().any(|x| x.text.contains("Ten gallons")), "nothing in it was applied");
        s.ha.stop();
        s.hb.stop();
    }

    /// The second laptop (author, 2026-12-01): its own Wi-Fi adapter came back on beside the USB one.
    /// The app only tells; the words name what changed and where to check.
    #[test]
    fn a_change_of_adapter_is_told_plainly_and_more_than_one_gets_a_reminder() {
        let set = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<BTreeSet<String>>();
        assert_eq!(adapter_note(&set(&["Wi-Fi 2"]), &set(&["Wi-Fi 2"])), None);
        let n = adapter_note(&set(&["Wi-Fi 2"]), &set(&["Wi-Fi", "Wi-Fi 2"])).unwrap();
        assert!(n.starts_with("Your network changed while this window was open: \"Wi-Fi\" connected."), "{n}");
        assert!(n.contains("Adjuvandum does not change network, Wi-Fi or Bluetooth settings"));
        assert!(n.contains("Settings › Network & internet"));
        let n = adapter_note(&set(&["Wi-Fi 2"]), &set(&["Wi-Fi"])).unwrap();
        assert!(n.contains("\"Wi-Fi\" connected, and \"Wi-Fi 2\" disconnected"), "{n}");
        let n = adapter_note(&set(&["Ethernet", "Wi-Fi"]), &set(&["Ethernet", "Wi-Fi"])).unwrap();
        assert!(n.starts_with("This computer has more than one network adapter connected (\"Ethernet\", \"Wi-Fi\")."), "{n}");
    }

    /// A promise to every household that installs it (author, 2026-12-01): Adjuvandum never changes
    /// network adapters, Wi-Fi, Bluetooth or other system settings, and runs no system commands. Any
    /// code that could is refused here. (The words are split so this test does not find itself.)
    /// One exception, exactly as written (author, 2026-12-04): About's "Buy me a coffee" hands one fixed
    /// address to the web browser (commands::open_donation_page). It changes no setting; any other
    /// launch of a program, or a change to that one, fails here.
    #[test]
    fn the_app_never_changes_network_or_system_settings() {
        let allowed = format!("std::process::{}{}(\"rundll32.exe\")\n            .args([\"url.dll,FileProtocolHandler\", DONATION_PAGE])", "Command", "::new");
        let banned: Vec<String> = [
            ["net", "sh"], ["power", "shell"], ["Command", "::new"], ["SetState", "Async"], ["RequestAccess", "Async"],
            ["Wlan", "SetInterface"], ["Wlan", "Connect"], ["Wlan", "Disconnect"], ["Devices::", "WiFi"], ["Devices_", "WiFi"],
            ["SetupDi", "SetClassInstallParams"], ["CM_", "Disable_DevNode"], ["CM_", "Enable_DevNode"], ["Tether", "ing"],
            ["Hosted", "Network"], ["Shell", "Execute"], ["Network", "Operators"],
        ]
        .iter()
        .map(|[a, b]| format!("{a}{b}"))
        .collect();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = vec![root.join("Cargo.toml")];
        let mut dirs = vec![root.join("src")];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    dirs.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files.push(p);
                }
            }
        }
        let mut found = vec![];
        for f in &files {
            let mut text = std::fs::read_to_string(f).unwrap().replace("\r\n", "\n");
            if f.ends_with("commands/mod.rs") || f.ends_with("commands\\mod.rs") {
                assert_eq!(text.matches(allowed.as_str()).count(), 1, "the donation link opens the browser exactly as written");
                text = text.replace(allowed.as_str(), "");
            }
            for b in &banned {
                if text.contains(b.as_str()) {
                    found.push(format!("{}: {b}", f.display()));
                }
            }
        }
        assert!(found.is_empty(), "Code that could change system settings: {found:?}");
        assert!(files.len() > 50, "the source was found");
    }

    /// Seats (author, 2026-11-30 and 2026-12-01): three households at one Fellowship table on the local
    /// network. Every computer connects to every other; each pair has its own sealed table, so what one
    /// pair lays down never shows at another pair's; "We'll go" reaches every household seated.
    #[test]
    fn three_households_sit_at_one_table_each_pair_on_its_own() {
        let hs = super::super::tests::three_pub();
        let mut keep = vec![];
        let dbs: Vec<Arc<TestDb>> = hs.into_iter().map(|h| { keep.push(h.0); Arc::new(TestDb(Mutex::new(h.1))) }).collect();
        let ids: Vec<String> = dbs.iter().map(hid).collect();
        let dir = std::env::temp_dir();
        let port = 47300 + (std::process::id() % 150) as u16;
        let seats: Vec<Arc<table::Seats>> = (0..3)
            .map(|i| {
                let others: Vec<String> = (0..3).filter(|j| *j != i).map(|j| ids[j].clone()).collect();
                let s = Arc::new(table::Seats::new(&ids[i], "fellowship", others.clone()));
                for o in &others {
                    s.seat(o, "neighbor").unwrap();
                }
                s
            })
            .collect();
        let handles: Vec<Handle> = (0..3)
            .map(|i| start(dbs[i].clone(), Arc::new(Log::default()), Config { seats: Some(seats[i].clone()), open_for: Duration::from_secs(40), today: T.into(), ..cfg(Mode::Table, port, &dir) }).unwrap())
            .collect();
        let all_seated = || seats.iter().all(|s| s.seated().len() == 2);
        let s0 = Instant::now();
        while !all_seated() && s0.elapsed() < Duration::from_secs(25) {
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(all_seated(), "every household sat with both others: {:?}", seats.iter().map(|s| s.all().iter().map(|t| t.view().phase).collect::<Vec<_>>()).collect::<Vec<_>>());
        // Smith lays something on the Smith-Jones table only.
        let (s_j, j_s, s_b, b_s) = (seats[0].get(&ids[1]).unwrap(), seats[1].get(&ids[0]).unwrap(), seats[0].get(&ids[2]).unwrap(), seats[2].get(&ids[0]).unwrap());
        let item = table::TableItem { id: "ladder".into(), kind: "good".into(), what: "Ladder".into(), quantity: Some(1.0), ..Default::default() };
        s_j.send(Msg::Put { item }).unwrap();
        assert!(until(&j_s, |v| v.theirs.len() == 1), "Jones sees it");
        std::thread::sleep(Duration::from_millis(500));
        assert!(s_b.view().ours.is_empty() && b_s.view().theirs.is_empty(), "Brown never sees the Smith-Jones table");
        // Each pair has its own record: different digests.
        assert_ne!(s_j.view().digest(), s_b.view().digest());
        // Smith will go to report the outage: said at both tables.
        for t in seats[0].seated() {
            t.send(Msg::Goes { errand: "Report the outage".into(), by: "Smith".into(), going: true }).unwrap();
        }
        assert!(until(&j_s, |v| v.goes.iter().any(|g| g.side == "theirs" && g.errand == "Report the outage")));
        assert!(until(&b_s, |v| v.goes.iter().any(|g| g.side == "theirs" && g.by == "Smith")));
        // Focus chooses whose table the commands act on.
        seats[0].focus(&ids[2]).unwrap();
        assert_eq!(seats[0].focused().unwrap().peer_id, ids[2]);
        assert!(seats[0].focus("NOT-HERE").is_err());
        for h in handles {
            h.stop();
        }
    }
}
