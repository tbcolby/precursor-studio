//! From the engine to the loudspeaker.
//!
//! The codec server plays blocks of 256 samples, 32 ms each, and holds up to 15.
//! It calls back whenever fewer than six wait. A thread of our own keeps a few
//! ready (`studio_core::feed` says how many), so that drawing or saving never
//! makes the music stop. Where there is
//! no codec (hosted mode, a web page) nothing is fed, and the app moves the
//! music along by itself without a sound.

use codec::{Codec, FrameRing, VolumeOps, FIFO_DEPTH};
use num_traits::{FromPrimitive, ToPrimitive};

use crate::player::{Op, Player, Sound};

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
                if running || player.silent() || player.quiet() {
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
                player.feed().begin(tt.elapsed_ms());
                fill(&mut codec, &mut ring, player, &tt);
            }
            Some(Op::Room) if running => {
                if player.quiet() {
                    codec.abort().ok();
                    running = false;
                    player.set_late(0);
                    if rest {
                        codec.power_off().ok();
                        set_up = false;
                    }
                } else {
                    fill(&mut codec, &mut ring, player, &tt);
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

/// Hand over blocks until as many wait as the feed wants. One at a time: while
/// one is worked out the others are played.
fn fill(codec: &mut Codec, ring: &mut FrameRing, player: &Player, tt: &ticktimer_server::Ticktimer) {
    // Never more than there are places, however slow it goes.
    for _ in 0..PLACES {
        // Asked anew: calls may have piled up while we were busy.
        let Ok((free, _)) = codec.free_frames() else { return };
        if !player.feed().wants(PLACES.saturating_sub(free), tt.elapsed_ms()) {
            return;
        }
        let mut samples = [0i16; FIFO_DEPTH];
        player.render(&mut samples);
        // Only the pointers: wiping its 16 KB each time was a tenth of all the work.
        ring.reset_ptrs();
        // The same on both sides.
        ring.nq_frame(samples.map(|s| s as u16 as u32 * 0x1_0001)).ok();
        let left = PLACES.saturating_sub(codec.free_frames().map_or(PLACES, |f| f.0));
        let mut feed = player.feed();
        feed.gives(left, tt.elapsed_ms());
        player.set_late(feed.late());
        drop(feed);
        codec.swap_frames(ring).ok();
        // What comes back is the microphone. It is only looked at while a
        // recording waits for it.
        while let Some(frame) = ring.dq_frame() {
            if player.engine().listening() {
                player.engine().hear(&frame.map(|s| (s >> 16) as i16));
            }
        }
    }
}
