//! The keys, the shelf and the pictures, with things going wrong.
mod common;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};

use common::Dice;
use precursor_appkit_core::keys::Key;
use studio_core::desk::{Desk, Refused, Shelf, MOST};
use studio_core::engine::Engine;
use studio_core::picture::{Face, Picture};
use studio_core::screens::{self, DESIGNED_FOR};
use studio_core::show::*;
use studio_core::song::*;
use studio_core::songs::SONGS;
use studio_core::studio::*;

/// Counts what one thread holds.
struct Counting;
static WATCH: AtomicBool = AtomicBool::new(false);
static HELD: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
thread_local!(static MINE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if WATCH.load(SeqCst) && MINE.try_with(|m| m.get()).unwrap_or(false) {
            PEAK.fetch_max(HELD.fetch_add(l.size(), SeqCst) + l.size(), SeqCst);
        }
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if WATCH.load(SeqCst) && MINE.try_with(|m| m.get()).unwrap_or(false) {
            HELD.fetch_sub(l.size(), SeqCst);
        }
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOC: Counting = Counting;

type Files = Rc<RefCell<BTreeMap<String, Vec<u8>>>>;

/// A shelf that can be told to refuse.
#[derive(Clone, Default)]
struct Drawer {
    files: Files,
    broken: Rc<RefCell<bool>>,
}

impl Drawer {
    fn ok<T>(&self, x: T) -> Result<T, Refused> { if *self.broken.borrow() { Err(Refused) } else { Ok(x) } }

    fn songs(&self) -> usize { self.files.borrow().keys().filter(|k| k.starts_with("song.")).count() }
}

impl Shelf for Drawer {
    fn keys(&self) -> Result<Vec<String>, Refused> { self.ok(self.files.borrow().keys().cloned().collect()) }

    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, Refused> { self.ok(self.files.borrow().get(key).cloned()) }

    fn write(&mut self, key: &str, bytes: &[u8]) -> Result<(), Refused> {
        self.ok(())?;
        self.files.borrow_mut().insert(key.into(), bytes.into());
        Ok(())
    }

    fn delete(&mut self, key: &str) -> Result<(), Refused> {
        self.ok(())?;
        self.files.borrow_mut().remove(key);
        Ok(())
    }
}

fn canvas() -> Picture { Picture::new(DESIGNED_FOR.0, DESIGNED_FOR.1) }

struct Bench {
    desk: Desk<Drawer>,
    engine: Engine,
}

impl Bench {
    /// Somebody who has seen the welcome.
    fn new(b: &Drawer) -> Self {
        let mut b = Self::fresh(b);
        b.desk.studio.hello = None;
        b
    }

    fn fresh(b: &Drawer) -> Self {
        let desk = Desk::new(b.clone());
        let engine = Engine::new(&desk.studio.song);
        Bench { desk, engine }
    }

    fn keys(&mut self, keys: &str) {
        for c in keys.chars() {
            let key = match c {
                '~' => {
                    self.wait(1);
                    continue;
                }
                '<' => Key::Left,
                '>' => Key::Right,
                '^' => Key::Up,
                '_' => Key::Down,
                '\n' => Key::Enter,
                '\x08' => Key::Backspace,
                '\x01'..='\x04' => Key::F(c as u8),
                c => Key::Char(c),
            };
            self.key(key);
        }
    }

    fn key(&mut self, key: Key) -> Action {
        let a = self.desk.on_key(key);
        self.desk.studio.conduct(&mut self.engine);
        self.desk.studio.watch(&mut self.engine, 0);
        a
    }

    fn wait(&mut self, ticks: usize) {
        for _ in 0..ticks {
            self.engine.render(&mut [0; 496]);
            self.desk.tick(&mut self.engine, 0);
            self.desk.save_if_due();
        }
    }
}

fn random_key(d: &mut Dice) -> Key {
    match d.up_to(30) {
        0 => Key::Left,
        1 | 2 => Key::Right,
        3 => Key::Up,
        4 => Key::Down,
        5 | 6 => Key::Enter,
        7 => Key::Backspace,
        8 => Key::F(1),
        9 | 10 => Key::F(2),
        11 | 12 => Key::F(3),
        13 => Key::F(4),
        14 => Key::Char(['é', '\u{1F600}', '~', '_'][d.up_to(4)]),
        15 => Key::Char(b"90 ?"[d.up_to(4)] as char),
        16..=19 => Key::Char(b"nmNM"[d.up_to(4)] as char),
        20 => Key::Char(b",.,!"[d.up_to(4)] as char),
        _ => Key::Char((32 + d.up_to(95) as u8) as char),
    }
}

/// Whatever is pressed, on whatever screen, with a shelf that fails now and
/// then: nothing breaks, the song stays one that can be saved, words fit.
#[test]
fn random_keys() {
    let mut seen = std::collections::BTreeSet::new();
    let mut picture = canvas();
    for round in 0..40 {
        let mut d = Dice(round + 100);
        let shelf = Drawer::default();
        let mut b = Bench::new(&shelf);
        for i in 0..1500 {
            if d.up_to(60) == 0 {
                *shelf.broken.borrow_mut() ^= true;
            }
            b.key(random_key(&mut d));
            if d.up_to(3) == 0 {
                b.wait(d.up_to(4));
            }
            let s = &b.desk.studio;
            seen.insert(format!("{:?}", s.page));
            assert!(s.track < TRACKS && s.step < STEPS && (s.pattern as usize) < PATTERNS && s.place < PLACES);
            assert!(s.row < ROWS && s.row <= s.song.head.row_count as usize && s.pick < s.picks());
            assert!(Picture::width(&s.say, Face::Small) <= 318, "too long: {}", s.say);
            if i % 7 == 0 {
                screens::draw(s, &mut picture);
                let back = Song::from_bytes(&s.song.to_bytes());
                assert!(back.is_ok_and(|b| b.head == s.song.head && b.patterns == s.song.patterns), "round {round} key {i}");
            }
        }
        assert!(shelf.songs() <= MOST);
        for (k, v) in shelf.files.borrow().iter().filter(|f| f.0.starts_with("song.")) {
            assert!(Song::from_bytes(v).is_ok(), "{k}");
        }
    }
    assert_eq!(seen.len(), 13, "{seen:?}");
}

/// The first minute: a song plays, a new one is made up, it is played on stage and kept.
#[test]
fn the_first_minute() {
    let shelf = Drawer::default();
    let mut b = Bench::fresh(&shelf);
    b.keys(" ~~~ad~~");
    assert!(b.desk.studio.playing() && b.desk.studio.hello == Some(0));
    b.keys("\n~~");
    let s = &b.desk.studio;
    assert_eq!((s.hello, s.page, s.playing(), s.song.head.name.as_str(), s.song.bars()), (Some(1), Page::Ideas, true, "First song", 4));
    let first = s.song.clone();
    assert!(first.patterns[..4].iter().all(|p| p.tracks[..6].iter().all(|t| t.iter().any(|s| s.on()))));
    b.keys("b~~~");
    assert!(b.desk.studio.song != first && b.desk.studio.hello == Some(1));
    let mine = b.desk.studio.song.clone();
    b.keys("0");
    b.wait(200);
    let s = &b.desk.studio;
    assert!(s.hello == Some(2) && s.page == Page::Stage && s.look.song, "on stage it is the whole song");
    b.keys("m~~z~~1~~~1~~\x04");
    // It plays on, and whoever looks for the song finds it.
    b.keys("\x03\x03");
    assert!(b.desk.studio.playing() && b.desk.studio.shelf.iter().any(|n| n.as_str() == "First song"));
    assert_eq!(b.desk.studio.pick, SONGS.len() + 1);
    b.keys("\x04\x04");
    assert_eq!(b.desk.studio.hello, None);
    b.keys(" ");
    b.wait(300);
    // Another day: the song is there, and nobody says welcome again.
    let c = Bench::fresh(&shelf);
    assert!(c.desk.studio.hello.is_none() && c.desk.studio.song.patterns == mine.patterns);

    // It never gets in the way: any other key does what it always does.
    for key in "bcnmvzx?,.123456789!BCVNM0<>^_\x01\x02\x03".chars() {
        let (mut a, mut b) = (Bench::fresh(&Drawer::default()), Bench::new(&Drawer::default()));
        a.keys(&key.to_string());
        b.keys(&key.to_string());
        assert!(a.desk.studio.hello.is_none() && a.desk.studio.page == b.desk.studio.page && a.desk.studio.song == b.desk.studio.song, "{key}");
    }
    let mut a = Bench::fresh(&Drawer::default());
    assert_eq!(a.desk.studio.on_key(Key::F(4)), Action::Leave);
    // Whatever is pressed after it has made a song.
    for round in 0..40 {
        let mut d = Dice(round);
        let mut b = Bench::fresh(&Drawer::default());
        let mut p = canvas();
        b.keys("\n");
        for _ in 0..80 {
            b.key(random_key(&mut d));
            b.wait(1);
            screens::draw(&b.desk.studio, &mut p);
        }
    }
}

/// How far around a jump the ruler looks.
const NEAR: usize = 450;

/// Places where one sample jumps out of a sound that is smooth before and after
/// it: what a gap, a wrong number or a hard cut sounds like. A drum also jumps,
/// but then goes on. The edges of a low saw come back with every wave.
fn crackles(x: &[i16]) -> Vec<usize> {
    let bend = |i: usize| (x[i - 1] as i32 - 2 * x[i] as i32 + x[i + 1] as i32).abs();
    let most = |r: std::ops::Range<usize>| r.map(bend).max().unwrap();
    (NEAR..x.len() - NEAR)
        .filter(|i| {
            let b = bend(*i);
            b > 1500 && b > 5 * most(i - 40..i - 2) && b > 5 * most(i + 3..i + 40) && b > 3 * most(i - NEAR + 1..i - 40) && b > 3 * most(i + 40..i + NEAR - 1)
        })
        .collect()
}

/// A day of music while somebody presses anything at all:
/// `cargo test --release --test desk a_day -- --ignored --nocapture`.
#[test]
#[ignore]
fn a_day() {
    let hours: usize = std::env::var("HOURS").ok().and_then(|h| h.parse().ok()).unwrap_or(24);
    let seed: u64 = std::env::var("SEED").ok().and_then(|h| h.parse().ok()).unwrap_or(5);
    let threads: Vec<_> = (0..2)
        .map(|half| {
            std::thread::spawn(move || {
                let (mut found, mut keys, mut loud, mut played, mut most) = (vec![], 0u64, 0i32, 0u64, 0);
                for hour in (half..hours).step_by(2) {
                    let mut d = Dice(hour as u64 * 77 + seed);
                    let mut b = Bench::fresh(&Drawer::default());
                    b.desk.studio.microphone = true;
                    let (mut p, mut shown) = (canvas(), canvas());
                    let mut x = vec![0i16; 2 * NEAR];
                    let mut wait = 0;
                    for tick in 0..3600 * 8000 / 496 {
                        if wait == 0 {
                            b.desk.studio.now = tick * 62;
                            b.key(random_key(&mut d));
                            keys += 1;
                            // It should play, most of the time.
                            if !b.desk.studio.playing() && d.up_to(3) == 0 {
                                b.key(Key::Char(' '));
                            }
                            wait = [1, 2, 4, 8, 20, 60][d.up_to(6)];
                        }
                        wait -= 1;
                        let at = x.len();
                        x.resize(at + 496, 0);
                        b.engine.render(&mut x[at..]);
                        if b.engine.listening() {
                            b.engine.hear(&std::array::from_fn::<i16, 496, _>(|i| ((i * 37 % 101) as i16 - 50) * 60));
                        }
                        if b.desk.tick(&mut b.engine, 0) | b.desk.save_if_due() {
                            screens::draw(&b.desk.studio, &mut p);
                            let mut boxes = 0;
                            p.changes(&mut shown, |_, _| boxes += 1);
                            most = most.max(boxes);
                        }
                        played += b.desk.studio.playing() as u64;
                        loud = loud.max(x[at..].iter().map(|v| (*v as i32).abs()).max().unwrap());
                        if x.len() > 8000 {
                            found.extend(crackles(&x).iter().map(|i| (hour, tick, *i, b.desk.studio.page, b.desk.studio.song.head.name.as_str().to_string())));
                            x.drain(..x.len() - 2 * NEAR);
                        }
                    }
                }
                (found, keys, loud, played, most)
            })
        })
        .collect();
    let (mut all, mut keys, mut loud, mut played) = (vec![], 0, 0, 0);
    for t in threads {
        let t = t.join().unwrap();
        println!("most boxes {}", t.4);
        all.extend(t.0);
        (keys, loud, played) = (keys + t.1, loud.max(t.2), played + t.3);
    }
    println!("{hours} hours, {} of them playing, {keys} keys, {loud} at the loudest, {} crackles", played * 62 / 3_600_000, all.len());
    all.iter().take(20).for_each(|f| println!("{f:?}"));
    assert!(all.is_empty() && loud <= 32_000);
}

/// The ruler for that: it hears one bad sample in a smooth sound, always. In
/// loud music full of hats it only hears a few in a hundred, so it finds what
/// goes wrong again and again, and may miss what goes wrong once.
#[test]
fn crackles_are_found() {
    let smooth: Vec<i16> = (0..4000).map(|i| ((i as f64 * 0.2).sin() * 9000.0) as i16).collect();
    assert!(crackles(&smooth).is_empty());
    for i in (500..3500).step_by(7) {
        let mut x = smooth.clone();
        x[i] += 4000;
        assert!(!crackles(&x).is_empty());
    }
    let (mut bad, mut gaps) = (0, 0);
    for s in &SONGS {
        let mut e = Engine::new(&s.song());
        e.play(studio_core::engine::From::Row(0));
        let mut x = vec![0; 400_000];
        e.render(&mut x);
        assert!(crackles(&x).is_empty());
        for at in (1000..398_000).step_by(3989) {
            let mut y = x[at - 500..at + 900].to_vec();
            y[500] = y[500].wrapping_add(6000);
            bad += !crackles(&y).is_empty() as i32;
            y.copy_from_slice(&x[at - 500..at + 900]);
            y[500..756].fill(0);
            gaps += !crackles(&y).is_empty() as i32;
        }
    }
    println!("in loud music: {bad} of 980 bad samples and {gaps} of 980 gaps found");
    assert!(bad > 0 && gaps > 0);
}

/// Different people get different first songs.
#[test]
fn nobody_gets_the_same() {
    let songs: Vec<Song> = (0..20)
        .map(|i| {
            let mut b = Bench::fresh(&Drawer::default());
            b.desk.studio.now = 5000 + i * 37;
            b.keys("\n");
            b.desk.studio.song.clone()
        })
        .collect();
    for (i, a) in songs.iter().enumerate() {
        assert!(songs[..i].iter().all(|b| a != b));
    }
}

/// When a tick says that nothing new is to be seen, the picture is the same.
#[test]
fn a_tick_draws_what_moved() {
    let (mut p, mut last) = (canvas(), canvas());
    let (mut spared, mut all) = (0, 0);
    for round in 0..60 {
        let mut d = Dice(round);
        let mut b = Bench::fresh(&Drawer::default());
        for _ in 0..150 {
            b.key(random_key(&mut d));
            if !b.desk.studio.playing() && d.up_to(3) > 0 {
                b.key(Key::Char(' '));
            }
            screens::draw(&b.desk.studio, &mut last);
            for _ in 0..d.up_to(12) {
                b.engine.render(&mut [0; 496]);
                let new = b.desk.tick(&mut b.engine, 0) | b.desk.save_if_due();
                screens::draw(&b.desk.studio, &mut p);
                all += 1;
                if !new {
                    spared += 1;
                    assert!(p == last, "round {round}: something moved on {:?}", b.desk.studio.page);
                }
                std::mem::swap(&mut p, &mut last);
            }
        }
    }
    println!("{spared} of {all} drawings spared");
}

/// Back through everything, then forward through everything.
#[test]
fn undo_goes_all_the_way() {
    let mut cuts = 0;
    for round in 0..30 {
        let mut d = Dice(round);
        let mut b = Bench::new(&Drawer::default());
        let first = b.desk.studio.song.clone();
        for _ in 0..120 {
            // Not the shelf, not undo, no typing.
            let key = random_key(&mut d);
            let shelf = key == Key::F(3) && b.desk.studio.page == Page::Song;
            let typing = key == Key::Enter && b.desk.studio.setting == Some(0);
            if !matches!(key, Key::Char(',' | '.')) && !shelf && !typing {
                b.key(key);
            }
        }
        b.desk.studio.shut_door();
        let last = b.desk.studio.song.clone();
        let mut n = 0;
        while !b.desk.studio.say.starts_with("Nothing left to undo.") {
            b.keys(",");
            n += 1;
        }
        // Six seconds of old recordings are too much to remember; it says so.
        let cut = b.desk.studio.say.contains("forgotten");
        cuts += cut as u32;
        assert!(cut || b.desk.studio.song == first, "round {round} after {n}");
        while b.desk.studio.say != "Nothing to do again." {
            b.keys(".");
        }
        assert!(b.desk.studio.song == last, "round {round}");
    }
    assert!(cuts <= 2, "{cuts} of 30 forgot something");
}

#[test]
fn turning_is_one_change() {
    let mut b = Bench::new(&Drawer::default());
    let first = b.desk.studio.song.clone();
    b.keys("5\x02>>^^^^^^mmm");
    assert!(b.desk.studio.song != first);
    b.keys(",");
    assert!(b.desk.studio.song == first);
}

/// The first change to a song that came with it makes a song of one's own, and
/// that one is there again next time.
#[test]
fn songs_are_kept() {
    let shelf = Drawer::default();
    let mut b = Bench::new(&shelf);
    b.keys(">\n");
    let song = b.desk.studio.song.clone();
    assert_eq!(shelf.songs(), 0, "not while keys come");
    b.wait(80);
    assert_eq!(shelf.songs(), 1);
    assert_eq!(b.desk.studio.song.head.name.as_str(), "My night bus");
    assert!(!b.desk.busy());
    // Undoing the edit doesn't bring the old name back.
    b.keys(",");
    assert_eq!(b.desk.studio.song.head.name.as_str(), "My night bus");
    b.keys(".");
    b.wait(80);
    assert_eq!(shelf.songs(), 1, "the same place again");
    let again = Bench::new(&shelf);
    assert_eq!(again.desk.studio.song.patterns, song.patterns);
    assert_eq!(again.desk.studio.home, Home::Own);
    // Another from the same start gets another name; the six are untouched.
    let mut b = again;
    b.keys("\x03\x03^^^^^^^^");
    b.desk.studio.pick = 0;
    b.keys("\n>\n");
    b.wait(80);
    assert_eq!(b.desk.studio.shelf.iter().map(|n| n.as_str().to_string()).collect::<Vec<_>>(), ["My night bus", "My night bus 2"]);
    // Asked, and answered with no; then with yes.
    b.keys("\x03\x03");
    b.desk.studio.pick = SONGS.len() + 1;
    b.keys("\x08x");
    assert_eq!(shelf.songs(), 2);
    b.keys("\x08\n\x01");
    assert_eq!(shelf.songs(), 1);
}

/// While music plays saving waits, but not for ever.
#[test]
fn saving_waits_for_the_music() {
    let shelf = Drawer::default();
    let mut b = Bench::new(&shelf);
    b.keys(" >\n");
    b.wait(900);
    assert_eq!(shelf.songs(), 0);
    b.wait(100);
    assert_eq!(shelf.songs(), 1);
}

/// A failing memory never costs the open song, and it says so.
#[test]
fn a_failed_save_loses_nothing() {
    let shelf = Drawer::default();
    let mut b = Bench::new(&shelf);
    b.keys(">\n");
    let song = b.desk.studio.song.clone();
    *shelf.broken.borrow_mut() = true;
    b.wait(80);
    assert_eq!(b.desk.studio.say, "Couldn't save. It will try again.");
    // Opening another now would lose it.
    b.keys("\x03\x03__\n");
    assert!(b.desk.studio.song == song);
    *shelf.broken.borrow_mut() = false;
    b.keys("\x01");
    b.wait(600);
    assert_eq!(shelf.songs(), 1);
    // A full shelf.
    let full = Drawer::default();
    for i in 0..MOST {
        full.files.borrow_mut().insert(format!("song.{i:02}"), Song::blank("x").to_bytes());
    }
    let before = full.files.borrow().clone();
    let mut b = Bench::new(&full);
    b.keys(">\n");
    b.wait(80);
    assert!(b.desk.studio.say.contains("24 songs"), "{}", b.desk.studio.say);
    assert_eq!(*full.files.borrow(), before);
}

/// Songs from the future and broken ones are shown, never opened, never written over.
#[test]
fn old_and_damaged_songs() {
    let good = SONGS[3].song().to_bytes();
    let mut newer = good.clone();
    newer[4] += 1;
    let shelf = Drawer::default();
    let bad: Vec<Vec<u8>> = vec![vec![], b"STUD".to_vec(), good[..200].to_vec(), newer, vec![0xff; 5000]];
    for (i, b) in bad.iter().enumerate() {
        shelf.files.borrow_mut().insert(format!("song.{i:02}"), b.clone());
    }
    shelf.files.borrow_mut().insert("open".into(), b"song.02".to_vec());
    let mut b = Bench::new(&shelf);
    assert_eq!(b.desk.studio.home, Home::Given(0));
    assert!(b.desk.studio.say.contains("damaged"));
    for i in 0..bad.len() {
        b.desk.studio.page = Page::Songs;
        b.desk.studio.pick = SONGS.len() + 1 + i;
        b.keys("\n");
        assert!(b.desk.studio.say.contains("left"), "{i}: {}", b.desk.studio.say);
    }
    b.keys("\x01>\n");
    b.wait(80);
    for (i, was) in bad.iter().enumerate() {
        assert_eq!(&shelf.files.borrow()[&format!("song.{i:02}")], was);
    }
    assert_eq!(shelf.songs(), bad.len() + 1);
    // Any single wrong byte is noticed.
    for i in 0..good.len() {
        let mut x = good.clone();
        x[i] ^= 1 << (i % 8);
        assert!(Song::from_bytes(&x).is_err(), "byte {i}");
    }
}

/// The song of a base that was closed doesn't stay on the screen.
#[test]
fn a_closed_base_takes_its_song_along() {
    let shelf = Drawer::default();
    let mut b = Bench::new(&shelf);
    b.keys(">\n");
    b.wait(80);
    shelf.files.borrow_mut().clear();
    b.desk.reload();
    assert_eq!(b.desk.studio.home, Home::Given(0));
    assert!(b.desk.studio.shelf.is_empty());
}

/// A beat plays; a step is put in; the beat goes on and has the step in it.
#[test]
fn a_beat_changes_while_it_plays() {
    let (mut a, mut b) = (Bench::new(&Drawer::default()), Bench::new(&Drawer::default()));
    let take = |x: &mut Bench, n: usize| {
        let mut out = vec![0i16; n];
        x.engine.render(&mut out);
        out
    };
    a.keys(" ");
    b.keys(" ");
    let bar = 4 * 60 * 8000 / 88;
    assert_eq!(take(&mut a, bar / 4), take(&mut b, bar / 4));
    // Four steps have gone by. A snare on the ninth.
    b.keys("2>>>>>>>>");
    assert!(!b.desk.studio.here().on() || b.desk.studio.step == 8);
    let had = b.desk.studio.here().on();
    b.keys("\n");
    assert_ne!(b.desk.studio.here().on(), had);
    // Nothing differs before the ninth step, and the clock doesn't stumble.
    let quarter = bar / 4 - 200;
    assert_eq!(take(&mut a, quarter), take(&mut b, quarter));
    assert_ne!(take(&mut a, 2000), take(&mut b, 2000));
    assert!(b.desk.studio.playing());
    assert_eq!(a.engine.look(0).step, b.engine.look(0).step);
}

/// What is played while writing ends up on the step that is heard.
#[test]
fn playing_writes() {
    let mut b = Bench::new(&Drawer::default());
    b.desk.studio.page = Page::Songs;
    b.desk.studio.pick = SONGS.len();
    b.keys("\n5cad");
    let t = &b.desk.studio.song.patterns[0].tracks[4];
    assert!(t[0].on() && t[1].on() && !t[2].on() && t[1].note > t[0].note);
    b.keys(" ");
    while b.engine.look(0).step < 6 {
        b.engine.render(&mut [0; 64]);
    }
    b.wait(0);
    b.desk.studio.watch(&mut b.engine, 0);
    b.keys("g");
    let t = &b.desk.studio.song.patterns[0].tracks[4];
    assert!(t[6].on(), "{:?}", t.iter().map(|s| s.on()).collect::<Vec<_>>());
}

/// Only the held step gets the knob.
#[test]
fn a_held_step_keeps_its_own_knobs() {
    let mut b = Bench::new(&Drawer::default());
    let old = b.desk.studio.song.clone();
    b.keys("1v>>>>>>^^");
    let new = &b.desk.studio.song;
    assert_eq!(new.head, old.head);
    assert_eq!(new.patterns[0].tracks[0][0].held(6), Some(old.head.patches[0].knobs[6] + 10));
    let others = (0..STEPS * TRACKS).filter(|i| new.patterns[0].tracks[i / STEPS][i % STEPS] != old.patterns[0].tracks[i / STEPS][i % STEPS]);
    assert_eq!(others.count(), 1);
    b.keys("\x08");
    assert!(b.desk.studio.song == old);
}

/// Nothing large may go from light to dark and back more than three times a
/// second. Tiles of 42 by 42 dots, and the whole screen; a change counts when a
/// tenth of the dots turn over; eight ticks and a half are half a second.
#[test]
fn nothing_flashes() {
    let mut p = canvas();
    let mut worst = (0, String::new());
    let mut pages = BTreeMap::new();
    for (n, song) in SONGS.iter().enumerate() {
        for page in ["", "0", "9", "\x03", "\x02", "\x01", "8\x01", "\x03c", "metronome", "lesson"] {
            let mut b = Bench::new(&Drawer::default());
            b.desk.studio.page = Page::Songs;
            b.desk.studio.pick = n;
            b.keys("\n");
            if page.len() < 3 {
                b.keys(page);
            }
            b.keys("\x03 ");
            b.desk.studio.page = Page::Beat;
            match page {
                // As fast as it goes, one beat to a bar.
                "metronome" => b.keys(["\x03\x03nMMMMMMMMMMMMMMMMMMMM_NNN ", "\x03\x03nMMMMMMMMMMMMMMMMMMMM_<<___> "][n % 2]),
                "lesson" => b.keys("\x03\x03b \x01b\x01"),
                _ => b.keys(page),
            }
            // Tile by tile: how dark, over 25 seconds.
            let mut dark = vec![vec![]; 8 * 12 + 1];
            for i in 0..400 {
                if i % 97 == 96 && page == "0" {
                    b.keys(["bz", "n>", "mv", "3", "^^^"][i / 97 % 5]);
                }
                b.wait(1);
                screens::draw(&b.desk.studio, &mut p);
                let mut all = 0;
                for (t, d) in dark[..96].iter_mut().enumerate() {
                    let (x, y) = (t as i32 % 8 * 42, t as i32 / 8 * 42);
                    let k = (0..42 * 42).filter(|i| p.get(x + i % 42, y + i / 42)).count();
                    all += k;
                    d.push(k as i32 * 100 / (42 * 42));
                }
                dark[96].push(all as i32 * 100 / (DESIGNED_FOR.0 * DESIGNED_FOR.1));
            }
            for (t, d) in dark.iter().enumerate() {
                // Turning points at least a tenth apart, in any second.
                let mut turns = vec![];
                let (mut last, mut up) = (d[0], None);
                for (i, v) in d.iter().enumerate() {
                    match up {
                        _ if (v - last).abs() < 10 => {
                            // Follow on in the same direction.
                            if up == Some(true) && *v > last || up == Some(false) && *v < last {
                                last = *v;
                            }
                        }
                        _ => {
                            let now = *v > last;
                            if up != Some(now) {
                                turns.push(i);
                            }
                            up = Some(now);
                            last = *v;
                        }
                    }
                }
                let most = turns.iter().map(|a| turns.iter().filter(|b| (*a..a + 16).contains(b)).count()).max().unwrap_or(0);
                let w = pages.entry(page).or_insert(0);
                *w = most.max(*w);
                if most > worst.0 {
                    worst = (most, format!("{} page {page:?} tile {t}", song.name));
                }
            }
        }
    }
    println!("most turns in a second: {worst:?} {pages:?}");
    // Three flashes are six turns.
    assert!(worst.0 <= 6, "{worst:?}");
}

/// What it takes in memory, and to send the pictures.
#[test]
fn it_is_small_and_quick() {
    MINE.with(|m| m.set(true));
    WATCH.store(true, SeqCst);
    let shelf = Drawer::default();
    let mut b = Bench::new(&shelf);
    let (mut p, mut shown) = (canvas(), canvas());
    let mut d = Dice(5);
    for _ in 0..3000 {
        b.key(random_key(&mut d));
        b.wait(1);
        screens::draw(&b.desk.studio, &mut p);
        p.changes(&mut shown, |_, _| {});
    }
    // A take as long as they come, every recording full, some more in the past, and a new one on its way.
    b.desk.studio.microphone = true;
    b.keys("\x04\x04\x04\x01");
    let s = &mut b.desk.studio;
    (s.page, s.track, s.reel, s.item, s.ready) = (Page::Tapes, 5, 0, 7, 1);
    b.keys("\n>\n^^^^^^^>_______\n^^^^^^^>_______>>\n^^^^^^^>_______\n__^^^^\n");
    let moves = vec![Move { at: Moment::default(), act: Act::Go(0) }; MOVES];
    b.desk.studio.song.show = Some(Arc::new(Show { row: 0, mutes: 0, end: Moment::default(), moves }));
    b.engine.hear(&[9000; 20_000]);
    b.wait(100);
    let used: usize = b.desk.studio.song.tapes.iter().flatten().map(|t| t.len()).sum();
    WATCH.store(false, SeqCst);
    // The files are on flash, not in memory.
    let files: usize = shelf.files.borrow().values().map(|f| f.len()).sum();
    println!("most memory: {} KB, {} KB of it recordings; files {} KB", (PEAK.load(SeqCst) - files) / 1024, used / 1024, files / 1024);
    assert!(used > 40_000 && PEAK.load(SeqCst) - files < 340 * 1024, "{used} {}", PEAK.load(SeqCst));

    for page in ["", "0", "9", "\x03", "\x02", "\x01"] {
        b.desk.studio.page = Page::Songs;
        b.desk.studio.pick = 1;
        b.keys("\n");
        if b.desk.studio.playing() {
            b.keys(" ");
        }
        b.keys("0 ");
        b.desk.studio.page = Page::Beat;
        b.keys(page);
        b.wait(200);
        let (mut boxes, mut dots, mut most) = (0, 0, 0);
        for _ in 0..200 {
            b.wait(1);
            screens::draw(&b.desk.studio, &mut p);
            let mut now = 0;
            p.changes(&mut shown, |a, _| {
                boxes += 1;
                now += 1;
                dots += (a.x1 - a.x0) * (a.y1 - a.y0);
            });
            most = most.max(now);
        }
        println!("{:?} playing: {} boxes and {} dots a tick, at most {most} boxes", b.desk.studio.page, boxes / 200, dots / 200);
    }
}

/// Writes a save for this version, to be kept: `SAVE=0.N.0 cargo test --test desk write_a_save -- --ignored`.
#[test]
#[ignore]
fn write_a_save() {
    let name = std::env::var("SAVE").expect("SAVE=0.N.0");
    let shelf = Drawer::default();
    let mut b = Bench::new(&shelf);
    // A given song, a new step, a held knob, a changed sound, a verse
    // copied to the front, a track taken out, a section renamed.
    b.keys("8\x02\x02_______\n\x042>>\n>>>>\n5v>>^^^v\x02>>>>__\x03>>>>BBC<<<<<<<V3\nbbbmm");
    // And played live: one silent, a fill, another scene. The take is kept.
    b.keys("0 ~~~~~~1~~~~~~z~~~>~~~~ ~c~");
    b.wait(80);
    for (k, v) in shelf.files.borrow().iter() {
        std::fs::write(format!("tests/saves/{name}.{k}"), v).unwrap();
    }
}

/// One real save of every version there was. They all open, with what was in them.
#[test]
fn old_saves_open() {
    let mut versions = 0;
    for f in std::fs::read_dir("tests/saves").unwrap() {
        let path = f.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_string();
        let Some(version) = name.strip_suffix(".song.00") else { continue };
        versions += 1;
        let shelf = Drawer::default();
        shelf.files.borrow_mut().insert("song.00".into(), std::fs::read(&path).unwrap());
        shelf.files.borrow_mut().insert("open".into(), b"song.00".to_vec());
        // Its recordings, from 0.3.0 on.
        for f in std::fs::read_dir("tests/saves").unwrap() {
            let path = f.unwrap().path();
            if let Some(key) = path.file_name().unwrap().to_str().unwrap().strip_prefix(&format!("{version}.")).filter(|k| k.starts_with("tape.")) {
                shelf.files.borrow_mut().insert(key.into(), std::fs::read(&path).unwrap());
            }
        }
        let b = Bench::new(&shelf);
        let (s, given) = (&b.desk.studio, SONGS[0].song());
        assert_eq!((s.home, s.song.head.name.as_str()), (Home::Own, "My night bus"), "{version}: {}", s.say);
        assert_ne!(s.song, given);
        // Everything but the few things that were changed is as it was given.
        assert_eq!(s.song.head.patches[6], given.head.patches[6], "{version}");
        if version.starts_with("0.1.") || version.starts_with("0.2.") {
            assert_eq!(s.song.head.patches[7], given.head.patches[7], "{version}");
        } else {
            assert_eq!(s.song.tapes[0].as_ref().unwrap().name.as_str(), "Boots and cats", "{version}");
            assert_eq!(s.song.pieces(&s.song.head.patches[7]), 8, "{version}");
        }
        // Takes came with 0.7.0.
        let take = s.song.show.as_ref().map(|t| t.moves.iter().map(|m| m.act).collect::<Vec<_>>());
        let before = ["0.1.", "0.2.", "0.3.", "0.4.", "0.5.", "0.6."].iter().any(|v| version.starts_with(v));
        match take {
            None => assert!(before, "{version}"),
            Some(t) => assert!(!before && matches!(t[..], [Act::Mutes(1), Act::Trick(3), Act::Go(_)]), "{version}: {t:?}"),
        }
        // Sections came with 0.4.0. Before it a song has none.
        let old = ["0.1.", "0.2.", "0.3."].iter().any(|v| version.starts_with(v));
        assert_eq!(s.song.head.section_name(0).is_empty(), old, "{version}");
        assert_eq!((s.song.head.push, s.song.head.low, s.song.head.high), (50, 50, 50), "{version}");
        assert_eq!((s.song.head.room, s.song.head.tape), (0, 0), "{version}");
        assert_eq!(s.song.patterns[3], given.patterns[3], "{version}");
        assert_eq!(Song::from_bytes(&s.song.to_bytes()).unwrap().head, s.song.head);
    }
    assert!(versions >= 10);
}

/// Levels that somebody spoilt come out right again, and one key undoes it.
#[test]
fn balance_listens() {
    for (n, song) in SONGS.iter().enumerate() {
        let mut b = Bench::new(&Drawer::default());
        b.desk.studio.page = Page::Songs;
        b.desk.studio.pick = n;
        b.keys("\n9b");
        assert!(b.desk.studio.say.starts_with("Play a few"), "{}", b.desk.studio.say);
        // Kick far down, lead far up.
        b.keys("1______________6^^^^^^^^");
        let spoilt = b.desk.studio.song.clone();
        let was: Vec<i32> = SONGS[n].song().head.patches.iter().map(|p| p.knobs[knob::LEVEL] as i32).collect();
        b.keys("\x03 ");
        b.wait(16 * 40);
        b.keys("9b");
        assert!(b.desk.studio.say.starts_with("Balanced"), "{}: {}", song.name, b.desk.studio.say);
        let now: Vec<i32> = b.desk.studio.song.head.patches.iter().map(|p| p.knobs[knob::LEVEL] as i32).collect();
        println!("{:14} {was:?} -> {now:?}", song.name);
        assert!(now[0] > spoilt.head.patches[0].knobs[knob::LEVEL] as i32 + 10, "{}", song.name);
        assert!(now[5] < spoilt.head.patches[5].knobs[knob::LEVEL] as i32, "{}", song.name);
        // Once more, and hardly anything moves.
        b.wait(16 * 40);
        b.keys("b");
        let then: Vec<i32> = b.desk.studio.song.head.patches.iter().map(|p| p.knobs[knob::LEVEL] as i32).collect();
        assert!(now.iter().zip(&then).all(|(a, b)| (a - b).abs() <= 8), "{}: {now:?} {then:?}", song.name);
        b.keys(",,");
        assert_eq!(b.desk.studio.song, spoilt);
    }
}

#[test]
fn only_this_one() {
    let mut b = Bench::new(&Drawer::default());
    b.keys("92\n5v");
    assert_eq!(b.engine.mutes, !(1 << 4));
    b.keys(">v");
    assert_eq!(b.engine.mutes, !(1 << 5));
    b.keys("v");
    assert_eq!(b.engine.mutes, 1 << 1, "the snare was silent before");
}

/// The volume belongs to the device, not to the song.
#[test]
fn volume_is_kept() {
    let shelf = Drawer::default();
    let mut b = Bench::new(&shelf);
    b.keys("9<__________");
    b.wait(80);
    let v = b.desk.studio.volume;
    assert!(v < 90 && shelf.songs() == 0);
    assert_eq!(Bench::new(&shelf).desk.studio.volume, v);
    b.keys("NNNNNNNNNN ");
    let mut out = [1; 8000];
    b.engine.render(&mut out);
    assert_eq!((b.desk.studio.volume, out[4000..].iter().all(|x| *x == 0)), (0, true));
}

/// The sound check plays its own thing and leaves the song alone.
#[test]
fn sound_check() {
    let mut b = Bench::new(&Drawer::default());
    let song = b.desk.studio.song.clone();
    b.keys("5!9c\n");
    let mut out = vec![0; 16000];
    b.engine.render(&mut out);
    assert!(b.engine.playing() && out.iter().any(|x| x.abs() > 3000));
    b.keys("nm\x08,");
    b.keys("\x04");
    assert!(!b.engine.playing() && b.desk.studio.page == Page::Mixer);
    assert_eq!((b.desk.studio.song.clone(), b.engine.mutes), (song, 1 << 4));
    let mut a = Bench::new(&Drawer::default());
    a.keys("5!");
    a.keys(" ");
    b.keys(" ");
    let (mut x, mut y) = (vec![0; 8000], vec![0; 8000]);
    a.engine.render(&mut x);
    b.engine.render(&mut y);
    // After the last of the check has faded.
    assert_eq!(x[4000..], y[4000..]);
}

/// The whole way: take a ready-made recording, cut it, put it on the steps, undo.
#[test]
fn a_recording_becomes_a_beat() {
    let mut b = Bench::new(&Drawer::default());
    let before = b.desk.studio.song.clone();
    b.keys("2\x02\x02_______\n");
    let s = &b.desk.studio;
    assert_eq!((s.page, s.song.head.patches[1].machine, s.pieces()), (Page::Tapes, Machine::Tape(0), 8));
    let with = s.song.clone();
    b.keys("_\n");
    let line = b.desk.studio.song.patterns[0].tracks[1];
    let on: Vec<(usize, u8)> = (0..STEPS).filter(|i| line[*i].on()).map(|i| (i, line[i].note - 60)).collect();
    // Eight hits, a bar long: every second step.
    assert_eq!(on, (0..8).map(|i| (i * 2, i as u8)).collect::<Vec<_>>());
    b.keys(" ");
    let hits = b.engine.look(0).hits[1];
    b.wait(20);
    assert!(b.engine.look(0).hits[1].wrapping_sub(hits) >= 3 && b.desk.studio.meters[1] > 60);
    b.keys(",");
    assert!(b.desk.studio.song == with);
    b.keys(",");
    assert!(b.desk.studio.song == before);
    b.keys("..");
    assert_eq!(b.desk.studio.song.patterns[0].tracks[1], line);
}

/// Recordings are kept beside their song, once each, and go when it goes.
#[test]
fn recordings_are_kept() {
    let shelf = Drawer::default();
    let mut b = Bench::new(&shelf);
    let reels = |s: &Drawer| s.files.borrow().keys().filter(|k| k.starts_with("tape.")).cloned().collect::<Vec<_>>();
    // Two of them, one replaced before it was ever saved.
    b.keys("5\x02\x02_______\n>\n^^^^^^^>_______>\n");
    b.wait(80);
    assert_eq!((shelf.songs(), reels(&shelf).len()), (1, 2), "{}", b.desk.studio.say);
    let song = b.desk.studio.song.clone();
    let mut b = Bench::new(&shelf);
    assert!(b.desk.studio.song == song && b.desk.studio.song.tapes.iter().flatten().count() == 2);
    // Removed, saved: gone. Brought back, saved: there again.
    b.keys("5\x02\x02^\n");
    b.wait(80);
    assert_eq!(reels(&shelf).len(), 1);
    b.keys(",");
    b.wait(80);
    assert_eq!(reels(&shelf).len(), 2);
    assert!(Bench::new(&shelf).desk.studio.song == song);
    // One that is damaged keeps its place, and the song opens.
    let key = reels(&shelf)[0].clone();
    let good = shelf.files.borrow()[&key].clone();
    shelf.files.borrow_mut().get_mut(&key).unwrap()[500] ^= 4;
    let mut c = Bench::new(&shelf);
    assert!(c.desk.studio.say.contains("can't be read"), "{}", c.desk.studio.say);
    assert_eq!(c.desk.studio.song.head, song.head);
    c.keys("1>\n");
    c.wait(80);
    shelf.files.borrow_mut().insert(key, good);
    assert_eq!(Bench::new(&shelf).desk.studio.song.tapes, song.tapes);
    // Deleted with its song.
    b.desk.reload();
    b.desk.studio.page = Page::Songs;
    b.desk.studio.pick = SONGS.len() + 1;
    b.keys("\x08\n\x01");
    assert_eq!((shelf.songs(), reels(&shelf).len()), (0, 0));
}

/// A song in a closed base leaves its recordings in sight. Nobody may take its number.
#[test]
fn recordings_of_a_hidden_song_are_left_alone() {
    let shelf = Drawer::default();
    let mut b = Bench::new(&shelf);
    b.keys("5\x02\x02_______\n");
    b.wait(80);
    let hidden = shelf.files.borrow_mut().remove("song.00").unwrap();
    b.desk.reload();
    b.keys("1>\n");
    b.wait(80);
    assert!(shelf.files.borrow().contains_key("song.01"));
    b.desk.studio.page = Page::Songs;
    b.desk.studio.pick = SONGS.len() + 1;
    b.keys("\x08\n");
    shelf.files.borrow_mut().insert("song.00".into(), hidden);
    shelf.files.borrow_mut().insert("open".into(), b"song.00".to_vec());
    assert!(Bench::new(&shelf).desk.studio.song.tapes[0].is_some());
}

/// From the microphone to the piano.
#[test]
fn sing_into_it() {
    let mut b = Bench::new(&Drawer::default());
    b.keys("6\x02\x02_____\n");
    assert!(b.desk.studio.say.contains("No microphone") && b.engine.take.is_none());
    b.desk.studio.microphone = true;
    b.keys("\n");
    assert!(b.engine.listening() && !b.engine.quiet());
    let hum: Vec<i16> = (0..8000).map(|i| ((i as f64 * 196.0 / 8000.0 * std::f64::consts::TAU).sin() * 5000.0) as i16).collect();
    b.engine.hear(&[0; 6000]);
    b.wait(1);
    assert!(b.desk.studio.making.unwrap().waiting);
    b.engine.hear(&hum);
    b.wait(1);
    assert!(!b.desk.studio.making.unwrap().waiting);
    // Other keys do nothing meanwhile.
    b.keys("a5,");
    b.engine.hear(&[0; 9000]);
    b.wait(3);
    let s = &b.desk.studio;
    assert!(s.making.is_none() && s.say.contains("a G3"), "{}", s.say);
    assert_eq!((s.track, s.song.head.patches[5].machine), (5, Machine::Tape(0)));
    // Forgotten halfway: nothing changes.
    let song = s.song.clone();
    b.keys("\n");
    assert_eq!(b.desk.studio.reel, 1, "the first recording is left alone");
    b.engine.hear(&[0; 6000]);
    b.engine.hear(&hum);
    b.keys("\x08");
    b.wait(3);
    assert!(b.desk.studio.song == song && b.engine.take.is_none() && b.engine.quiet() || b.engine.playing());
}

/// Six seconds, and not a sample more, however it is filled.
#[test]
fn room_for_six_seconds() {
    let mut b = Bench::new(&Drawer::default());
    b.keys("5\x02\x02_______");
    for _ in 0..4 {
        b.keys("\n^^^^^^^>_______");
    }
    let used: usize = b.desk.studio.song.tapes.iter().flatten().map(|t| t.len()).sum();
    assert!(used <= studio_core::tape::ROOM && used > 30_000, "{used}");
    assert!(b.desk.studio.say.is_empty());
    b.keys("^^^^^^^>_______\n");
    assert!(b.desk.studio.song.tapes.iter().flatten().map(|t| t.len()).sum::<usize>() <= studio_core::tape::ROOM);
}

/// A song from elsewhere is opened and kept, and nothing that was there is lost.
#[test]
fn a_song_comes_in() {
    let shelf = Drawer::default();
    let mut b = Bench::new(&shelf);
    // Something of one's own, not saved yet.
    b.keys("\n");
    let mine = b.desk.studio.song.patterns.clone();
    let text = studio_core::away::to_text(&SONGS[3].song()).pieces.join("\n");
    b.keys("\x03c\n");
    assert!(b.desk.studio.door_wanted() && b.desk.busy());
    b.desk.studio.door_is(Ok("HTTP://127.0.0.1:7891/AAAAAAA".into()));
    // While it is open the other keys do nothing.
    b.keys("a5 ,!0");
    assert!(b.desk.studio.door_wanted() && b.desk.studio.page == Page::Away);
    b.desk.receive_text(text.as_bytes()).unwrap();
    b.wait(1);
    let s = &b.desk.studio;
    assert_eq!((s.page, s.home, s.song.head.name.as_str()), (Page::Beat, Home::Own, "Low tide"));
    assert!(s.song == SONGS[3].song() && !s.door_wanted());
    assert_eq!(shelf.songs(), 2);
    // Undo leads back to what was open.
    b.keys(",");
    assert!(b.desk.studio.song.patterns == mine);
    // Once more: it gets a name of its own.
    b.desk.receive_text(text.as_bytes()).unwrap();
    assert_eq!(b.desk.studio.song.head.name.as_str(), "Low tide 2");
    // What is no song changes nothing.
    let before = b.desk.studio.song.clone();
    assert!(b.desk.receive_text(b"hello").unwrap_err().contains("no song"));
    assert!(b.desk.studio.song == before);
    // A full shelf, and one that refuses.
    for _ in shelf.songs()..MOST {
        b.desk.receive_text(text.as_bytes()).unwrap();
    }
    assert!(b.desk.receive_text(text.as_bytes()).unwrap_err().contains("24"));
    assert_eq!(shelf.songs(), MOST);
    // The door shuts by key and says so.
    b.keys("\x03c\n\n");
    assert!(!b.desk.studio.door_wanted() && b.desk.studio.say.contains("shut"));
    // On the list, c means the song that is open, and says so if another is picked.
    b.keys("\x04\x03\x03");
    b.desk.studio.pick = 1;
    b.keys("c");
    assert!(b.desk.studio.page == Page::Songs && b.desk.studio.say.contains("Enter"));
    b.keys("\n\x03\x03c");
    assert!(b.desk.studio.page == Page::Away);
}
