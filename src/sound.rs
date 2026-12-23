//! From the engine to the loudspeaker.
//!
//! The codec server plays blocks of 256 samples, 32 ms each, and holds up to 15.
//! It calls back whenever fewer than six wait. A thread of our own keeps a few
//! ready, so that drawing or saving never makes the music stop. Where there is
//! no codec (hosted mode, a web page) nothing is fed, and the app moves the
//! music along by itself without a sound.

use codec::{Codec, FrameRing, VolumeOps, FIFO_DEPTH};
use num_traits::{FromPrimitive, ToPrimitive};

use crate::player::{Op, Player, Sound};

/// Blocks kept ready: 190 ms. The codec asks again when one of them is gone.
const READY: usize = 6;
/// Of the codec's 16 places one always stays empty.
const PLACES: usize = 15;

/// Start the thread. It ends with the app.
pub fn start(player: Player) -> Sound {
    let sid = xous::create_server().expect("sound: no server");
    let cid = xous::connect(sid).expect("sound: no connection");
    // A ring of frames is 16 KB and is copied by value on its way.
    std::thread::Builder::new().stack_size(128 * 1024).spawn(move || feed(sid, cid, &player)).expect("sound: no thread");
    Sound::new(cid)
}

fn feed(sid: xous::SID, cid: xous::CID, player: &Player) {
    let (Ok(xns), Ok(tt)) = (xous_names::XousNames::new(), ticktimer_server::Ticktimer::new()) else {
        player.give_up();
        return;
    };
    let Ok(mut codec) = Codec::new(&xns) else {
        player.give_up();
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
                    player.give_up();
                    continue;
                }
                fill(&mut codec, &mut ring, player);
            }
            Some(Op::Room) if running => {
                if player.engine().quiet() {
                    codec.abort().ok();
                    running = false;
                    player.set_late(0);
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
    player.set_late((READY + 1) * FIFO_DEPTH);
}
