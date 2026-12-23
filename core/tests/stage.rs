//! A song played live, and the take that is kept: again, sample for sample.
mod common;

use std::sync::Arc;

use common::{wild, Dice};
use precursor_appkit_core::keys::Key;
use studio_core::engine::{Engine, From, Trick};
use studio_core::show::*;
use studio_core::song::*;
use studio_core::songs::SONGS;
use studio_core::studio::*;

fn some_act(d: &mut Dice, song: &Song) -> Act {
    match d.below(9) {
        0 | 1 => Act::Mutes(d.below(256) as u8 & d.below(256) as u8),
        2 | 3 => Act::Trick(d.below(TRICKS as u32) as u8),
        4 => Act::Sweep(d.below(201) as i32 as i8),
        5 => Act::Go(d.below(song.head.row_count as u32) as u8),
        6 => Act::Stay(d.below(2) == 0),
        _ => Act::Note { track: d.below(8) as u8, note: 40 + d.below(40) as u8, loud: d.below(101) as u8, chord: d.below(18) as u8 },
    }
}

fn fixed(a: Act) -> Act { if let Act::Sweep(s) = a { Act::Sweep(s.clamp(-100, 100)) } else { a } }

/// Whatever is done, at whatever moment, comes back as the same samples: after it
/// was saved and opened, and asked for in other portions.
#[test]
fn a_take_is_the_same_again() {
    let (mut moves, mut samples) = (0, 0);
    for round in 0..60 {
        let mut d = Dice(round + 7);
        let mut song = if round % 3 == 0 { SONGS[round as usize / 3 % SONGS.len()].song() } else { wild(&mut d) };
        let mut e = Engine::new(&song);
        e.mutes = d.below(256) as u8 & d.below(256) as u8;
        let before = e.mutes;
        e.play(From::Row(d.below(song.head.row_count as u32) as u8));
        let mut live = vec![];
        for _ in 0..40 {
            let from = live.len();
            live.resize(from + d.up_to(3000), 0);
            e.render(&mut live[from..]);
            e.act(fixed(some_act(&mut d, &song)));
        }
        e.stop();
        let from = live.len();
        live.resize(from + 9000, 0);
        e.render(&mut live[from..]);
        let show = e.keep().expect("something was done");
        assert_eq!((show.mutes, show.moves.len()), (before, 40));
        assert!(e.keep().is_none(), "once is enough");
        moves += show.moves.len();
        song.show = Some(Arc::new(show));

        let opened = Song::from_bytes(&song.to_bytes()).unwrap();
        assert_eq!(opened.show, song.show);
        song.show = opened.show;
        let mut e = Engine::new(&song);
        e.perform();
        assert!(e.performing());
        let mut again = vec![0; live.len()];
        let mut at = 0;
        while at < again.len() {
            let to = (at + 1 + d.up_to(5000)).min(again.len());
            e.render(&mut again[at..to]);
            at = to;
        }
        assert!(!e.performing() && !e.playing(), "it stops by itself");
        assert_eq!(e.taken(), None, "nothing new was done");
        if let Some(i) = (0..live.len()).find(|i| live[*i] != again[*i]) {
            panic!("round {round}: other samples from {i} of {}", live.len());
        }
        samples += live.len();
    }
    println!("{moves} moves, {samples} samples, all the same");
}

/// The part that is heard, bar by bar.
fn bars(e: &mut Engine, n: usize, mut at: impl FnMut(&mut Engine, usize)) -> Vec<u8> {
    let mut rows = vec![];
    let mut last = (99, 99);
    while rows.len() < n {
        e.render(&mut [0; 64]);
        let l = e.look(0);
        if last.1 == 15 && l.step == 0 || last.1 == 99 {
            rows.push(l.row);
        }
        if last.1 != l.step && l.step == 8 {
            at(e, rows.len());
        }
        last = (l.row, l.step);
    }
    rows
}

fn five_parts() -> Song {
    let mut s = Song::blank("scenes");
    s.head.tempo = 200;
    for (i, section) in [2, 0, 3, 0, 9].into_iter().enumerate() {
        s.head.rows[i] = Row { section, ..Row::new(i as u8) };
    }
    s.head.row_count = 5;
    s
}

#[test]
fn scenes_change_on_the_bar() {
    let mut e = Engine::new(&five_parts());
    e.play(From::Row(0));
    let rows = bars(&mut e, 12, |e, bar| match bar {
        2 => e.act(Act::Go(4)),
        3 => e.act(Act::Go(2)),
        4 => e.act(Act::Stay(true)),
        9 => e.act(Act::Stay(false)),
        _ => {}
    });
    assert_eq!(rows, [0, 1, 4, 2, 3, 2, 3, 2, 3, 4, 0, 1]);
    // Without names every part is a scene.
    let mut s = five_parts();
    s.head.rows.iter_mut().for_each(|r| r.section = 0);
    let mut e = Engine::new(&s);
    e.play(From::Row(0));
    let rows = bars(&mut e, 6, |e, bar| if bar == 2 || bar == 4 { e.act(Act::Stay(bar == 2)) });
    assert_eq!(rows, [0, 1, 1, 1, 2, 3]);
}

/// Drums only until the next bar, louder and louder, then a crash; and it is over.
#[test]
fn a_fill_leads_into_the_bar() {
    let mut s = Song::blank("fill");
    s.patterns[0].tracks[0][0] = Step { loud: 80, ..Step::EMPTY };
    let hits = |fill: bool| {
        let mut e = Engine::new(&s);
        e.play(From::Row(0));
        let mut all = vec![];
        let rows = bars(&mut e, 4, |e, bar| {
            if bar == 1 && fill {
                e.trick(Trick::Fill);
            }
            all.push(e.look(0).hits);
        });
        assert_eq!(rows.len(), 4);
        all
    };
    let (with, without) = (hits(true), hits(false));
    let extra = |bar: usize| (0..TRACKS).map(|t| with[bar][t] - without[bar][t]).collect::<Vec<_>>();
    // Snare on seven or eight steps, twice on the last four; hat in between, and at the crash.
    let e = extra(1);
    assert!((11..=12).contains(&e[1]) && (2..=3).contains(&e[2]) && e[3..].iter().all(|n| *n == 0), "{e:?}");
    assert_eq!(extra(2), extra(1), "after the bar all is as before");
}

struct Bench {
    s: Studio,
    e: Engine,
}

impl Bench {
    fn new(song: usize) -> Self {
        let mut s = Studio::new();
        s.open(SONGS[song].song(), Home::Given(song as u8));
        let e = Engine::new(&s.song);
        let mut b = Bench { s, e };
        b.wait(1);
        b
    }

    fn wait(&mut self, ticks: usize) {
        for _ in 0..ticks {
            self.e.render(&mut [0; 496]);
            self.look();
        }
    }

    fn look(&mut self) {
        self.s.conduct(&mut self.e);
        self.s.watch(&mut self.e, 0);
    }

    fn keys(&mut self, keys: &str) {
        for c in keys.chars() {
            if c == '~' {
                self.wait(10);
                continue;
            }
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
}

#[test]
fn the_stage_keeps_what_is_done() {
    let mut b = Bench::new(4);
    // Nothing was done: nothing to keep.
    b.keys("0 ~~ c");
    assert!(b.s.song.show.is_none() && b.s.edits == 0);
    // Silent from before the start; then things happen.
    b.keys("3 ~~1~^^~z~>~a~ ");
    assert_eq!(b.s.fresh.map(|f| f.1), Some(6));
    b.keys("c");
    b.look();
    let show = b.s.song.show.clone().unwrap();
    assert_eq!((show.mutes, show.moves.len(), show.moves[0].act), (1 << 2, 6, Act::Mutes(0b101)));
    assert_eq!((b.s.edits, b.s.fresh), (1, None));
    // Gone, and back.
    b.keys("\x08");
    assert!(b.s.song.show.is_none());
    b.keys(",");
    assert_eq!(b.s.song.show, Some(show.clone()));
    // Who is silent now doesn't matter to the take, nor the take to who is silent.
    let edits = b.s.edits;
    b.keys("135x");
    assert!(b.s.performing && b.s.mutes == 1 << 2);
    b.wait(24);
    assert_eq!(b.s.mutes, 0b101);
    while b.s.performing {
        b.wait(1);
    }
    b.look();
    assert_eq!((b.s.mutes, b.e.mutes, b.e.playing()), (1 << 4, 1 << 4, false));
    assert_eq!(b.s.edits, edits, "listening changes nothing");

    // Take over in the middle: what was, up to there, and what is done now.
    b.keys("x~~~2");
    assert!(!b.s.performing && b.e.playing());
    b.keys("~~ c");
    b.look();
    let new = b.s.song.show.clone().unwrap();
    let old = show.moves.iter().take_while(|m| new.moves.contains(m)).count();
    assert!(old >= 1 && new.moves.len() == old + 1, "{old} of {}", new.moves.len());
    assert_eq!(new.moves[old].act, Act::Mutes(0b111));
}

/// Seven hundred moves, then the take ends there. It never leaves out what it can't hold.
#[test]
fn a_full_take_ends() {
    let mut b = Bench::new(0);
    b.keys("0 ");
    for i in 0..MOVES + 50 {
        b.s.on_key(Key::Char((b'1' + i as u8 % 8) as char));
        b.wait(1);
    }
    let (steps, moves) = b.s.fresh.unwrap();
    b.keys("~~ c");
    b.look();
    let show = b.s.song.show.as_ref().unwrap();
    assert_eq!((show.moves.len(), show.end.step), (moves, steps));
    assert_eq!(moves, MOVES);
    assert!(Song::from_bytes(&b.s.song.to_bytes()).is_ok());
}

/// Bytes that were changed on the way are found out, or play something harmless.
#[test]
fn damaged_takes_are_refused() {
    let mut s = five_parts();
    let moves: Vec<Move> = (0..20).map(|i| Move { at: Moment { step: i, into: 3 }, act: Act::Go(1) }).collect();
    s.show = Some(Arc::new(Show { row: 0, mutes: 0, end: Moment { step: 30, into: 0 }, moves }));
    let good = s.to_bytes();
    assert_eq!(Song::from_bytes(&good).unwrap(), s);
    for i in 5..good.len() {
        let mut bad = good.clone();
        bad[i] ^= 0x11;
        assert!(Song::from_bytes(&bad).is_err(), "byte {i}");
        assert!(Song::from_bytes(&good[..i]).is_err(), "cut at {i}");
    }
    // Out of order, or after the end: not a take.
    for (step, into) in [(31, 0), (2, 0)] {
        let mut show = (**s.show.as_ref().unwrap()).clone();
        show.moves[19].at = Moment { step, into };
        s.show = Some(Arc::new(show));
        assert!(Song::from_bytes(&s.to_bytes()).is_err());
    }
}
