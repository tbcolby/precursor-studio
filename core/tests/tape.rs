//! Recordings: what goes in comes out, in tune, in pieces, without clicks.
mod common;
use std::sync::Arc;

use common::*;
use studio_core::engine::{Engine, From};
use studio_core::math::SEMITONE;
use studio_core::song::*;
use studio_core::tape::{self, pack, unpack, Take, Tape, ROOM};
use studio_core::tapes;

fn tone(f: f64, n: usize, loud: f64) -> Vec<i16> { (0..n).map(|i| ((i as f64 * f / 8000.0 * std::f64::consts::TAU).sin() * loud) as i16).collect() }

fn packed(x: &[i16]) -> Vec<u8> { x.iter().map(|v| pack(*v as i32)).collect() }

#[test]
fn eight_bits_are_enough() {
    for x in -32_600..=32_600 {
        let y = unpack(pack(x));
        assert!((x - y).abs() <= x.abs() / 28 + 5, "{x} {y}");
        assert_eq!(unpack(pack(y)), y);
    }
}

/// Tones with overtones, from a low voice to a high whistle.
#[test]
fn it_hears_the_pitch() {
    let mut worst = 0f64;
    for i in 0..70 {
        let f = 75.0 * 2f64.powf(i as f64 / 20.0);
        for kind in 0..3 {
            let x: Vec<i16> = (0..9000)
                .map(|n| {
                    let t = n as f64 * f / 8000.0 * std::f64::consts::TAU;
                    let v = match kind {
                        0 => t.sin(),
                        // The second overtone louder than the first, as in many voices.
                        1 => 0.5 * t.sin() + 0.8 * (2.0 * t + 1.0).sin() + 0.3 * (3.0 * t).sin(),
                        _ => (1..12).filter(|h| *h as f64 * f < 3800.0).map(|h| (t * h as f64).sin() / h as f64).sum::<f64>() * 0.6,
                    };
                    (v * 9000.0) as i16
                })
                .collect();
            let got = Tape::new("", packed(&x)).pitch.unwrap_or_else(|| panic!("{f:.1} Hz, {kind}: no pitch")) as f64 / 256.0;
            let off = (got - 69.0 - 12.0 * (f / 440.0).log2()) * 100.0;
            assert!(off.abs() < 12.0, "{f:.1} Hz, {kind}: {off:.1} cents");
            worst = worst.max(off.abs());
        }
    }
    println!("pitch within {worst:.1} cents");
    // Noise has none.
    let mut d = Dice(4);
    let x: Vec<i16> = (0..9000).map(|_| d.below(20000) as i16 - 10000).collect();
    assert_eq!(Tape::new("", packed(&x)).pitch, None);
    assert_eq!(Tape::new("", vec![pack(0); 5000]).pitch, None);
}

#[test]
fn it_finds_the_hits() {
    let mut x = vec![0i16; 16000];
    let at = [0, 1500, 3100, 4000, 7000, 9900, 13000];
    let mut d = Dice(7);
    for (n, a) in at.into_iter().enumerate() {
        for i in 0..900 {
            let loud = 14000.0 * 0.5f64.powf(i as f64 / 130.0) * [1.0, 0.4, 0.7][n % 3];
            x[a + i] = if n % 2 == 0 { (loud * (i as f64 * 0.09).sin()) as i16 } else { ((d.below(2000) as f64 / 1000.0 - 1.0) * loud) as i16 };
        }
    }
    let t = Tape::new("", packed(&x));
    println!("{:?}", t.hits);
    assert_eq!(t.hits.len(), at.len());
    for (h, a) in t.hits.iter().zip(at) {
        assert!((*h as i32 - a as i32).abs() <= 96, "{h} {a}");
    }
    // One long note is one hit.
    assert_eq!(Tape::new("", packed(&tone(220.0, 12000, 9000.0))).hits, [0]);
}

/// A song with one recording on one track, and nothing else in the way.
fn song_with(t: Tape, knobs: [u8; 4], note: u8, long: u8) -> Song {
    let mut s = Song::blank("t");
    (s.head.duck, s.head.tempo) = (0, 60);
    s.set_tape(0, Some(Arc::new(t)));
    s.head.patches[5] = Patch::new(Machine::Tape(0), [knobs[0], knobs[1], knobs[2], knobs[3], 100, 0, 50, 0, 0, 60, 100, 0, 50, 0, 0, 84]);
    s.patterns[0].tracks[5][0] = Step { note, loud: 100, long, ..Step::EMPTY };
    s
}

fn pitch_heard(x: &[i16]) -> f64 {
    let t = Tape::new("", packed(x));
    t.pitch.expect("no pitch heard") as f64 / 256.0
}

/// A recording of any pitch, played as any note, comes out as that note.
#[test]
fn it_plays_in_tune() {
    let mut worst = 0f64;
    for f in [130.0, 233.3, 415.0] {
        for note in [48, 55, 60, 67, 72] {
            let t = Tape::new("", packed(&tone(f, 20_000, 12000.0)));
            let x = render(&song_with(t, [0, 100, 0, 66], note, 16), From::Pattern(0), 1.0);
            let off = (pitch_heard(&x[500..]) - note as f64) * 100.0;
            worst = worst.max(off.abs());
            assert!(off.abs() < 15.0, "{f} Hz as {note}: {off:.1} cents");
        }
    }
    println!("in tune within {worst:.1} cents");
}

/// A loop goes on without a click where it comes round.
#[test]
fn loops_are_smooth() {
    for f in [97.0, 313.0, 701.0] {
        let t = Tape::new("", packed(&tone(f, 5000, 12000.0)));
        let straight = render(&song_with(t.clone(), [0, 100, 0, 33], 60, 2), From::Pattern(0), 0.3);
        let steepest = |x: &[i16]| x.windows(2).map(|w| (w[1] as i32 - w[0] as i32).abs()).max().unwrap();
        let plain = steepest(&straight[..straight.len() / 2]);
        let x = render(&song_with(t, [13, 71, 0, 66], 60, 32), From::Pattern(0), 3.0);
        assert!(x[16000..].iter().any(|v| v.abs() > 2000), "it stopped");
        assert!(steepest(&x) <= plain * 5 / 4 + 100, "{f}: {} against {plain}", steepest(&x));
    }
}

/// Cut in pieces, each note plays its piece, at the speed it was recorded.
#[test]
fn pieces_are_pieces() {
    let mut x = vec![];
    let tones = [300.0, 420.0, 610.0, 800.0];
    tones.iter().for_each(|f| x.extend(tone(*f, 3000, 12000.0)));
    let t = Tape::new("", packed(&x));
    for (i, f) in tones.into_iter().enumerate() {
        for octave in [0, 4] {
            let y = render(&song_with(t.clone(), [0, 100, 40, 0], 60 + (i + octave) as u8, 1), From::Pattern(0), 0.36);
            let want = 69.0 + 12.0 * (f / 440.0f64).log2();
            assert!((pitch_heard(&y[100..]) - want).abs() < 0.2, "piece {i}");
        }
    }
    // Backwards the last comes first.
    let y = render(&song_with(t.clone(), [0, 100, 0, 99], t.pitch.map_or(60, |p| ((p + 128) / SEMITONE) as u8), 1), From::Pattern(0), 0.3);
    assert!((pitch_heard(&y[100..]) - (69.0 + 12.0 * (800.0 / 440.0f64).log2())).abs() < 1.0);
}

/// Silence, a clap of the key, a sung note, silence: only the note is kept.
#[test]
fn the_microphone_starts_and_stops_by_itself() {
    let mut d = Dice(3);
    let mut noise = |n: usize, loud: u32| -> Vec<i16> { (0..n).map(|_| 300 + d.below(loud) as i16 - loud as i16 / 2).collect() };
    let mut x = noise(12_000, 60);
    // The key itself, right at the start.
    x[200..500].iter_mut().for_each(|v| *v = v.wrapping_mul(30));
    let mut note = tone(220.0, 7000, 6000.0);
    note.iter_mut().enumerate().for_each(|(i, v)| *v = (*v as i32 * (i as i32).min(300) / 300) as i16);
    x.extend(note);
    x.extend(noise(20_000, 60));
    for block in [1, 160, 256, 1111] {
        let mut take = Take::new(tape::From::Microphone, ROOM);
        x.chunks(block).for_each(|c| take.hear(c));
        assert!(take.done());
        let t = take.finish("a").unwrap();
        println!("{} samples, pitch {:?}, hits {:?}", t.len(), t.pitch, t.hits);
        assert!((7000..8200).contains(&t.len()), "{}", t.len());
        assert!((t.pitch.unwrap() - 57 * SEMITONE).abs() < 20);
    }
    // Nothing to hear: nothing recorded.
    let mut take = Take::new(tape::From::Microphone, ROOM);
    take.hear(&vec![200; 40_000]);
    assert!(take.waiting() && take.finish("a").is_none());
    // Never more than there is room for.
    let mut take = Take::new(tape::From::Microphone, 5000);
    take.hear(&tone(220.0, 30_000, 9000.0));
    assert!(take.done() && take.finish("a").unwrap().len() <= 5000);
}

/// What Studio records of itself is what it played.
#[test]
fn it_records_itself() {
    let mut song = studio_core::songs::SONGS[1].song();
    song.head.push = 50;
    let mut e = Engine::new(&song);
    e.set_volume(10);
    e.play(From::Pattern(0));
    e.take = Some(Take::new(tape::From::Studio, 16_000));
    e.render(&mut vec![0; 17_000]);
    let take = e.take.take().unwrap();
    assert!(take.done());
    let t = take.finish("bar").unwrap();
    let x = render(&song, From::Pattern(0), 2.0);
    let (mut xy, mut xx, mut yy) = (0f64, 0f64, 0f64);
    for (i, v) in x.iter().enumerate() {
        let (a, b) = (*v as f64, t.at(i) as f64);
        (xy, xx, yy) = (xy + a * b, xx + a * a, yy + b * b);
    }
    let same = xy / (xx * yy).sqrt();
    println!("alike {same:.4}, {} samples", t.len());
    assert!(t.len() == 16_000 && same > 0.997);
}

#[test]
fn the_six_that_come_with_it() {
    let mut pitches = vec![];
    for i in 0..tapes::NAMES.len() {
        let t = tapes::given(i);
        let peak = t.data().iter().map(|b| unpack(*b).abs()).max().unwrap();
        println!("{:16} {:5} samples, peak {peak}, pitch {:?}, {} hits {:?}", t.name.as_str(), t.len(), t.pitch.map(|p| p as f64 / 256.0), t.hits.len(), t.hits);
        assert!(t.len() < 20_000 && peak > 12_000);
        assert_eq!(Tape::from_bytes(&t.to_bytes()).unwrap(), t);
        pitches.push(t.pitch.map(|p| (p + 128) / SEMITONE));
        if let Ok(to) = std::env::var("WAVS") {
            let mut w = vec![0u8; 44];
            t.data().iter().for_each(|b| w.extend((unpack(*b) as i16).to_le_bytes()));
            std::fs::write(format!("{to}/tape{i}.raw"), w).unwrap();
        }
    }
    assert_eq!((pitches[0], pitches[4]), (Some(57), Some(52)));
    assert_eq!(tapes::given(1).hits.len(), 8);
}

/// Damaged in any single byte, cut short, or made of nothing: never opened.
#[test]
fn damaged_recordings() {
    let good = tapes::given(3).to_bytes();
    for i in (0..good.len()).step_by(7) {
        let mut x = good.clone();
        x[i] ^= 1 << (i % 8);
        assert!(Tape::from_bytes(&x).is_none(), "byte {i}");
    }
    assert!([0, 3, 30, 200].iter().all(|n| Tape::from_bytes(&good[..*n]).is_none()));
}
