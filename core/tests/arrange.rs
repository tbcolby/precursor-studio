//! The song on one screen: sections, marking, copying, pasting, and undo that
//! reaches everything.

mod common;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use common::Dice;
use precursor_appkit_core::keys::Key;
use studio_core::desk::{Desk, Refused, Shelf};
use studio_core::engine::Engine;
use studio_core::song::*;
use studio_core::songs::SONGS;
use studio_core::studio::*;

#[derive(Clone, Default)]
struct Drawer(Rc<RefCell<BTreeMap<String, Vec<u8>>>>);

impl Shelf for Drawer {
    fn keys(&self) -> Result<Vec<String>, Refused> { Ok(self.0.borrow().keys().cloned().collect()) }
    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, Refused> { Ok(self.0.borrow().get(key).cloned()) }
    fn write(&mut self, key: &str, bytes: &[u8]) -> Result<(), Refused> {
        self.0.borrow_mut().insert(key.into(), bytes.to_vec());
        Ok(())
    }
    fn delete(&mut self, key: &str) -> Result<(), Refused> {
        self.0.borrow_mut().remove(key);
        Ok(())
    }
}

fn press(s: &mut Studio, keys: &str) {
    for c in keys.chars() {
        s.on_key(match c {
            '<' => Key::Left,
            '>' => Key::Right,
            '^' => Key::Up,
            '_' => Key::Down,
            '\n' => Key::Enter,
            '\x08' => Key::Backspace,
            '\x01'..='\x04' => Key::F(c as u8),
            c => Key::Char(c),
        });
    }
}

fn names(s: &Studio) -> Vec<String> {
    let h = &s.song.head;
    (0..h.row_count as usize).filter(|i| h.section(*i).0 == *i).map(|i| h.section_name(i)).collect()
}

fn rows(s: &Studio) -> &[Row] { &s.song.head.rows[..s.song.head.row_count as usize] }

#[test]
fn sections_have_names_and_numbers() {
    let s = Studio::new();
    assert_eq!(names(&s), ["Intro", "Verse 1", "Chorus 1", "Verse 2", "Chorus 2", "Solo", "End"]);
    assert_eq!(s.song.head.section(5), (4, 7));
    // Every song that comes with it begins with a name and says what every part is.
    for song in &SONGS {
        assert!(!song.song().head.section_name(0).is_empty(), "{}", song.name);
    }
    // An old song has none, and still works.
    let blank = Song::blank("x");
    assert_eq!((blank.head.section(0), blank.head.section_name(0)), ((0, blank.head.row_count as usize - 1), String::new()));
}

#[test]
fn a_chorus_is_copied_to_the_end() {
    let mut s = Studio::new();
    let was = rows(&s).to_vec();
    // To the ninth part, mark its whole section, copy; past the end, paste twice.
    press(&mut s, "\x03>>>>>>>>BBC");
    assert_eq!(s.say, "Copied 4 parts. V puts them here.");
    while s.row < s.song.head.row_count as usize {
        press(&mut s, ">");
    }
    press(&mut s, "VV");
    assert_eq!(rows(&s)[..28], was[..]);
    assert_eq!(rows(&s)[28..32], was[8..12]);
    assert_eq!(rows(&s)[32..], was[8..12]);
    assert_eq!(names(&s)[7..], ["Chorus 3", "Chorus 4"]);
    press(&mut s, ",,");
    assert_eq!(rows(&s), was);
}

/// Copied and pasted at once, a section is there twice.
#[test]
fn twice_the_chorus() {
    let mut s = Studio::new();
    press(&mut s, "\x03>>>>>>>>BBCV");
    assert_eq!(names(&s)[..5], ["Intro", "Verse 1", "Chorus 1", "Chorus 2", "Verse 2"]);
    assert_eq!((s.row, rows(&s).len()), (16, 32));
}

/// Pasted into the middle of a section, the rest of it is still what it was; and a
/// section that loses its beginning keeps its name.
#[test]
fn sections_survive_the_knife() {
    let mut s = Studio::new();
    press(&mut s, "\x03>>>>>>>>BBC<<<<<<<V");
    assert_eq!(names(&s), ["Intro", "Verse 1", "Chorus 1", "Verse 2", "Chorus 2", "Verse 3", "Chorus 3", "Solo", "End"]);
    let mut s = Studio::new();
    press(&mut s, "\x03^>>>>\x08");
    assert_eq!(rows(&s).len(), 27);
    assert_eq!((names(&s)[1].as_str(), s.song.head.section(4)), ("Verse 1", (4, 6)));
    // All of a section but the name of the next.
    press(&mut s, "BB\x08");
    assert_eq!(names(&s), ["Intro", "Chorus 1", "Verse", "Chorus 2", "Solo", "End"]);
}

#[test]
fn a_song_is_never_empty_and_never_too_long() {
    let mut s = Studio::new();
    press(&mut s, "\x03B<<<<");
    while s.row < 27 {
        press(&mut s, ">");
    }
    press(&mut s, "\x08");
    assert_eq!((rows(&s).len(), s.say.as_str()), (28, "A song needs one part."));
    press(&mut s, "C\x03\x01\x03V");
    assert_eq!(rows(&s).len(), 28);
    assert!(s.say.contains("No room for 28 more"), "{}", s.say);
    // One by one, up to 48 and not one more.
    while s.row != s.song.head.row_count as usize {
        press(&mut s, ">");
    }
    for _ in 0..60 {
        press(&mut s, "\n");
        if s.song.head.row_count < ROWS as u8 {
            press(&mut s, ">");
        }
    }
    assert_eq!(rows(&s).len(), ROWS);
}

/// On, off, higher: for all that is marked, and for nothing else.
#[test]
fn a_whole_section_changes_at_once() {
    let mut s = Studio::new();
    let was = rows(&s).to_vec();
    press(&mut s, "\x032>>>>>>>>BB\n");
    for (i, (r, w)) in rows(&s).iter().zip(&was).enumerate() {
        assert_eq!(r.mutes, if (8..12).contains(&i) { w.mutes ^ 2 } else { w.mutes }, "{i}");
    }
    press(&mut s, "bbmm");
    assert!(rows(&s).iter().enumerate().all(|(i, r)| r.shift == if (8..12).contains(&i) { 2 } else { 0 }));
    // Turning it is one change, whatever is marked.
    press(&mut s, ",");
    assert!(rows(&s).iter().all(|r| r.shift == 0));
}

/// Two beats go round the bar four times; three tracks go to another pattern.
#[test]
fn steps_are_copied() {
    let mut s = Studio::new();
    let line = |s: &Studio, p: usize, t: usize| s.song.patterns[p].tracks[t];
    let first = line(&s, 0, 4);
    press(&mut s, "5B>>>C");
    assert_eq!((s.step, s.block()), (4, None));
    press(&mut s, "VVV");
    assert_eq!(s.step, 0, "round to the beginning");
    let now = line(&s, 0, 4);
    assert!((0..16).all(|i| now[i] == first[i % 4]));
    // Onto another melody, not onto drums, not over the edge.
    press(&mut s, "6V");
    assert_eq!(line(&s, 0, 5)[..4], first[..4]);
    let was = s.song.clone();
    press(&mut s, "1V");
    assert_eq!(s.say, "Drums and notes don't mix.");
    press(&mut s, "7B_C8V");
    assert_eq!(s.say, "That is 2 tracks high. Start further up.");
    assert!(s.song == was);
    // The whole pattern, wherever the cursor is.
    press(&mut s, "3>>BBC");
    press(&mut s, "1^nnnn_>>V");
    let p = s.pattern as usize;
    assert!(p != 0 && s.song.patterns[p] == s.song.patterns[0]);
    // Emptied, and back.
    press(&mut s, "BB\x08");
    assert!(s.song.patterns[p].is_empty());
    press(&mut s, ",");
    assert!(s.song.patterns[p] == s.song.patterns[0]);
}

#[test]
fn marked_steps_change_together() {
    let mut s = Studio::new();
    let was = s.song.clone();
    press(&mut s, "5BBbN");
    for (t, (now, old)) in s.song.patterns[0].tracks.iter().zip(&was.patterns[0].tracks).enumerate() {
        for (a, b) in now.iter().zip(old) {
            assert_eq!(a.loud, if b.on() { b.loud.saturating_sub(20).max(5) } else { b.loud }, "{t}");
        }
    }
    press(&mut s, ",");
    assert!(s.song == was);
}

#[test]
fn undo_brings_back_who_was_silent() {
    let mut s = Studio::new();
    press(&mut s, "2!3!");
    assert_eq!(s.mutes, 6);
    assert!(!s.changed(), "no reason to save");
    press(&mut s, ",");
    assert_eq!(s.mutes, 2);
    press(&mut s, ".");
    assert_eq!(s.mutes, 6);
    press(&mut s, ",,");
    assert_eq!(s.mutes, 0);
    // Only one track, and back.
    press(&mut s, "94v");
    assert_eq!(s.mutes, !8);
    press(&mut s, ",");
    assert_eq!(s.mutes, 0);
}

fn desk_press(d: &mut Desk<Drawer>, keys: &str) {
    for c in keys.chars() {
        d.on_key(match c {
            '\n' => Key::Enter,
            '\x08' => Key::Backspace,
            '>' => Key::Right,
            '\x01'..='\x04' => Key::F(c as u8),
            c => Key::Char(c),
        });
    }
}

fn open(d: &mut Desk<Drawer>, i: usize) {
    d.studio.page = Page::Songs;
    d.studio.pick = i;
    desk_press(d, "\n");
}

/// Another song opened by mistake: undo leads back, with everything that could be
/// undone there.
#[test]
fn undo_leads_back_to_the_other_song() {
    let mut d = Desk::new(Drawer::default());
    desk_press(&mut d, ",");
    assert_eq!(d.studio.say, "Nothing left to undo.");
    let first = d.studio.song.clone();
    desk_press(&mut d, ">\n");
    let changed = d.studio.song.patterns.clone();
    open(&mut d, 2);
    assert_eq!(d.studio.song.head.name.as_str(), "Tin robots");
    desk_press(&mut d, ",");
    assert_eq!(d.studio.say, "Back to My night bus.");
    assert_eq!(d.studio.song.patterns, changed);
    desk_press(&mut d, ",");
    assert_eq!(d.studio.song.patterns, first.patterns);
    desk_press(&mut d, "..");
    assert_eq!(d.studio.say, "Forward to Tin robots.");
    // A change here: the way back stays, the history over there is gone, and it says so.
    desk_press(&mut d, ">\n,,");
    assert_eq!(d.studio.say, "Back to My night bus.");
    desk_press(&mut d, ",");
    assert_eq!(d.studio.say, "Nothing left to undo. What came before is forgotten.");
}

/// Trying a song and taking everything back leaves nothing on the shelf.
#[test]
fn trying_leaves_nothing_behind() {
    let shelf = Drawer::default();
    let mut d = Desk::new(shelf.clone());
    desk_press(&mut d, ">\n>>\n,,");
    open(&mut d, 1);
    assert_eq!(shelf.0.borrow().keys().filter(|k| k.starts_with("song")).count(), 0);
}

#[test]
fn a_deleted_song_comes_back() {
    let shelf = Drawer::default();
    let songs = |s: &Drawer| s.0.borrow().keys().filter(|k| k.starts_with("song")).count();
    let mut d = Desk::new(shelf.clone());
    // With a recording, which has to come back too.
    desk_press(&mut d, "2\x02\x02");
    d.studio.item = 7;
    desk_press(&mut d, "\n");
    assert!(d.save());
    let files = shelf.0.borrow().clone();
    let song = d.studio.song.clone();
    d.studio.page = Page::Songs;
    d.studio.pick = SONGS.len() + 1;
    desk_press(&mut d, "\x08\n");
    assert!(d.studio.shelf.is_empty());
    assert_eq!(d.studio.say, "Deleted. A comma brings it back.");
    desk_press(&mut d, ",");
    assert_eq!(d.studio.shelf.len(), 1);
    open(&mut d, SONGS.len() + 1);
    assert!(d.studio.song == song);
    assert_eq!(files.len(), shelf.0.borrow().len());
    // Gone for good once the page is left, with its recording, and undo doesn't lead there.
    open(&mut d, 1);
    d.studio.page = Page::Songs;
    d.studio.pick = SONGS.len() + 1;
    desk_press(&mut d, "\x08\n\x01");
    assert_eq!(songs(&shelf), 0);
    assert!(!shelf.0.borrow().keys().any(|k| k.starts_with("tape")));
    desk_press(&mut d, ",");
    assert_eq!(d.studio.say, "Nothing left to undo.");
}

/// Any keys at all on the song page: the song stays a song, what is said about its
/// sections is true, and undo finds the way back.
#[test]
fn random_arranging() {
    for round in 0..60 {
        let mut d = Dice(round);
        let mut s = Studio::new();
        let first = s.song.clone();
        s.page = Page::Song;
        let mut e = Engine::new(&s.song);
        for _ in 0..400 {
            let c = ['<', '>', '^', '_', '\n', '\x08', 'b', 'B', 'C', 'V', 'V', 'n', 'm', 'N', 'M', '>', '>', '!', ' '][d.up_to(19)];
            if s.setting == Some(0) && c == '\n' {
                continue;
            }
            press(&mut s, &c.to_string());
            s.page = Page::Song;
            s.conduct(&mut e);
            e.render(&mut [0; 64]);
            let h = &s.song.head;
            let n = h.row_count as usize;
            assert!((1..=ROWS).contains(&n) && s.row <= n && s.row < ROWS);
            assert!(s.stretch().is_none_or(|(a, b)| a <= b && b < n), "{:?} of {n}", s.stretch());
            // The sections cover the song without a gap.
            let mut at = 0;
            while at < n {
                let (from, to) = h.section(at);
                assert!(from == at && to >= at && to < n);
                at = to + 1;
            }
            let bytes = s.song.to_bytes();
            assert!(Song::from_bytes(&bytes).unwrap().to_bytes() == bytes);
        }
        for _ in 0..500 {
            press(&mut s, ",");
        }
        if !s.say.contains("forgotten") {
            assert!(s.song == first, "round {round}");
        }
    }
}
