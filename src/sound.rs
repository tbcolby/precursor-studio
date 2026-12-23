//! From the engine to the loudspeaker.
//!
//! The codec server plays blocks of 256 samples, 32 ms each, and holds up to 15.
//! It calls back whenever fewer than six wait. A thread of our own keeps a few
//! ready, so that drawing or saving never makes the music stop. Where there is
//! no codec (hosted mode, a web page) nothing is fed, and the app moves the
//! music along by itself without a sound.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};

use codec::{Codec, FrameRing, VolumeOps, FIFO_DEPTH};
use num_traits::{FromPrimitive, ToPrimitive};
use studio_core::engine::Engine;
use xous::Message;

/// Blocks kept ready: 190 ms. The codec asks again when one of them is gone.
const READY: usize = 6;
/// Of the codec's 16 places one always stays empty.
const PLACES: usize = 15;

#[derive(num_derive::FromPrimitive, num_derive::ToPrimitive)]
enum Op {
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
    /// There is no loudspeaker to feed.
    silent: Arc<AtomicBool>,
}

impl Player {
    pub fn new(engine: Engine) -> Self {
        Self { engine: Arc::new(Mutex::new(engine)), fed: Arc::default(), late: Arc::default(), silent: Arc::default() }
    }

    /// The engine is only numbers: it is fine even if somebody panicked holding it.
    pub fn engine(&self) -> MutexGuard<'_, Engine> { self.engine.lock().unwrap_or_else(|e| e.into_inner()) }

    pub fn render(&self, out: &mut [i16]) {
        self.engine().render(out);
        self.fed.fetch_add(1, SeqCst);
    }

    pub fn fed(&self) -> u32 { self.fed.load(SeqCst) }

    pub fn late(&self) -> usize { self.late.load(SeqCst) }

    pub fn silent(&self) -> bool { self.silent.load(SeqCst) }
}

/// Tells the sound thread what to do.
pub struct Sound {
    cid: xous::CID,
}

impl Sound {
    pub fn start(player: Player) -> Self {
        let sid = xous::create_server().expect("sound: no server");
        let cid = xous::connect(sid).expect("sound: no connection");
        // A ring of frames is 16 KB and is copied by value on its way.
        std::thread::Builder::new().stack_size(128 * 1024).spawn(move || feed(sid, cid, &player)).expect("sound: no thread");
        Self { cid }
    }

    pub fn wake(&self) { self.send(Op::Wake); }

    pub fn rest(&self) { self.send(Op::Rest); }

    fn send(&self, op: Op) {
        // If the thread is behind, it has been told already.
        xous::try_send_message(self.cid, Message::new_scalar(op.to_usize().unwrap(), 0, 0, 0, 0)).ok();
    }
}

fn feed(sid: xous::SID, cid: xous::CID, player: &Player) {
    let (Ok(xns), Ok(tt)) = (xous_names::XousNames::new(), ticktimer_server::Ticktimer::new()) else {
        player.silent.store(true, SeqCst);
        return;
    };
    let Ok(mut codec) = Codec::new(&xns) else {
        player.silent.store(true, SeqCst);
        return;
    };
    let mut ring = FrameRing::new();
    let (mut hooked, mut set_up, mut running, mut rest) = (false, false, false, false);
    loop {
        let Ok(msg) = xous::receive_message(sid) else { continue };
        match FromPrimitive::from_usize(msg.body.id()) {
            Some(Op::Wake) => {
                rest = false;
                if running || player.silent() || player.engine().quiet() {
                    continue;
                }
                if !set_up {
                    hooked = hooked || codec.hook_frame_callback(Op::Room.to_u32().unwrap(), cid).is_ok();
                    set_up = hooked && codec.setup_8k_stream().is_ok();
                    tt.sleep_ms(50).ok();
                    codec.set_speaker_volume(VolumeOps::RestoreDefault, None).ok();
                    codec.set_headphone_volume(VolumeOps::RestoreDefault, None).ok();
                }
                codec.resume().ok();
                running = codec.is_running().unwrap_or(false);
                if !running {
                    log::info!("no sound here: the codec doesn't run");
                    player.silent.store(true, SeqCst);
                    continue;
                }
                fill(&mut codec, &mut ring, player);
            }
            Some(Op::Room) if running => {
                if player.engine().quiet() {
                    codec.abort().ok();
                    running = false;
                    player.late.store(0, SeqCst);
                    if rest {
                        codec.power_off().ok();
                        set_up = false;
                    }
                } else {
                    fill(&mut codec, &mut ring, player);
                }
            }
            Some(Op::Rest) => {
                rest = true;
                if !running && set_up {
                    codec.power_off().ok();
                    set_up = false;
                }
            }
            _ => {}
        }
    }
}

/// Bring the number of waiting blocks up to [`READY`].
fn fill(codec: &mut Codec, ring: &mut FrameRing, player: &Player) {
    // Asked anew: calls may have piled up while we were busy.
    let Ok((free, _)) = codec.free_frames() else { return };
    let waiting = PLACES.saturating_sub(free);
    if waiting >= READY {
        return;
    }
    ring.clear();
    for _ in waiting..READY {
        let mut samples = [0i16; FIFO_DEPTH];
        player.render(&mut samples);
        // The same on both sides.
        let frame = samples.map(|s| s as u16 as u32 * 0x1_0001);
        ring.nq_frame(frame).ok();
    }
    codec.swap_frames(ring).ok();
    // What comes back is the microphone. Nobody wants that.
    ring.clear();
    player.late.store((READY + 1) * FIFO_DEPTH, SeqCst);
}
