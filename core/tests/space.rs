//! The room and the tape: at 0 they are not there, and otherwise they do what they say.
mod common;
use common::*;
use studio_core::engine::*;
use studio_core::kit;
use studio_core::song::*;
use studio_core::songs::SONGS;

/// One short, dry hit, and then nothing.
fn hit(room: u8) -> Vec<i16> {
    let mut s = Song::blank("hit");
    s.head.room = room;
    s.head.duck = 0;
    s.head.patches[3] = kit::RIM;
    s.head.patches[3].knobs[knob::ECHO] = 0;
    s.patterns[0].tracks[3][0] = Step { loud: 100, ..Step::EMPTY };
    let mut e = Engine::new(&s);
    e.play(From::Row(0));
    let mut out = vec![0; 400];
    e.render(&mut out);
    e.stop();
    let mut rest = vec![0; 60_000];
    e.render(&mut rest);
    out.extend(rest);
    assert!(e.quiet(), "room {room} never ends");
    out
}

fn loud(x: &[i16]) -> f64 { db(x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64) }

/// The larger the room, the longer it goes on: it falls evenly, and is as long as meant.
#[test]
fn rooms_are_as_long_as_they_say() {
    let mut last = 0.0;
    for (knob, seconds) in [(20, 0.52), (50, 1.15), (75, 2.1), (100, 3.43)] {
        let x = hit(knob);
        // How fast it falls between 0.15 s and half its length.
        let (a, b) = (1200usize, 1200 + (seconds * 3000.0) as usize);
        let wide = 1600;
        let fall = (loud(&x[a..a + wide]) - loud(&x[b..b + wide])) / ((b - a) as f64 / 8000.0);
        let time = 60.0 / fall;
        println!("room {knob}: {time:.2} s, meant {seconds} s, at first {:.0} dB", loud(&x[a..a + wide]));
        // The high end goes sooner than the rest.
        assert!((seconds * 0.45..seconds * 1.3).contains(&time) && time > last);
        last = time;
        // Never a single echo that stands out: no part twice as loud as the one before.
        for pair in x[1000..1000 + (seconds * 4000.0) as usize].chunks_exact(400).collect::<Vec<_>>().windows(2) {
            assert!(loud(pair[1]) < loud(pair[0]) + 7.0);
        }
    }
    assert!(loud(&hit(0)[4000..8000]) < 1.0, "no room, no answer");
}

/// The tape wavers by a few hundredths of a semitone around the right note.
#[test]
fn the_tape_wavers_but_stays_in_tune() {
    let tone = |tape: u8| {
        let mut s = Song::check();
        s.head.tape = tape;
        s.head.patches[5].knobs[knob::SUSTAIN] = 100;
        s.patterns[0].tracks[5] = [Step::EMPTY; STEPS];
        s.patterns[0].tracks[5][0] = Step { note: 69, loud: 60, long: 64, ..Step::EMPTY };
        s.head.rows[0].times = 4;
        s.head.tempo = 50;
        render(&s, From::Row(0), 4.7).iter().map(|v| *v as i32).collect::<Vec<_>>()
    };
    let pitches = |x: &[i32]| x[1600..].windows(800).step_by(200).map(|w| 1200.0 * (measure(w, 440.0) / 440.0).log2()).collect::<Vec<_>>();
    let (clean, old) = (pitches(&tone(0)), pitches(&tone(100)));
    let most = |x: &[f64]| x.iter().fold(0.0f64, |a, b| a.max(b.abs()));
    let mean = old.iter().sum::<f64>() / old.len() as f64;
    println!("clean {:.2} cents, tape {:.1} cents, on average {mean:.2}", most(&clean), most(&old));
    assert!(most(&clean) < 0.1);
    assert!((4.0..20.0).contains(&most(&old)) && mean.abs() < 2.0);
}

/// Turning either of them, all the way and back, while music plays: no click, and
/// afterwards everything is as if it had never happened.
#[test]
fn turning_them_never_clicks() {
    // A steady low tone: any jump would stick out.
    let mut s = Song::check();
    s.head.patches[5].knobs[knob::SUSTAIN] = 100;
    s.patterns[0].tracks[5] = [Step::EMPTY; STEPS];
    s.patterns[0].tracks[5][0] = Step { note: 45, loud: 60, long: 64, ..Step::EMPTY };
    s.head.rows[0].times = 16;
    s.head.tempo = 50;
    let jump = |x: &[i16]| x.windows(2).map(|w| (w[1] as i32 - w[0] as i32).abs()).max().unwrap();
    let mut e = Engine::new(&s);
    e.play(From::Row(0));
    let mut first = vec![0; 8000];
    e.render(&mut first);
    let steady = jump(&first[2000..]);
    for (room, tape) in [(100, 0), (0, 0), (0, 100), (0, 0), (100, 100), (40, 10), (0, 0)] {
        (s.head.room, s.head.tape) = (room, tape);
        e.sync(&s);
        let mut x = vec![0; 3000];
        e.render(&mut x);
        assert!(jump(&x) < steady * 2 + 200, "{room} {tape}: {} against {steady}", jump(&x));
    }
}

/// Any song at 0 is what it was in 0.4, sample for sample: see `checksums.txt`. Here:
/// with the dials up it is another, and no louder than the edge.
#[test]
fn songs_in_a_room() {
    for score in &SONGS[..6] {
        let mut s = score.song();
        assert_eq!((s.head.room, s.head.tape), (0, 0));
        let dry = render(&s, From::Row(0), 20.0);
        (s.head.room, s.head.tape) = (100, 100);
        let wet = render(&s, From::Row(0), 20.0);
        assert!(dry != wet && wet.iter().all(|v| v.unsigned_abs() <= 32000));
        assert!((loud(&dry) - loud(&wet)).abs() < 6.0, "{}: {} {}", score.name, loud(&dry), loud(&wet));
    }
}
