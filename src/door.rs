//! The door to the network: a thread that answers one caller at a time, only
//! while the page that opened it is on the screen. What it says is in the core.

use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use studio_core::away::{self, Goods, House, Line, News};
use studio_core::engine::Engine;
use studio_core::song::Song;

use crate::player::Player;

const MOMENT: Duration = Duration::from_millis(100);
/// Somebody who says nothing for this long is let go.
const PATIENCE: Duration = Duration::from_secs(4);
/// Somebody who takes nothing for this long, too.
const SLOW: Duration = Duration::from_secs(20);

pub struct Door {
    stop: Arc<AtomicBool>,
    news: Receiver<News>,
}

/// The way to the network service, made when the door is first opened and kept from
/// then on. The standard library's sockets use the same connection, and dropping the
/// last manager cuts it for good: nobody would get in any more.
#[derive(Default)]
pub struct Network(#[cfg(target_os = "xous")] Option<net::NetManager>);

impl Network {
    /// This device's own address. On a computer only that computer.
    fn ip(&mut self) -> Option<Ipv4Addr> {
        #[cfg(target_os = "xous")]
        return self.0.get_or_insert_with(net::NetManager::new).get_ipv4_config().map(|c| Ipv4Addr::from(c.addr)).filter(|ip| !ip.is_unspecified());
        #[cfg(not(target_os = "xous"))]
        Some(Ipv4Addr::LOCALHOST)
    }
}

impl Door {
    /// Open it. Says at which address, or why not.
    pub fn open(network: &mut Network, song: Song, player: Player) -> Result<(Self, String), String> {
        let ip = network.ip().ok_or("Not on a network. Join one from the main menu first.")?;
        let at = if cfg!(target_os = "xous") { Ipv4Addr::UNSPECIFIED } else { ip };
        if cfg!(target_family = "wasm") {
            return Err("A web page can't open a door. On a Precursor this does.".into());
        }
        let bind = || TcpListener::bind((at, away::PORT));
        // The one before may need a moment to let go.
        let listener = bind().or_else(|_| {
            std::thread::sleep(3 * MOMENT);
            bind()
        });
        let listener = listener.ok().filter(|l| l.set_nonblocking(true).is_ok()).ok_or("The network can't be used now. Try again.")?;
        let word = away::word(chance().ok_or("No random numbers just now. Try again.")?);
        let address = away::address(ip.octets(), &word);
        let stop = Arc::new(AtomicBool::new(false));
        let (tell, news) = sync_channel(16);
        let flag = stop.clone();
        let goods = Goods::new(song, word);
        std::thread::Builder::new()
            .stack_size(128 * 1024)
            .spawn(move || wait(&listener, &goods, &mut Inside { player, tell, stop: flag }))
            .map_err(|_| "No room for that now. Try again.".to_string())?;
        Ok((Self { stop, news }, address))
    }

    pub fn news(&self) -> Option<News> { self.news.try_recv().ok() }
}

impl Drop for Door {
    fn drop(&mut self) { self.stop.store(true, SeqCst); }
}

/// From the device's own generator.
fn chance() -> Option<[u8; 7]> {
    let trng = trng::Trng::new(&xous_names::XousNames::new().ok()?).ok()?;
    let (a, b) = (trng.get_u32().ok()?.to_le_bytes(), trng.get_u32().ok()?.to_le_bytes());
    Some([a[0], a[1], a[2], a[3], b[0], b[1], b[2]])
}

fn wait(listener: &TcpListener, goods: &Goods, house: &mut Inside) {
    while !house.stop.load(SeqCst) {
        match listener.accept() {
            Ok((s, _)) => {
                s.set_nonblocking(false).ok();
                s.set_read_timeout(Some(MOMENT)).ok();
                s.set_write_timeout(Some(SLOW)).ok();
                goods.serve(&mut Wire { stream: s, stop: house.stop.clone() }, house);
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(MOMENT),
            Err(e) => {
                log::warn!("at the door: {:?}", e.kind());
                std::thread::sleep(5 * MOMENT);
            }
        }
    }
}

struct Wire {
    stream: TcpStream,
    stop: Arc<AtomicBool>,
}

impl Line for Wire {
    fn read(&mut self, into: &mut [u8]) -> Option<usize> {
        let since = Instant::now();
        while !self.stop.load(SeqCst) && since.elapsed() < PATIENCE {
            match self.stream.read(into) {
                Ok(n) => return Some(n),
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {}
                Err(_) => return None,
            }
        }
        None
    }

    fn write(&mut self, bytes: &[u8]) -> bool { !self.stop.load(SeqCst) && self.stream.write_all(bytes).is_ok() }
}

struct Inside {
    player: Player,
    tell: SyncSender<News>,
    stop: Arc<AtomicBool>,
}

impl House for Inside {
    fn lend(&mut self, on: bool) { self.player.lend(on); }

    fn with(&mut self, f: &mut dyn FnMut(&mut Engine)) { f(&mut self.player.engine()); }

    fn tell(&mut self, n: News) {
        match n {
            // Must arrive, whoever is slow.
            News::Came(_) => drop(self.tell.send(n)),
            // The next one says it better.
            _ => drop(self.tell.try_send(n)),
        }
    }
}
