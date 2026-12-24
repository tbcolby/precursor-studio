//! Pictures of every screen, as PBM files: `shots <folder>`.
use precursor_appkit_core::keys::Key;
use studio_core::engine::Engine;
use studio_core::picture::Picture;
use studio_core::screens::{self, DESIGNED_FOR as SIZE};
use studio_core::song::Song;
use studio_core::songs::SONGS;
use studio_core::studio::{Home, Studio, Wish};

/// Keys as letters; `<` `>` `^` `_` arrows, `\n` Enter, `\x08` Backspace, `\x01`..`\x04` F1 to F4.
/// `~` lets a sixteenth of a second go by.
fn main() {
    let to = std::env::args().nth(1).expect("a folder");
    for (name, keys) in [
        // The five for the store page.
        ("demo1", " ~~~~~~~~~~~~_>>\n>>>>\n~~~~~~~~~~"),
        ("demo2", "5\x02>>>>>>____f~~~~h~~"),
        ("demo3", "\x03\x03______\n5cafhkjhfd ~~~~~~~~~~~~~~"),
        ("demo4", "5v^^^>>^^^ ~~~~~~~~~~"),
        ("demo5", "0 ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~7m~~~~~~"),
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
        ("demo_0_2", " ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~9b"),
        ("demo_0_3", "2\x02\x02_______\n_\n\x01 ~~~~~~~~~~~~~~~~~~~~~~~~~"),
        ("demo_0_4", "\x03>>>>>>>>BBCV"),
        ("idea_drum", "4\x01>>_>>>>"),
        ("idea_bass", "5\x01>>>>>>____>>>>>> ~~~~~~~~~~~"),
        ("idea_tune", "\x03\x03_______\n\x018asdf6\n ~~~~~~~~~~~~~~~~~~"),
        ("idea_chord", "\x03\x03_______\n\x018afg ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~"),
        ("idea_band", "\x03\x03_______\n\x018b ~~~~~~~~~~~~~~~~~~"),
        ("idea_arp", "\x03\x03_______\n\x01b7_____>>>> ~~~~~~~~~~~~~~~~~~"),
        ("away1", "\x03c>"),
        ("away2", "\x03\x03___\n\x03c"),
        ("door1", "\x03c\n"),
        ("door2", "\x03c\n~"),
        ("help1", "?"),
        ("stage_idle", "0>"),
        ("stage_live", "0 ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~>>vz1~~~~~~~~"),
        ("stage_fresh", "0 ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~>>vz1~~~~~~~~ ~"),
        ("stage_kept", "0 ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~>>vz1~~~~~~~~ ~c~"),
        ("stage_again", "0 ~~~~~~~~~~~~~~~~>>vz1~~~~~~~~~~~~~~~~~~~ ~c~x~~~~~~~~~~~~~~~~~~~~~~"),
        ("help2", "??"),
        ("machines", "6\x02^>nnnnnn"),
        ("mixer_room", "9<<^^^^^^^^^^^^^^^^^^^^"),
        ("sing", "\x03\x03______\n6\x02 ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~"),
        ("guitar", "\x03\x03______\n7\x02"),
        ("skin", "\x03\x03______\n2\x02"),
        ("chapel", "\x03\x03______\n8\x02"),
        ("boats", "\x03\x03______\n\x03"),
        ("song_marked", "\x034>>>>BB"),
        ("song_new", "\x03<"),
        ("song_long", "\x03^BBC<VVBBCVVV>>>^^b^^^"),
        ("song_top", "\x03^>>>>>>>>bmmbmm"),
        ("song_short", "\x03>>>>>>>>B>>>>>>>>>>>>>>>>>>>>>>>\x08"),
        ("beat_marked", "5B>>>>>_"),
        ("beat_pasted", "5B>>>_C>V>>>>V"),
        ("song", "\x03"),
        ("song_playing", "\x03 ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~"),
        ("setting", "\x03^"),
        ("naming", "\x03^^^^\n"),
        ("songs", "\x03\x03__"),
        ("mixer", " ~~~~~~~~~~~~~~~~~~~~~~93!"),
        ("stage", "0 ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~"),
        ("stage_muted", "0 ~~~~~~~~~~~~~~~~~~~~~~~27b^^^~~~~~~~~~~~~~~~~~~~~~~"),
        ("mixer_whole", " ~~~~~~~~~~~~~~~~~~~~~~9<<<<^^^^^^^^^^~~~~~~~~~~~~"),
        ("check", "9c\n~~~~~~~~~~"),
        ("tapes_empty", "5\x02\x02"),
        ("tapes_beat", "4\x02\x02_______\n"),
        ("tapes_aah", "6\x02\x02_______<\n^^^^^^>>>>>>>>>>>>_<<<<<<<<<<<<<<<"),
        ("tapes_spread", "2\x02\x02_______\n_\n\x01"),
        ("tapes_wait", "6\x02\x02_____\n~~~~"),
        ("tapes_pattern", "6\x02\x02______\n~~~~~~~~~~~~~~~~~~~~~~"),
        ("tapes_made", "4\x02\x02______\n~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~"),
        ("tapes_sound", "2\x02\x02_______\n_\n\x02\x02"),
        ("beat_slices", "2\x02\x02_______\n_\n\x01>>>>"),
        ("tapes_cut", "6\x02\x02_______<\n^^^^^^>>>>>>>>>>>>_<<<<<<<<<<<<<<<"),
        ("help", "?"),
    ] {
        let mut s = Studio::new();
        s.microphone = true;
        let mut e = Engine::new(&s.song);
        let mut p = Picture::new(SIZE.0, SIZE.1);
        for c in keys.chars() {
            let key = match c {
                '~' => {
                    e.render(&mut [0; 500]);
                    s.conduct(&mut e);
                    s.watch(&mut e, 0);
                    s.develop();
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
            // What the desk would do, without a shelf.
            match s.take_wish() {
                Some(Wish::Given(i)) => s.open(SONGS[i].song(), Home::Given(i as u8)),
                Some(Wish::New) => s.open(Song::blank("New song"), Home::New),
                _ => {}
            }
            s.conduct(&mut e);
            s.watch(&mut e, 0);
            if s.away.as_ref().is_some_and(|a| a.door == studio_core::studio::Door::Wanted) {
                s.door_is(Ok(studio_core::away::address([192, 168, 1, 20], "K7QM2XA")));
                if keys.ends_with('~') {
                    s.door_news(&studio_core::away::News::Sent(43));
                }
            }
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
