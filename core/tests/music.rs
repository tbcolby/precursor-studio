//! The engine as a whole: always the same samples, whatever it is given.
mod common;
use common::*;
use studio_core::engine::{Engine, From, Trick};
use studio_core::song::*;
use studio_core::songs::SONGS;

/// The first 40 seconds of each song, as one number. If a change to the sound is
/// meant, the new numbers go here; if not, something broke.
#[test]
fn songs_never_change_by_accident() {
    let now: Vec<u32> = SONGS.iter().map(|s| checksum(&render(&s.song(), From::Row(0), 40.0))).collect();
    println!("{now:?}");
    assert_eq!(now, include!("checksums.txt"));
}

#[test]
fn how_many_at_once_makes_no_difference() {
    let mut d = Dice(5);
    #[allow(clippy::needless_range_loop)]
    for round in 0..12 {
        let song = if round < 6 { SONGS[round].song() } else { wild(&mut d) };
        let whole = render(&song, From::Row(0), 6.0);
        let mut e = Engine::new(&song);
        e.play(From::Row(0));
        let mut parts = vec![];
        while parts.len() < whole.len() {
            let mut b = vec![0; (1 + d.below(700) as usize).min(whole.len() - parts.len())];
            e.render(&mut b);
            parts.extend(b);
        }
        assert!(parts == whole, "round {round}");
    }
}

/// Playing again gives the same as playing for the first time.
#[test]
fn play_starts_afresh() {
    let song = SONGS[2].song();
    let first = render(&song, From::Row(0), 5.0);
    let mut e = Engine::new(&song);
    e.play(From::Row(3));
    e.render(&mut [0; 9999]);
    e.trick(Trick::Stutter);
    e.sweep(-60);
    e.render(&mut [0; 9999]);
    e.stop();
    e.render(&mut vec![0; 8000 * 20]);
    assert!(e.quiet());
    e.play(From::Row(0));
    let mut again = vec![0; first.len()];
    e.render(&mut again);
    assert!(first == again);
}

/// Any song, any key, any time: no overflow, no stop, never past the edge.
#[test]
fn wild_songs_hold_together() {
    let mut d = Dice(77);
    for _ in 0..60 {
        let song = wild(&mut d);
        let mut e = Engine::new(&song);
        e.play(if d.below(2) == 0 { From::Row(d.below(32) as u8) } else { From::Pattern(d.below(16) as u8) });
        for _ in 0..40 {
            let mut b = vec![0; 1 + d.below(900) as usize];
            e.render(&mut b);
            assert!(b.iter().all(|v| v.unsigned_abs() < 32001));
            match d.below(10) {
                0 => e.trick([Trick::Drop, Trick::Stutter, Trick::Throw][d.below(3) as usize]),
                1 => e.sweep(d.below(260) as i32 - 130),
                2 => e.sync(&wild(&mut d)),
                3 => e.note(d.below(8) as usize, LOW + d.below(73) as u8, d.below(101) as u8, d.below(14) as u8),
                4 => e.queue(d.below(16) as u8),
                5 => e.mutes = d.below(256) as u8,
                6 if d.below(4) == 0 => e.stop(),
                7 if d.below(4) == 0 => e.play(From::Row(0)),
                _ => {}
            }
        }
        // It always goes quiet in the end.
        e.stop();
        e.render(&mut vec![0; 8000 * 60]);
        assert!(e.quiet(), "still sounding a minute after stop");
    }
}

/// A step lasts as long as the tempo says, and no error piles up.
#[test]
fn time_is_kept() {
    for (tempo, swing) in [(50, 0), (97, 0), (120, 60), (133, 100), (200, 10)] {
        let mut song = Song::blank("time");
        (song.head.tempo, song.head.swing) = (tempo, swing);
        song.patterns[0].tracks[0][0].loud = 100;
        let mut e = Engine::new(&song);
        e.play(From::Pattern(0));
        let (mut n, mut last, mut hits) = (0u64, 0, vec![]);
        while hits.len() < 100 {
            e.render(&mut [0; 16]);
            let h = e.look(0).hits[0];
            if h != last {
                last = h;
                hits.push(n);
            }
            n += 16;
        }
        let bar = 8000.0 * 240.0 / tempo as f64;
        for (i, at) in hits.iter().enumerate() {
            // The screen is told every 256 samples.
            assert!((*at as f64 - i as f64 * bar).abs() <= 256.0 + 32.0, "tempo {tempo} bar {i}: {at}");
        }
    }
}

/// Finished songs: right strings, sensible length, loud enough, never flat out.
#[test]
fn songs_are_songs() {
    for score in &SONGS {
        let song = score.song();
        assert!(song.bars() >= 16, "{} didn't read", score.name);
        assert!((55..=150).contains(&song.seconds()), "{}: {} s", score.name, song.seconds());
        assert!(song.head.rows[..song.head.row_count as usize].iter().all(|r| !song.patterns[r.pattern as usize].is_empty()), "{}", score.name);
        let x = render(&song, From::Row(0), song.seconds() as f64);
        let peak = x.iter().map(|v| v.unsigned_abs()).max().unwrap();
        let rms = (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt();
        let hot = x.iter().filter(|v| v.unsigned_abs() > 24000).count() as f64 / x.len() as f64;
        println!("{:14} {:3} s  peak {peak}  loudness {:.1} dB  held back near the top {:.3}%", score.name, song.seconds(), 20.0 * (rms / 32768.0).log10(), hot * 100.0);
        assert!((-24.0..-12.0).contains(&(20.0 * (rms / 32768.0).log10())), "{}", score.name);
        assert!(hot < 0.01, "{}: {hot}", score.name);
        // Saved and read back it is the same song.
        let bytes = song.to_bytes();
        println!("               {} bytes", bytes.len());
        assert_eq!(Song::from_bytes(&bytes).unwrap(), song);
    }
}

/// Nowhere silence, and never the same bar all the way through.
#[test]
fn notes_belong_together() {
    for score in &SONGS {
        let song = score.song();
        let (mut all, mut out) = (0, 0);
        for p in &song.patterns {
            for t in DRUMS..TRACKS {
                for s in p.tracks[t].iter().filter(|s| s.on()) {
                    for a in CHORDS_ABOVE[s.chord as usize] {
                        all += 1;
                        out += !in_scale(s.note + a, song.head.root, song.head.scale) as u32;
                    }
                }
            }
        }
        println!("{}: {out} of {all} notes from outside the scale", score.name);
        assert!(out * 9 < all, "{}: {out} of {all}", score.name);
    }
}

/// A long note a semitone above a chord note grinds. The melodies avoid it.
#[test]
fn long_notes_fit_the_chord() {
    let mut bad = vec![];
    for score in &SONGS {
        let song = score.song();
        for r in &song.head.rows[..song.head.row_count as usize] {
            let p = &song.patterns[r.pattern as usize];
            // What sounds on each step, as classes of twelve.
            let at = |t: usize, step: usize| -> Option<Step> {
                let i = (0..=step).rev().find(|i| p.tracks[t][*i].on())?;
                (r.mutes >> t & 1 == 0 && (step - i) * 2 < p.tracks[t][i].long as usize).then_some(p.tracks[t][i])
            };
            for t in [5, 6] {
                for i in 0..STEPS {
                    let s = p.tracks[t][i];
                    if r.mutes >> t & 1 == 1 || !s.on() || s.long < 6 {
                        continue;
                    }
                    let grinds = (i..(i + s.long as usize / 2).min(STEPS)).filter(|j| {
                        let away = |d: u8| [4, 7].iter().filter_map(|c| at(*c, *j)).any(|c| CHORDS_ABOVE[c.chord as usize].iter().any(|a| (s.note + 120 - c.note - a) % 12 == d));
                        // Unless it is a note of the chord itself.
                        away(1) && !away(0)
                    });
                    let n = grinds.count();
                    if n > 2 {
                        bad.push(format!("{} {:?} track {t} step {i}: {}{} for {n} steps", score.name, studio_core::songs::pattern_name(r.pattern).map(|b| b as char), note_name(s.note), octave(s.note)));
                    }
                }
            }
        }
    }
    bad.dedup();
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The limiter turns down, it never bends: pushed hard, every sample is the soft
/// one times a gain, and that gain moves in small steps only.
#[test]
fn the_limiter_only_turns_down() {
    for score in &SONGS {
        let mut soft = score.song();
        soft.head.push = 10;
        let mut hard = score.song();
        hard.head.push = 90;
        let (a, b) = (render(&soft, From::Row(0), 20.0), render(&hard, From::Row(0), 20.0));
        // Far apart in the tail of the noise the ratio means nothing: only loud samples count.
        let times = 2f64.powf(80.0 * 2621.0 / 65536.0);
        let (mut last, mut worst, mut least) = (None::<(usize, f64)>, 0f64, 1f64);
        for (i, (x, y)) in a.iter().zip(&b).enumerate().filter(|(_, (x, _))| x.unsigned_abs() > 1200) {
            let g = *y as f64 / (*x as f64 * times);
            assert!(g > 0.0 && g < 1.01, "{} at {i}: {g}", score.name);
            if let Some((j, h)) = last {
                worst = worst.max((g - h).abs() / (i - j) as f64);
            }
            least = least.min(g);
            last = Some((i, g));
        }
        let peak = b.iter().map(|v| v.unsigned_abs()).max().unwrap();
        println!("{:14} turned down to {least:.2}, {:.2}% a sample, peak {peak}", score.name, worst * 100.0);
        assert!(least < 0.6, "{} never needed it", score.name);
        assert!(worst <= 1.0 / 16.0 && peak <= 31001, "{}: {worst} {peak}", score.name);
    }
}

/// The three dials of the whole mix do what they say, and nothing at 50.
#[test]
fn low_and_high() {
    // How much of the power is below 200 Hz and above 2 kHz, roughly: one-pole filters.
    let split = |x: &[i16]| {
        let (mut low, mut high, mut a, mut b) = (0f64, 0f64, 0f64, 0f64);
        for v in x {
            let v = *v as f64;
            a += (v - a) * 0.15;
            b += (v - b) * 0.8;
            low += a * a;
            high += (v - b).powi(2);
        }
        (10.0 * low.log10(), 10.0 * high.log10())
    };
    let mut song = SONGS[4].song();
    song.head.push = 20;
    let flat = split(&render(&song, From::Row(0), 10.0));
    song.head.low = 100;
    let low = split(&render(&song, From::Row(0), 10.0));
    song.head.low = 50;
    song.head.high = 100;
    let high = split(&render(&song, From::Row(0), 10.0));
    song.head.high = 0;
    let dull = split(&render(&song, From::Row(0), 10.0));
    println!("{flat:?} {low:?} {high:?} {dull:?}");
    assert!(low.0 - flat.0 > 5.0 && (low.1 - flat.1).abs() < 2.0);
    assert!(high.1 - flat.1 > 5.0 && (high.0 - flat.0).abs() < 2.0);
    assert!(flat.1 - dull.1 > 3.0);
}

/// A tone pushed far into the limiter stays what it was: no new overtones.
#[test]
fn a_pushed_tone_stays_clean() {
    // Percent of a tone that isn't its first partial, and how loud it is.
    let bent = |push: u8, note: u8| {
        let mut song = Song::check();
        song.head.push = push;
        song.head.patches[5].knobs[knob::LEVEL] = 100;
        song.patterns[0].tracks[5] = [Step::EMPTY; STEPS];
        song.patterns[0].tracks[5][0] = Step { note, loud: 100, long: 16, ..Step::EMPTY };
        let x = render(&song, From::Pattern(0), 1.5);
        let f = 440.0 * 2f64.powf((note as f64 - 69.0) / 12.0) / 8000.0 * std::f64::consts::TAU;
        let (mut all, mut rest) = (0.0, 0.0);
        for part in x[4000..12000].chunks(1000) {
            let at = |i: usize| (part[i] as f64, (f * i as f64).sin_cos());
            let (mut a, mut b, mut c, mut p, mut q) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for (v, (s, k)) in (0..1000).map(at) {
                (a, b, c, p, q) = (a + s * s, b + k * k, c + s * k, p + v * s, q + v * k);
            }
            let d = a * b - c * c;
            let (u, w) = ((p * b - q * c) / d, (q * a - p * c) / d);
            for (v, (s, k)) in (0..1000).map(at) {
                all += v * v;
                rest += (v - u * s - w * k).powi(2);
            }
        }
        ((rest / all).sqrt() * 100.0, (all / 8000.0).sqrt())
    };
    for note in [33, 45, 57, 69] {
        let (soft, hard) = (bent(10, note), bent(100, note));
        println!("note {note}: {:.2}% overtones at loudness {:.0}, {:.2}% at {:.0}", soft.0, soft.1, hard.0, hard.1);
        assert!(hard.1 > 15000.0 && hard.0 < soft.0 + 0.5);
    }
}

/// Letting go of the sweep, turning it to the other side, opening another song
/// or stopping the tuner's note: none of it may click.
#[test]
fn no_click_on_the_way_out() {
    // One long, smooth note: anything sharp in it is a mistake.
    let mut song = SONGS[0].song();
    song.head.patches[4] = Patch { machine: Machine::Wave, knobs: [0, 0, 0, 0, 100, 0, 50, 0, 0, 100, 100, 50, 50, 0, 0, 80] };
    let sharpest = |x: &[i16]| x.windows(3).map(|w| (w[0] as i32 - 2 * w[1] as i32 + w[2] as i32).abs()).max().unwrap();
    let sing = |then: &dyn Fn(&mut Engine)| {
        let mut worst = 0;
        // Wherever in the wave it happens.
        for wait in (4000..4600).step_by(37) {
            let mut e = Engine::new(&song);
            e.note(4, 45, 100, 0);
            e.sweep(60);
            e.render(&mut vec![0; wait]);
            then(&mut e);
            let mut x = vec![0; 2000];
            e.render(&mut x);
            worst = worst.max(sharpest(&x));
        }
        worst
    };
    let calm = sing(&|_| {});
    for (what, sharp) in [
        ("let go", sing(&|e| e.sweep(0))),
        ("over to the other side", sing(&|e| e.sweep(-20))),
        ("another song", sing(&|e| {
            e.hush();
            e.sync(&SONGS[3].song());
        })),
        ("the volume, a lot", sing(&|e| e.set_volume(30))),
        ("the filter, from all open", sing(&|e| {
            let mut s = song.clone();
            s.head.patches[4].knobs[knob::CUT] = 60;
            e.sync(&s);
        })),
        ("another machine", sing(&|e| {
            let mut s = song.clone();
            s.head.patches[4].machine = Machine::Fm;
            e.sync(&s);
        })),
    ] {
        println!("{what}: {sharp}, {calm} without");
        assert!(sharp < calm + 700, "{what}: {sharp}, {calm} without");
    }
}
