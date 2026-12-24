//! Help with the tune: does it stay in key, is it even, does it do what it says?
mod common;

use common::{render, Dice};
use precursor_appkit_core::keys::Key;
use studio_core::engine::{Engine, From};
use studio_core::ideas::*;
use studio_core::song::*;
use studio_core::studio::*;

fn as_text(hits: usize, out_of: usize, turn: usize) -> String { (0..out_of).map(|i| if spread(hits, out_of, turn, i) { 'x' } else { '.' }).collect() }

#[test]
fn hits_are_spread_evenly() {
    // Rhythms that people have played for a long time.
    assert_eq!(as_text(3, 8, 0), "x..x..x.");
    assert_eq!(as_text(5, 8, 0), "x.x.xx.x");
    assert_eq!(as_text(4, 16, 0), "x...x...x...x...");
    assert_eq!(as_text(2, 5, 0), "x..x.");
    assert_eq!(as_text(4, 16, 2), "..x...x...x...x.");
    for n in 1..=16 {
        for hits in 0..=n {
            for turn in 0..n {
                let on: Vec<usize> = (0..n).filter(|i| spread(hits, n, turn, *i)).collect();
                assert_eq!(on.len(), hits, "{hits} of {n}");
                assert!(hits == 0 || on.contains(&turn), "the first one comes {turn} steps late");
                let gaps: Vec<usize> = (0..on.len()).map(|k| (on[(k + 1) % on.len()] + n - on[k] - 1) % n + 1).collect();
                if let (Some(a), Some(b)) = (gaps.iter().min(), gaps.iter().max()) {
                    assert!(b - a <= 1, "{hits} of {n}: {gaps:?}");
                }
            }
        }
    }
}

#[test]
fn chords_are_the_ones_in_the_books() {
    let names = |root: u8, scale: u8, rich: bool| -> Vec<String> {
        let mut h = Song::blank("").head;
        (h.root, h.scale) = (root, scale);
        (0..7).map(|d| near(&h, d, rich, 64)).map(|(n, c)| chord_name(n, c)).collect()
    };
    assert_eq!(names(9, 2, false), ["Am", "Bdim", "C", "Dm", "Em", "F", "G"]);
    assert_eq!(names(0, 1, true), ["Cmaj7", "Dm7", "Em7", "Fmaj7", "G7", "Am7", "Bm7b5"]);
    assert_eq!(names(7, 4, false), ["G", "Am", "Bdim", "C", "Dm", "Em", "F"]);
    assert_eq!(names(2, 3, false), ["Dm", "Em", "F", "G", "Am", "Bdim", "C"]);
    assert_eq!(names(9, 5, false), ["Am", "Bdim", "Caug", "Dm", "E", "F", "G#dim"]);
    assert_eq!(names(9, 5, true)[4..], ["E7", "Fmaj7", "G#dim7"]);
    // Every one of them has notes of the key only, lies near the hands, and is named the same turned round.
    for (root, scale) in (0..12).flat_map(|r| (0..8).map(move |s| (r, s))) {
        let mut h = Song::blank("").head;
        (h.root, h.scale) = (root, scale);
        for (d, rich, hand) in (0..7).flat_map(|d| [(d, false, 50), (d, true, 60), (d, false, 70)]) {
            let (n, c) = near(&h, d, rich, hand);
            assert!(CHORDS_ABOVE[c as usize].iter().all(|a| seven(scale).contains(&((n + a + 12 - root) % 12))));
            assert!((hands((n, c)) - hand).abs() <= 6, "{} at {}, not {hand}", chord_name(n, c), hands((n, c)));
            assert_eq!(degree_of(&h, n, c), Some(d));
        }
    }
}

const LOWS: [u8; TRACKS] = [64, 64, 64, 64, 40, 64, 64, 52];

fn ask(song: &mut Song, track: usize, bars: usize, seed: u32) {
    surprise(song, Place { track, first: 4, bars, low: LOWS[track], like: Step { loud: 78, ..Step::EMPTY } }, seed, None)
}

/// In any key, with any luck: in key, playable, never empty, never the same again.
#[test]
fn surprises_stay_in_key() {
    let (mut heavy, mut fits, mut nothing_new, mut all) = (0, 0, 0, 0);
    for seed in 0..600u32 {
        let mut s = Song::blank("s");
        (s.head.root, s.head.scale) = ((seed % 12) as u8, (seed / 12 % 8) as u8);
        let h = s.head;
        for t in [7, 0, 1, 2, 3, 4, 5, 6] {
            ask(&mut s, t, BARS, seed);
            let mut again = s.clone();
            ask(&mut again, t, BARS, seed);
            assert_eq!(again.patterns, s.patterns, "the same luck, the same tune");
            ask(&mut again, t, BARS, seed + 1);
            nothing_new += (again.patterns == s.patterns) as u32;
            all += 1;
        }
        assert_eq!(Song::from_bytes(&s.to_bytes()).unwrap().patterns, s.patterns);
        for p in 0..PATTERNS {
            assert_eq!((4..8).contains(&p), !s.patterns[p].is_empty(), "only where it was asked");
        }
        for (p, t) in (4..8).flat_map(|p| (0..TRACKS).map(move |t| (p, t))) {
            let line = &s.patterns[p].tracks[t];
            assert!(line.iter().any(|s| s.on()), "seed {seed}: {} is silent in bar {}", TRACK_NAMES[t], p - 3);
            for (i, n) in line.iter().enumerate().filter(|n| n.1.on()) {
                if t < DRUMS {
                    assert_eq!(n.note, Step::EMPTY.note);
                    continue;
                }
                for a in CHORDS_ABOVE[n.chord as usize] {
                    // A tune stays in the scale itself, the rest in the key it belongs to.
                    let own = in_scale(n.note + a, h.root, h.scale.max(1));
                    assert!(own || t != 5 && seven(h.scale).contains(&((n.note + a + 12 - h.root) % 12)), "seed {seed}: {} in {}", TRACK_NAMES[t], SCALES[h.scale as usize].0);
                }
                assert!((LOWS[t] as i32 - 13..=LOWS[t] as i32 + 26).contains(&(n.note as i32)), "{} {}", TRACK_NAMES[t], n.note);
                if t == 5 && i % 8 == 0 {
                    let c = chord_at(&s, p, i);
                    heavy += 1;
                    fits += CHORDS_ABOVE[c.1 as usize].iter().any(|a| (c.0 + a) % 12 == n.note % 12) as u32;
                }
            }
        }
        // The chords go somewhere and come home.
        let mut way: Vec<usize> = slots(&s, 4).iter().flatten().map(|c| degree_of(&h, c.0, c.1).unwrap()).collect();
        way.dedup();
        assert!(way.contains(&0) && way.len() >= 4, "{way:?}");
        assert!(leads(h.scale, way[way.len() - 1]).contains(&way[0]), "{way:?}");
    }
    println!("heavy notes in the chord: {fits} of {heavy}; twice the same: {nothing_new} of {all}");
    assert!(fits * 100 >= heavy * 95 && nothing_new * 8 < all);
}

/// Following the chords means notes of the chord that is heard, and it turns as it says.
#[test]
fn notes_follow_the_chords() {
    let mut d = Dice(3);
    for round in 0..400 {
        let mut s = Song::blank("f");
        (s.head.root, s.head.scale) = (d.below(12) as u8, d.below(8) as u8);
        ask(&mut s, CHORDS, BARS, round);
        let before = s.clone();
        let t = 4 + d.up_to(3);
        let idea = Idea { hits: 1 + d.below(16) as u8, out_of: 16, turn: d.below(16) as u8, push: d.below(4) as u8, follow: 1 + d.below(6) as u8, octaves: 1 + d.below(3) as u8, long: d.below(4) as u8 };
        let one = d.below(2) == 0;
        let bars = if one { 5..6 } else { 4..8 };
        idea.write(&mut s, t, bars.clone(), &[[Step::EMPTY; STEPS]; BARS], Step { loud: 78, ..Step::EMPTY }, LOWS[t]);
        for p in 0..PATTERNS {
            for u in 0..TRACKS {
                if u != t || !bars.contains(&p) {
                    assert_eq!(s.patterns[p].tracks[u], before.patterns[p].tracks[u], "nobody asked for this");
                }
            }
        }
        for p in bars {
            let notes: Vec<(usize, &Step)> = s.patterns[p].tracks[t].iter().enumerate().filter(|n| n.1.on()).collect();
            assert_eq!(notes.len(), idea.hits as usize);
            for (i, n) in &notes {
                let c = chord_at(&s, p, *i);
                assert!(CHORDS_ABOVE[c.1 as usize].iter().any(|a| (c.0 + a) % 12 == n.note % 12) || idea.follow == 2 && n.note % 12 == root(c.0, c.1) % 12);
                if idea.follow == 1 {
                    assert_eq!(n.note % 12, root(c.0, c.1) % 12);
                }
            }
        }
    }
    // Up is up.
    let mut s = Song::blank("up");
    s.patterns[4].tracks[CHORDS][0] = Step { note: 57, chord: 4, loud: 80, ..Step::EMPTY };
    let idea = Idea { hits: 4, out_of: 16, turn: 0, push: 1, follow: 3, octaves: 1, long: 3 };
    let notes = |s: &Song| s.patterns[4].tracks[5].iter().filter(|n| n.on()).map(|n| n.note).collect::<Vec<_>>();
    idea.write(&mut s, 5, 4..5, &[[Step::EMPTY; STEPS]; BARS], Step::EMPTY, 57);
    assert_eq!(notes(&s), [57, 60, 64, 67]);
    Idea { follow: 4, ..idea }.write(&mut s, 5, 4..5, &[[Step::EMPTY; STEPS]; BARS], Step::EMPTY, 57);
    assert_eq!(notes(&s), [67, 64, 60, 57]);
}

struct Bench {
    s: Studio,
    e: Engine,
}

impl Bench {
    fn new() -> Self {
        let mut s = Studio::new();
        s.open(Song::blank("Tune"), Home::New);
        let e = Engine::new(&s.song);
        let mut b = Bench { s, e };
        b.look();
        b
    }

    fn look(&mut self) {
        self.s.conduct(&mut self.e);
        self.s.watch(&mut self.e, 0);
    }

    fn keys(&mut self, keys: &str) {
        for c in keys.chars() {
            self.s.on_key(match c {
                '<' => Key::Left,
                '>' => Key::Right,
                '^' => Key::Up,
                '_' => Key::Down,
                '\n' => Key::Enter,
                '\x08' => Key::Backspace,
                '\x01'..='\x04' => Key::F(c as u8),
                c => Key::Char(c),
            });
            self.look();
        }
    }

    fn way(&self) -> Vec<String> { slots(&self.s.song, 0).iter().map(|c| c.map_or("-".into(), |c| chord_name(c.0, c.1))).collect() }
}

#[test]
fn the_page_does_what_it_says() {
    let mut b = Bench::new();
    let empty = b.s.song.patterns.clone();
    b.keys("\x018");
    assert_eq!(b.s.page, Page::Ideas);
    // Letters are chords, one to a bar.
    b.keys("ahdj");
    assert_eq!(b.way(), ["Am", "-", "F", "-", "C", "-", "G", "-"]);
    // One in the second half, with four notes; and out again.
    b.keys("<t");
    assert_eq!(b.way(), ["Am", "-", "F", "-", "C", "-", "G", "Em7"]);
    b.keys("<\x08");
    assert_eq!(b.way(), ["Am", "-", "F", "-", "C", "-", "G", "-"]);
    b.keys("__");
    let bar = |b: &Bench, p: usize, t: usize| (0..STEPS).filter(|i| b.s.song.patterns[p].tracks[t][*i].on()).collect::<Vec<_>>();
    assert_eq!(bar(&b, 0, CHORDS), [2, 6, 10, 14], "off the beat");
    // A new chord in a bar that is played in bits takes the whole bar.
    b.keys("<<<<<<<g");
    assert_eq!(b.way()[..4], ["Em", "Em", "F", "F"]);
    b.keys(",^^");
    assert_eq!(bar(&b, 0, CHORDS), [0]);
    assert_eq!(b.way(), ["Am", "-", "F", "-", "C", "-", "G", "-"], "turning it there and back changes nothing");

    // The bass: four hits, on the roots of these chords.
    b.keys("5>>>>");
    assert_eq!(bar(&b, 2, 4), [0, 4, 8, 12]);
    b.keys("_____>");
    let roots: Vec<&str> = (0..4).map(|p| note_name(b.s.song.patterns[p].tracks[4][0].note)).collect();
    assert_eq!(roots, ["A", "F", "C", "G"]);
    // Higher takes them along.
    let was = b.s.song.patterns[1].tracks[4][0].note;
    b.keys("x");
    assert_eq!(b.s.song.patterns[1].tracks[4][0].note, was + 12);
    b.keys("\x08");
    assert!(bar(&b, 0, 4).is_empty(), "as it was");

    // Only one bar, if that is wanted.
    b.keys("4>_>>>");
    assert!(!b.s.ideas.four);
    assert_eq!((bar(&b, 0, 3).len(), bar(&b, 1, 3).len()), (3, 0));

    // A surprise is one thing to take back, for one track or for all.
    let before = b.s.song.patterns.clone();
    b.keys("b");
    assert!((0..TRACKS).all(|t| (0..4).all(|p| !bar(&b, p, t).is_empty())));
    assert_eq!(b.s.song.head.rows[..4].iter().map(|r| r.pattern).collect::<Vec<_>>(), [0, 1, 2, 3], "it is a song now");
    b.keys(",");
    assert_eq!((b.s.song.patterns.clone(), b.s.song.head.row_count), (before.clone(), 1));
    b.keys("6\n");
    assert_ne!(b.s.song.patterns, before);
    b.keys(",");
    assert_eq!(b.s.song.patterns, before);
    for _ in 0..40 {
        b.keys(",");
    }
    assert_eq!(b.s.song.patterns, empty, "all the way back");
}

/// The four bars go round while the page is open, and only one after it.
#[test]
fn four_bars_go_round() {
    let mut b = Bench::new();
    b.keys("\x018ahdj ");
    let mut heard = vec![];
    let mut go = |b: &mut Bench, ticks: usize| {
        for _ in 0..ticks {
            b.e.render(&mut [0; 496]);
            b.look();
            if heard.last() != Some(&b.s.look.pattern) {
                heard.push(b.s.look.pattern);
            }
        }
        heard.clone()
    };
    assert_eq!(go(&mut b, 180), [0, 1, 2, 3, 0, 1]);
    b.keys("\x01");
    assert_eq!(go(&mut b, 160), [0, 1, 2, 3, 0, 1, 0], "back to the pattern on the page");
}

/// Whatever comes up can be listened to: neither silent nor shouting, and no track is lost.
#[test]
fn a_band_can_be_heard() {
    for seed in 0..12u32 {
        let mut s = Song::blank("b");
        for t in [7, 0, 1, 2, 3, 4, 5, 6] {
            ask(&mut s, t, BARS, seed);
        }
        s.head.row_count = 4;
        (0..4).for_each(|i| s.head.rows[i] = Row::new(4 + i as u8));
        let x = render(&s, From::Row(0), 8.0);
        let rms = (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt();
        assert!((1500.0..9000.0).contains(&rms), "seed {seed}: {rms}");
    }
}

/// Each bar once, whenever the screen happens to look. It looked at a wrong
/// moment once, and a bar came twice.
#[test]
fn no_bar_comes_twice() {
    for size in [16, 48, 256, 496, 512, 1000] {
        let mut b = Bench::new();
        b.keys("\x018ahdj ");
        // 120 beats a minute: a bar is 16,000 samples.
        let bar = 128_000 * 15 / b.s.song.head.tempo as usize;
        let mut heard = vec![b.e.pattern()];
        for _ in 0..bar * 8 / size {
            b.e.render(&mut vec![0; size]);
            b.look();
            // Twice in a row looks the same from outside: count by the bar.
            heard.push(b.e.pattern());
        }
        for (i, p) in heard.iter().enumerate() {
            let at = i * size;
            // Not at the seams, where a block belongs to both.
            if at % bar > 64 && at % bar < bar - 64 {
                assert_eq!(*p as usize, at / bar % 4, "looking every {size} samples, at {at}");
            }
        }
    }
}
