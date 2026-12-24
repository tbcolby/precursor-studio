//! The engine, shared by the app and whoever has a loudspeaker. Knows nothing of
//! the audio chip, so that the app can be built where there is none.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};

use num_traits::ToPrimitive;
use studio_core::engine::Engine;
use studio_core::feed::{Feed, Report};
use xous::Message;

#[derive(num_derive::FromPrimitive, num_derive::ToPrimitive)]
pub enum Op {
    /// The codec has room.
    Room = 0,
    /// The engine has something to play.
    Wake,
    /// The app is left: switch the codec off when it is quiet.
    Rest,
}

/// The engine, shared by the screen and the thread that feeds the codec.
#[derive(Clone)]
pub struct Player {
    engine: Arc<Mutex<Engine>>,
    /// Goes up whenever somebody takes samples.
    fed: Arc<AtomicU32>,
    /// Samples worked out but not heard yet.
    late: Arc<AtomicUsize>,
    /// How the codec is kept fed. Nobody uses it where there is none.
    feed: Arc<Mutex<Feed>>,
    /// There is no loudspeaker to feed.
    silent: Arc<AtomicBool>,
    /// Somebody else uses the engine: nothing is heard meanwhile.
    lent: Arc<AtomicBool>,
}

impl Player {
    pub fn new(engine: Engine) -> Self {
        Self { engine: Arc::new(Mutex::new(engine)), fed: Arc::default(), late: Arc::default(), feed: Arc::default(), silent: Arc::default(), lent: Arc::default() }
    }

    /// The engine is only numbers: it is fine even if somebody panicked holding it.
    pub fn engine(&self) -> MutexGuard<'_, Engine> { self.engine.lock().unwrap_or_else(|e| e.into_inner()) }

    pub fn feed(&self) -> MutexGuard<'_, Feed> { self.feed.lock().unwrap_or_else(|e| e.into_inner()) }

    pub fn report(&self) -> Report { self.feed().report() }

    pub fn render(&self, out: &mut [i16]) {
        // Asked while the engine is held, so that nobody else takes a sample.
        let mut e = self.engine();
        if self.lent() { out.fill(0) } else { e.render(out) }
        drop(e);
        self.fed.fetch_add(1, SeqCst);
    }

    pub fn fed(&self) -> u32 { self.fed.load(SeqCst) }

    /// Lend the engine to a sound file, or have it back.
    pub fn lend(&self, on: bool) {
        let _held = self.engine();
        self.lent.store(on, SeqCst);
    }

    pub fn lent(&self) -> bool { self.lent.load(SeqCst) }

    /// Nothing to hear, now or soon.
    pub fn quiet(&self) -> bool { self.engine().quiet() || self.lent() }

    pub fn late(&self) -> usize { self.late.load(SeqCst) }

    pub fn silent(&self) -> bool { self.silent.load(SeqCst) }

    /// Samples given out and not heard yet, from now on.
    pub fn set_late(&self, samples: usize) { self.late.store(samples, SeqCst); }

    /// There turned out to be no loudspeaker.
    pub fn give_up(&self) { self.silent.store(true, SeqCst); }
}

/// Tells the sound thread what to do.
pub struct Sound {
    cid: xous::CID,
}

impl Sound {
    /// `cid` leads to a server that understands [`Op`].
    pub fn new(cid: xous::CID) -> Self { Self { cid } }

    pub fn wake(&self) { self.send(Op::Wake); }

    pub fn rest(&self) { self.send(Op::Rest); }

    fn send(&self, op: Op) {
        // If the thread is behind, it has been told already.
        xous::try_send_message(self.cid, Message::new_scalar(op.to_usize().unwrap(), 0, 0, 0, 0)).ok();
    }
}
