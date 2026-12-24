//! The metronome, the tuner and the lesson.
mod common;

use common::{hz, measure};
use precursor_appkit_core::keys::Key;
use studio_core::engine::Engine;
use studio_core::math::SEMITONE;
use studio_core::picture::{Face, Picture};
use studio_core::screens::full_note;
use studio_core::studio::*;
use studio_core::tape::Ear;

struct Bench {
    s: Studio,
    e: Engine,
    heard: Vec<i16>,
}

impl Bench {
    fn new() -> Self {
        let mut s = Studio::new();
        s.microphone = true;
        let e = Engine::new(&s.song);
        let mut b = Bench { s, e, heard: vec![] };
        b.keys("\x03\x03");
        b
    }

    fn look(&mut self) {
        self.s.conduct(&mut self.e);
        self.s.watch(&mut self.e, 0);
    }

    fn keys(&mut self, keys: &str) {
        for c in keys.chars() {
            if c == '~' {
                self.wait(1);
                continue;
            }
            self.s.on_key(match c {
                '<' => Key::Left,
                '>' => Key::Right,
                '^' => Key::Up,
                '_' => Key::Down,
                '\n' => Key::Enter,
                '\x01'..='\x04' => Key::F(c as u8),
                c => Key::Char(c),
            });
            if self.s.take_wish() == Some(Wish::Lesson) {
                self.s.open(Studio::first_song(), Home::New);
                self.s.start_lesson();
            }
            self.look();
        }
    }

    fn wait(&mut self, ticks: usize) {
        for _ in 0..ticks {
            let mut x = [0; 496];
            self.e.render(&mut x);
            self.heard.extend(x);
            self.look();
        }
    }
}

/// Where clicks begin: loud after a quiet moment.
fn clicks(x: &[i16]) -> Vec<(usize, i32)> {
    let mut all: Vec<(usize, i32)> = vec![];
    for (i, c) in x.chunks(40).enumerate() {
        let now = c.iter().map(|v| v.unsigned_abs() as i32).max().unwrap();
        let before = x[(i * 40).saturating_sub(400)..i * 40].iter().map(|v| v.unsigned_abs() as i32).max().unwrap_or(0);
        if now > 700 && now > before * 2 && all.last().is_none_or(|l| i * 40 > l.0 + 400) {
            all.push((i * 40, now));
        }
    }
    all
}

#[test]
fn the_metronome_keeps_time() {
    for (tempo, beats) in [(30, 2), (60, 4), (97, 3), (133, 5), (180, 7), (240, 6), (111, 1)] {
        let m = Metro { tempo, beats, between: 0, silent: 0 };
        let mut e = Engine::new(&m.song());
        e.play(studio_core::engine::From::Row(0));
        let mut x = vec![0; 8000 * 60];
        e.render(&mut x);
        let c = clicks(&x);
        // A minute has as many beats as it says.
        assert!((c.len() as i32 - tempo as i32).abs() <= 1, "{tempo}: {}", c.len());
        for (i, (at, _)) in c.iter().enumerate() {
            let want = i as f64 * 8000.0 * 60.0 / tempo as f64;
            assert!((*at as f64 - want).abs() < 80.0, "{tempo} beat {i}: {at}, not {want}");
        }
        // The first of each bar is another sound.
        if beats > 1 {
            let tone = |i: usize| {
                let from = c[i].0;
                x[from..from + 200].windows(2).filter(|w| (w[0] < 0) != (w[1] < 0)).count()
            };
            for i in 1..c.len().min(40) - 1 {
                assert_eq!(tone(i).abs_diff(tone(0)) <= 3, i % beats as usize == 0, "{tempo} {beats} beat {i}");
            }
        }
    }
    // Silent bars are silent, and the beat after them is where it belongs.
    let m = Metro { tempo: 120, beats: 3, between: 0, silent: 1 };
    let mut e = Engine::new(&m.song());
    e.play(studio_core::engine::From::Row(0));
    let mut x = vec![0; 4000 * 24];
    e.render(&mut x);
    let beats: Vec<usize> = clicks(&x).iter().map(|c| (c.0 + 200) / 4000).collect();
    assert_eq!(beats, [0, 1, 2, 3, 4, 5, 6, 7, 8, 12, 13, 14, 15, 16, 17, 18, 19, 20]);
}

/// Turning the tempo doesn't start over, and the song comes back untouched.
#[test]
fn the_metronome_gives_the_engine_back() {
    let mut b = Bench::new();
    let song = b.s.song.clone();
    b.keys("5!");
    b.keys("n ");
    b.wait(30);
    let at = b.s.tools.at;
    assert!(at.is_some() && b.e.playing() && b.s.other == Some(Other::Click));
    b.keys(">>>>");
    assert_eq!(b.s.tools.at, at);
    assert_eq!(b.s.tools.metro.tempo, 92);
    assert!(b.s.song == song, "the song has its own tempo");
    b.keys("\x04");
    assert!(b.s.page == Page::Songs && !b.e.playing() && b.s.other.is_none());
    // Its tempo for the song, while it goes on.
    b.keys("n>>>> ");
    b.keys("c");
    b.wait(40);
    assert_eq!((b.s.song.head.tempo, b.s.other), (92, Some(Other::Click)));
    b.keys(" \x04");
    b.heard.clear();
    b.keys("\x03 ");
    b.wait(100);
    let mut want = Engine::new(&b.s.song);
    want.set_volume(90);
    want.mutes = b.s.mutes;
    want.play(studio_core::engine::From::Row(0));
    let mut x = vec![0; b.heard.len()];
    want.render(&mut x);
    // What still rang when it began fades out within a moment.
    assert!(b.heard[2000..] == x[2000..]);
}

#[test]
fn tapping_finds_the_tempo() {
    let mut b = Bench::new();
    b.keys("n");
    let tap = |b: &mut Bench, ms: &[u32]| {
        for t in ms {
            b.s.now = b.s.now.wrapping_add(*t);
            b.keys("\n");
        }
        b.s.tools.metro.tempo
    };
    b.s.now = u32::MAX - 700;
    assert_eq!(tap(&mut b, &[0, 500, 500]), 120);
    // Unsteady hands even out.
    assert_eq!(tap(&mut b, &[9000, 620, 580, 610, 590, 600]), 100);
    // The last eight count, so it can follow.
    assert_eq!(tap(&mut b, &[400; 12]), 150);
    assert_eq!(tap(&mut b, &[1, 1, 1, 1, 1, 1, 1, 1, 1]), 240);
}

#[test]
fn the_tuner_hears_right() {
    let mut worst = 0f64;
    for i in 0..240 {
        // From C2 to B5, on and between the notes, soft and loud, from nearly
        // a sine to a string with a weak lowest tone.
        let note = 36.0 + i as f64 * 47.0 / 240.0;
        let f = hz(note);
        let loud = [300.0, 3000.0, 20000.0][i % 3];
        let low = [1.0, 0.5, 0.25][i / 3 % 3];
        let x: Vec<i16> = (0..6000)
            .map(|n| {
                let p = n as f64 * f / 8000.0 * std::f64::consts::TAU;
                let noise = ((n * 7919 % 1009) as f64 / 1009.0 - 0.5) * loud * 0.03;
                (loud * (low * p.sin() + 0.3 * (2.0 * p + 1.0).sin() + 0.2 * (3.0 * p + 2.0).sin()) / (low + 0.5) + noise + 40.0) as i16
            })
            .collect();
        let mut ear = Ear::new();
        x.chunks(256).for_each(|c| ear.hear(c));
        let got = ear.pitch().unwrap_or_else(|| panic!("{note}: nothing")) as f64 / SEMITONE as f64;
        worst = worst.max((got - note).abs());
        assert!((got - note).abs() < 0.04, "{note} at {loud}, {low}: {got}");
    }
    println!("off by {:.1} cents at most", worst * 100.0);
    // Noise and silence have no note.
    let mut d = common::Dice(3);
    let mut found = 0;
    for _ in 0..40 {
        let mut ear = Ear::new();
        ear.hear(&(0..4000).map(|_| d.below(8000) as i16 - 4000).collect::<Vec<_>>());
        found += ear.pitch().is_some() as u32;
    }
    assert!(found <= 1, "{found}");
    let mut ear = Ear::new();
    ear.hear(&[25; 4000]);
    assert_eq!(ear.pitch(), None);
    assert_eq!(nearest(69 * SEMITONE), (69, 0));
    assert_eq!(nearest(69 * SEMITONE - 64), (69, -25));
    assert_eq!(nearest(69 * SEMITONE + 130), (70, -49));
}

/// The note it gives is that note, without a gap, for as long as it is wanted.
#[test]
fn the_tuner_gives_the_note() {
    let mut b = Bench::new();
    b.keys("m");
    for key in ['1', '2', '3', '4', '5', '6'] {
        b.keys(&key.to_string());
        let note = b.s.tools.note;
        assert_eq!(full_note(note), ["E4", "B3", "G3", "D3", "A2", "E2"][key as usize - '1' as usize]);
        b.keys(" ");
        b.heard.clear();
        b.wait(200);
        let x: Vec<i32> = b.heard.iter().map(|v| *v as i32).collect();
        let f = measure(&x[8000..40000], hz(note as f64));
        assert!((f / hz(note as f64)).log2().abs() * 1200.0 < 1.0, "{f}");
        let loud: Vec<i32> = x[4000..].chunks(400).map(|c| c.iter().map(|v| v.abs()).max().unwrap()).collect();
        let (low, high) = (loud.iter().min().unwrap(), loud.iter().max().unwrap());
        assert!(*low > 2000 && low * 4 > high * 3, "{low} {high}");
        b.keys(" ");
        assert!(!b.e.playing());
    }
    // It listens only when asked, and stops when the page is left.
    assert!(!b.e.listening());
    b.keys("\n");
    assert!(b.e.listening() && !b.e.quiet());
    b.keys("\x04");
    assert!(!b.e.listening() && b.s.page == Page::Songs);
    // A recording and the tuner don't mix.
    b.s.microphone = false;
    b.keys("m\n");
    assert!(!b.e.listening() && b.s.say.contains("No microphone"));
}

/// Somebody does exactly what it says, and has a song at the end.
#[test]
fn the_lesson_works_as_written() {
    let mut b = Bench::new();
    b.keys("b");
    let at = |b: &Bench| b.s.lesson.unwrap();
    assert_eq!((at(&b), b.s.page), (0, Page::Beat));
    b.keys(" ~~");
    assert_eq!(at(&b), 1);
    b.keys("\n>>>>\n>>>>\n~");
    assert_eq!(at(&b), 1, "three are not four");
    b.keys(">>>>\n~");
    assert_eq!(at(&b), 2);
    // Down, to the second group and to the last.
    b.keys("_\n<<<<<<<<\n~");
    assert_eq!(at(&b), 3);
    b.keys("3\x01>>>>>>>>~");
    assert_eq!(at(&b), 4);
    b.keys("\x015c~~~a~~~~d~~~~~g~~");
    assert_eq!(at(&b), 5);
    b.keys("8\x01\n~");
    assert_eq!(at(&b), 6);
    b.keys("6\n~");
    assert_eq!(at(&b), 7);
    b.keys("0~~");
    b.wait(60);
    assert!(b.s.look.song, "the whole song by now");
    b.keys("z~");
    assert_eq!(at(&b), 8);
    let song = b.s.song.clone();
    assert_eq!(song.bars(), 4);
    for p in &song.patterns[..4] {
        for t in [0, 1, 2, 4, 5, 7] {
            assert!(p.tracks[t].iter().any(|s| s.on()), "track {t} is in every bar");
        }
    }
    b.keys("\n");
    assert!(b.s.lesson.is_none() && b.s.song == song);
    // F4 ends it at any time and doesn't leave the app.
    b.keys("\x03\x03b ~~");
    assert_eq!(b.s.on_key(Key::F(4)), Action::Stay);
    assert!(b.s.lesson.is_none());
    assert_eq!(b.s.on_key(Key::F(4)), Action::Leave);
}

#[test]
fn what_it_says_fits() {
    for (title, lines) in LESSON.into_iter().chain(HELLO) {
        assert!(Picture::width(title, Face::Bold) < 240, "{title}");
        for l in lines {
            assert!(Picture::width(l, Face::Small) < 304, "{l}");
        }
    }
}
