//! Pictures of every screen, as PBM files: `shots <folder>`.
use precursor_appkit_core::keys::Key;
use studio_core::engine::Engine;
use studio_core::picture::Picture;
use studio_core::screens::{self, DESIGNED_FOR as SIZE};
use studio_core::studio::Studio;

/// Keys as letters; `<` `>` `^` `v`-less arrows, `\n` Enter, `\x08` Backspace, `\x01`..`\x04` F1 to F4.
/// `~` lets a sixteenth of a second go by.
fn main() {
    let to = std::env::args().nth(1).expect("a folder");
    for (name, keys) in [
        ("beat", ""),
        ("beat_playing", " ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~"),
        ("beat_bass", "5>>>>f"),
        ("beat_any", "7\x03^<nnnnnnnnnnnnnn\x01>>>>e"),
        ("beat_chord", "8 ~~~~~~~~~~~~~~~~~~~~"),
        ("top", "1^>>>>"),
        ("sound_bass", "5\x02>>>>^^"),
        ("sound_drum", "1\x02>>v"),
        ("sound_bell", "7 ~~~~~~~~~~~~~~\x02"),
        ("sound_hold", "5\x01>>\nv>>>^^"),
        ("song", "\x03"),
        ("song_playing", "\x03 ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~"),
        ("setting", "\x03^"),
        ("naming", "\x03^^^^\n"),
        ("songs", "\x03\x03__"),
        ("mixer", " ~~~~~~~~~~~~~~~~~~~~~~93!"),
        ("stage", "0 ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~"),
        ("stage_muted", "0 ~~~~~~~~~~~~~~~~~~~~~~~27b^^^~~~~~~~~~~~~~~~~~~~~~~"),
        ("help", "?"),
    ] {
        let mut s = Studio::new();
        let mut e = Engine::new(&s.song);
        let mut p = Picture::new(SIZE.0, SIZE.1);
        for c in keys.chars() {
            let key = match c {
                '~' => {
                    e.render(&mut [0; 500]);
                    s.conduct(&mut e);
                    s.watch(&mut e, 0);
                    continue;
                }
                '<' => Key::Left,
                '>' => Key::Right,
                '^' => Key::Up,
                '_' => Key::Down,
                '\n' => Key::Enter,
                '\x01'..='\x04' => Key::F(c as u8),
                c => Key::Char(c),
            };
            s.on_key(key);
            s.conduct(&mut e);
            s.watch(&mut e, 0);
        }
        screens::draw(&s, &mut p);
        let mut out = format!("P1\n{} {}\n", SIZE.0, SIZE.1);
        for y in 0..SIZE.1 {
            out.extend((0..SIZE.0).map(|x| if p.get(x, y) { '1' } else { '0' }));
            out.push('\n');
        }
        std::fs::write(format!("{to}/{name}.pbm"), out).unwrap();
    }
}
