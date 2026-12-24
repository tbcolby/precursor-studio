//! Write the songs that come with it as sound files, to look at or listen to on a computer:
//! `cargo run --release --example wav -- FOLDER`, and with `stems` after it
//! every track by itself as well.
use std::io::Write;

use studio_core::engine::{Engine, From};
use studio_core::song::{Song, TRACKS, TRACK_NAMES};
use studio_core::songs::SONGS;

fn render(song: &Song, mutes: u8) -> Vec<i16> {
    let mut engine = Engine::new(song);
    engine.mutes = mutes;
    engine.play(From::Row(0));
    let mut sound = vec![0i16; song.seconds() as usize * 8000];
    engine.render(&mut sound);
    engine.stop();
    let mut tail = vec![0i16; 16000];
    engine.render(&mut tail);
    sound.extend(tail);
    sound
}

fn save(path: &str, sound: &[i16]) -> std::io::Result<()> {
    let bytes = sound.len() as u32 * 2;
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + bytes).to_le_bytes())?;
    f.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x01\0")?;
    f.write_all(&8000u32.to_le_bytes())?;
    f.write_all(&16000u32.to_le_bytes())?;
    f.write_all(b"\x02\0\x10\0data")?;
    f.write_all(&bytes.to_le_bytes())?;
    sound.iter().try_for_each(|v| f.write_all(&v.to_le_bytes()))?;
    f.flush()
}

fn main() -> std::io::Result<()> {
    let folder = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let stems = std::env::args().nth(2).is_some_and(|a| a == "stems");
    for score in &SONGS {
        let song = score.song();
        let name = score.name.replace(' ', "-").to_lowercase();
        save(&format!("{folder}/{name}.wav"), &render(&song, 0))?;
        if stems {
            for (t, track) in TRACK_NAMES.iter().enumerate().take(TRACKS) {
                save(&format!("{folder}/{name}.{t}-{}.wav", track.to_lowercase()), &render(&song, !(1 << t)))?;
            }
        }
        println!("{folder}/{name}.wav: {} bars, {} seconds", song.bars(), song.seconds());
    }
    Ok(())
}
