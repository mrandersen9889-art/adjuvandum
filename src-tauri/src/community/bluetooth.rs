//! Bluetooth under the same buttons as Wi-Fi (author, 2026-11-30: "settle the window first, then do
//! Bluetooth integration"). Windows' own RFCOMM (a direct, app-to-app Bluetooth connection).
//!
//! ```text
//!  Meet nearby / Go to the Table opens
//!    ├─ is Bluetooth on? read only; if off, say so (never switch it on: the household does)
//!    ├─ advertise the Adjuvandum service on this computer   (only while the window is open)
//!    ├─ every few seconds: look among the computers PAIRED IN WINDOWS for that service, and call it
//!    └─ a call in or out ─► the same sealed exchange as over Wi-Fi (nearby::Link)
//!  the window closes or three minutes pass ─► stop advertising, stop looking
//! ```
//!
//! Pairing in Windows (Settings › Bluetooth & devices › Add device) is needed once: Windows shows
//! the same code on both screens. The household's six words still prove which household is which.
//!
//! Finding the other computer (fixed after the first two-laptop test, 2026-12-01): Windows keeps a
//! list of each paired device's services, made when it was paired. Adjuvandum was not open then, so
//! that list never named it, and a cached search found nothing. So each look asks every paired
//! *computer* afresh (uncached) whether it offers Adjuvandum's service now, and says plainly what it
//! found, instead of waiting in silence.

use super::nearby::Link;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;
use windows::core::{GUID, HSTRING};
use windows::Devices::Bluetooth::Rfcomm::{RfcommServiceId, RfcommServiceProvider};
use windows::Devices::Bluetooth::{BluetoothCacheMode, BluetoothDevice, BluetoothMajorClass};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Devices::Radios::{Radio, RadioKind, RadioState};
use windows::Foundation::TypedEventHandler;
use windows_future::{AsyncOperationCompletedHandler, AsyncStatus};
use windows::Networking::Sockets::{SocketProtectionLevel, StreamSocket, StreamSocketListener, StreamSocketListenerConnectionReceivedEventArgs};
use windows::Storage::Streams::{DataReader, DataWriter, InputStreamOptions};

/// Adjuvandum's own RFCOMM service (a fixed, random UUID: only this app advertises it).
pub const SERVICE: GUID = GUID::from_u128(0x6a1d_7f3e_2b4c_4d8a_9e15_0c3b_a7d4_e921);
/// How often to look for the other computer while the window is open.
const LOOK_EVERY: Duration = Duration::from_secs(8);
const IO_TIMEOUT: Duration = Duration::from_secs(20);

fn err(e: windows::core::Error) -> std::io::Error {
    std::io::Error::other(e.message().to_string())
}

/// What Windows says of the Bluetooth radio. Never changed here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BtState {
    On,
    Off,
    None,
}

pub fn state() -> BtState {
    let Ok(op) = Radio::GetRadiosAsync() else { return BtState::None };
    let Ok(radios) = op.join() else { return BtState::None };
    let mut seen = false;
    for r in radios {
        if r.Kind().ok() == Some(RadioKind::Bluetooth) {
            seen = true;
            if r.State().ok() == Some(RadioState::On) {
                return BtState::On;
            }
        }
    }
    if seen { BtState::Off } else { BtState::None }
}

/// A Bluetooth connection as a two-way byte stream.
pub struct BtLink {
    sock: StreamSocket,
    reader: DataReader,
    writer: DataWriter,
}

impl BtLink {
    fn new(sock: StreamSocket) -> std::io::Result<BtLink> {
        let reader = DataReader::CreateDataReader(&sock.InputStream().map_err(err)?).map_err(err)?;
        reader.SetInputStreamOptions(InputStreamOptions::Partial).map_err(err)?;
        let writer = DataWriter::CreateDataWriter(&sock.OutputStream().map_err(err)?).map_err(err)?;
        Ok(BtLink { sock, reader, writer })
    }
}

impl Read for BtLink {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let buffered = self.reader.UnconsumedBufferLength().map_err(err)? as usize;
        if buffered == 0 {
            // Wait for bytes without spinning: the completion handler wakes us, or the timeout does.
            let op = self.reader.LoadAsync(buf.len() as u32).map_err(err)?;
            let (tx, rx) = channel();
            op.SetCompleted(&AsyncOperationCompletedHandler::new(move |_, status: AsyncStatus| {
                let _ = tx.send(status);
                Ok(())
            }))
            .map_err(err)?;
            match rx.recv_timeout(IO_TIMEOUT) {
                Ok(AsyncStatus::Completed) => {}
                Ok(_) => return Err(std::io::Error::new(std::io::ErrorKind::ConnectionAborted, "the Bluetooth connection ended")),
                Err(_) => {
                    let _ = op.Cancel();
                    return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "no answer over Bluetooth"));
                }
            }
            if op.GetResults().map_err(err)? == 0 {
                return Ok(0); // the other side closed
            }
        }
        let n = (self.reader.UnconsumedBufferLength().map_err(err)? as usize).min(buf.len());
        self.reader.ReadBytes(&mut buf[..n]).map_err(err)?;
        Ok(n)
    }
}

impl Write for BtLink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.writer.WriteBytes(buf).map_err(err)?;
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.writer.StoreAsync().map_err(err)?.join().map_err(err)?;
        Ok(())
    }
}

impl Link for BtLink {
    fn split(&self) -> std::io::Result<Box<dyn Link>> {
        Ok(Box::new(BtLink::new(self.sock.clone())?))
    }
    fn close(&self) {
        let _ = self.sock.Close();
    }
    fn kind(&self) -> &'static str {
        "Bluetooth"
    }
}

// WinRT objects here are agile (usable from any thread).
unsafe impl Send for BtLink {}

/// While the window is open: advertise our service, and look for paired computers offering it.
/// Connections, in or out, arrive on the receiver. Stops when `stop` is set.
pub struct Search {
    pub links: Receiver<Box<dyn Link>>,
    pub problems: Receiver<String>,
}

pub fn search(stop: Arc<AtomicBool>) -> Search {
    let (tx, links) = channel::<Box<dyn Link>>();
    let (ptx, problems) = channel::<String>();
    std::thread::spawn(move || {
        if let Err(e) = run(&stop, &tx, &ptx) {
            let _ = ptx.send(format!("Bluetooth could not be used: {}. Wi-Fi still works.", e.message()));
        }
    });
    Search { links, problems }
}

fn run(stop: &AtomicBool, tx: &Sender<Box<dyn Link>>, ptx: &Sender<String>) -> windows::core::Result<()> {
    match state() {
        BtState::On => {}
        BtState::Off => {
            let _ = ptx.send("Bluetooth is off on this computer. To use it, turn it on in Windows (the Bluetooth button in quick settings); Adjuvandum never switches it on itself. Wi-Fi still works.".into());
            return Ok(());
        }
        BtState::None => return Ok(()), // no Bluetooth here: Wi-Fi only, nothing to say
    }
    let id = RfcommServiceId::FromUuid(SERVICE)?;
    // Listen and advertise.
    let provider = RfcommServiceProvider::CreateAsync(&id)?.join()?;
    let listener = StreamSocketListener::new()?;
    let tx_in = tx.clone();
    listener.ConnectionReceived(&TypedEventHandler::new(move |_, args: windows::core::Ref<StreamSocketListenerConnectionReceivedEventArgs>| {
        if let Some(a) = args.as_ref() {
            if let Ok(link) = BtLink::new(a.Socket()?) {
                let _ = tx_in.send(Box::new(link));
            }
        }
        Ok(())
    }))?;
    listener.BindServiceNameWithProtectionLevelAsync(&provider.ServiceId()?.AsString()?, SocketProtectionLevel::BluetoothEncryptionAllowNullAuthentication)?.join()?;
    provider.StartAdvertising(&listener)?;
    // Look among the computers paired in Windows, every few seconds, until stopped: ask each one
    // afresh whether Adjuvandum is open there, and call it if so.
    let paired: HSTRING = BluetoothDevice::GetDeviceSelectorFromPairingState(true)?;
    let mut called: std::collections::BTreeSet<String> = Default::default();
    let mut told_none = false;
    let mut told_quiet: std::collections::BTreeSet<String> = Default::default();
    let mut looks = 0u32;
    while !stop.load(Ordering::SeqCst) {
        looks += 1;
        let mut computers = 0;
        if let Ok(devices) = DeviceInformation::FindAllAsyncAqsFilter(&paired).and_then(|op| op.join()) {
            for d in devices {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(did) = d.Id() else { continue };
                let Ok(dev) = BluetoothDevice::FromIdAsync(&did).and_then(|op| op.join()) else { continue };
                // Only computers: headphones and mice are never asked.
                if dev.ClassOfDevice().and_then(|c| c.MajorClass()).ok() != Some(BluetoothMajorClass::Computer) {
                    continue;
                }
                computers += 1;
                let name = dev.Name().map(|n| n.to_string()).unwrap_or_else(|_| "the other computer".into());
                if called.contains(&did.to_string()) {
                    continue;
                }
                let services = dev.GetRfcommServicesForIdWithCacheModeAsync(&id, BluetoothCacheMode::Uncached).and_then(|op| op.join()).and_then(|r| r.Services());
                let Some(service) = services.ok().and_then(|v| v.GetAt(0).ok()) else {
                    // Paired and asked, but Adjuvandum is not open there (or it is out of reach).
                    if looks >= 3 && told_quiet.insert(name.clone()) {
                        let _ = ptx.send(format!("{name} is paired by Bluetooth but not answering yet. Check that Adjuvandum is open there at Go to the Table, that its Bluetooth is on, and that the two are within about 30 feet. Still trying."));
                    }
                    continue;
                };
                let sock = StreamSocket::new()?;
                if sock.ConnectAsync(&service.ConnectionHostName()?, &service.ConnectionServiceName()?).and_then(|op| op.join()).is_ok() {
                    called.insert(did.to_string());
                    if let Ok(link) = BtLink::new(sock) {
                        let _ = tx.send(Box::new(link));
                    }
                }
            }
        }
        if computers == 0 && !told_none {
            told_none = true;
            let _ = ptx.send("No computer is paired with this one by Bluetooth. To use Bluetooth, pair the two laptops once in Windows (Settings › Bluetooth & devices › Add device); see the Village Guide. Still looking on Wi-Fi.".into());
        }
        // Sleep in short steps so a stop is noticed quickly.
        for _ in 0..(LOOK_EVERY.as_millis() / 250) {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    provider.StopAdvertising()?;
    listener.Close()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On this computer, by hand: cargo test bluetooth -- --ignored --nocapture
    /// Reads whether Bluetooth is on (never changes it), then advertises and looks for 3 seconds.
    #[test]
    #[ignore]
    fn bluetooth_starts_and_stops_on_this_computer() {
        let s = state();
        eprintln!("Bluetooth here: {s:?}");
        let stop = Arc::new(AtomicBool::new(false));
        let found = search(stop.clone());
        std::thread::sleep(Duration::from_secs(3));
        stop.store(true, Ordering::SeqCst);
        std::thread::sleep(Duration::from_secs(1));
        for p in found.problems.try_iter() {
            eprintln!("said: {p}");
        }
        eprintln!("connections: {}", found.links.try_iter().count());
    }
}
