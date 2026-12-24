//! A first beat, made with the real keys on the real pages while it plays. The
//! lesson only watches: a step is done when the song says so, however it was done.

use super::*;
use crate::ideas::BARS;

/// What it says at each step.
pub const LESSON: [(&str, [&str; 2]); 9] = [
    ("Eight tracks, sixteen steps, all empty.", ["Press Space. It plays, round and round.", ""]),
    ("The kick, the big drum", ["Enter puts one here. → goes on. Put one at the start", "of each group of four."]),
    ("The snare answers it", ["↓ goes down to it. Put one at the start of the", "second group, and one at the start of the last."]),
    ("Hats, all at once", ["Press 3, then F1. There → adds hits, spread evenly.", "Go on until there are eight."]),
    ("A bass line", ["F1 goes back, 5 is the bass, c writes what you play.", "Now play: letters a to l. No note is wrong."]),
    ("Chords to go with it", ["Press 8, then F1, then Enter. Don't like them?", "Enter gives you others."]),
    ("A tune on top", ["Press 6. Enter thinks of one for you. Or F1 goes", "back, and you play it with the letters."]),
    ("Now play it to somebody", ["0 is the stage. If it stands still, Space starts it.", "z rolls the drums, m throws it all into the echo."]),
    ("That is a song, and you made it", ["It is in Songs. F3, then c takes it away with you.", "? shows all the keys. Enter ends the lesson."]),
];

/// At the very first start: what there is to press, until something else is pressed.
pub const HELLO: [(&str, [&str; 2]); 3] = [
    ("Welcome to Studio", ["Space plays this song. Letters play along.", "Enter makes up a new one, just for you."]),
    ("This one is yours", ["Nobody has heard it before. b makes up another.", "If you like it, press 0 and play it to somebody."]),
    ("You are on stage", ["m throws it into the echo, z is a drum fill, 1 to 8", "take one out and let it in. It's kept in Songs."]),
];

impl Studio {
    /// True if the key was for the welcome alone.
    pub(super) fn hello_key(&mut self, key: Key) -> bool {
        match (self.hello, key) {
            (Some(0), Key::Enter) => {
                self.wish = Some(Wish::Hello);
                return true;
            }
            (Some(0), Key::Char(' ' | 'a' | 's' | 'd' | 'f' | 'g' | 'h' | 'j' | 'k' | 'l' | 'q' | 'w' | 'e' | 'r' | 't' | 'y' | 'u' | 'i' | 'o' | 'p')) => {}
            (Some(0), _) => self.hello = None,
            _ => {}
        }
        false
    }

    /// The next page of the welcome, or its end: it never gets in the way.
    pub(super) fn greet(&mut self) {
        self.hello = match (self.hello, self.page) {
            (Some(0), Page::Beat) => Some(0),
            (Some(1), Page::Ideas) => Some(1),
            (Some(1 | 2), Page::Stage) => Some(2),
            _ => None,
        };
    }

    /// A song nobody has heard, already playing.
    pub fn say_hello(&mut self) {
        self.ideas.dice = self.now;
        self.page = Page::Ideas;
        self.surprise_all();
        self.tune_in();
        self.say.clear();
        // Whatever was playing has just been hushed.
        self.look.playing = false;
        self.start_stop();
        self.hello = Some(1);
    }

    /// An empty song with everything in reach.
    pub fn first_song() -> Song {
        let mut s = Song::blank("First beat");
        s.head.tempo = 96;
        s.head.swing = 16;
        s
    }

    pub fn start_lesson(&mut self) {
        self.lesson = Some(0);
        self.say.clear();
    }

    /// True if the key was for the lesson alone.
    pub(super) fn lesson_key(&mut self, key: Key) -> bool {
        let last = self.lesson == Some(LESSON.len() - 1);
        if self.lesson.is_none() || !(key == Key::F(4) || last && key == Key::Enter) {
            return false;
        }
        self.lesson = None;
        self.say = if last { "It is all yours." } else { "The lesson is over. F3 F3 b begins it again." }.into();
        true
    }

    /// Is this step done? Then on to the next.
    pub(super) fn watch_lesson(&mut self) {
        // On stage it is the song that counts, not one bar of it.
        let one_bar = self.page == Page::Stage && self.look.playing && !self.look.song && self.going.is_none();
        if one_bar && (self.hello == Some(2) || self.lesson == Some(7)) {
            self.orders.push(Order::Act(Act::Go(0)));
        }
        let Some(at) = self.lesson else { return };
        let first = crate::ideas::first_bar(self.pattern);
        let hits = |t: usize| self.song.patterns[first..first + BARS].iter().map(|p| p.tracks[t].iter().filter(|s| s.on()).count()).max().unwrap_or(0);
        let done = match at {
            0 => self.look.playing,
            1 => hits(0) >= 4,
            2 => hits(1) >= 2,
            3 => hits(2) >= 8,
            4 => hits(4) >= 3,
            5 => hits(CHORDS) >= 1,
            6 => hits(5) >= 3,
            7 => self.page == Page::Stage && self.look.playing && self.tricks[2..].contains(&true),
            _ => false,
        };
        if !done {
            return;
        }
        self.lesson = Some(at + 1);
        if at == 5 {
            self.spread_beat(first);
        }
    }

    /// The chords go over four bars: the beat comes along, and the song becomes these four.
    fn spread_beat(&mut self, first: usize) {
        let full = |s: &Self, i: usize| s.song.patterns[first + i].tracks[..CHORDS].iter().flatten().filter(|s| s.on()).count();
        let best = (0..BARS).rev().max_by_key(|i| full(self, *i)).unwrap_or(0);
        for t in 0..CHORDS {
            let line = self.song.patterns[first + best].tracks[t];
            for i in 0..BARS {
                if self.song.patterns[first + i].tracks[t].iter().all(|s| !s.on()) {
                    self.song.patterns[first + i].tracks[t] = line;
                }
            }
        }
        let h = &mut self.song.head;
        if h.row_count == 1 {
            (0..BARS).for_each(|i| h.rows[i] = Row::new((first + i) as u8));
            h.row_count = BARS as u8;
        }
        self.write = false;
        self.say = "Your beat now goes on under all four bars.".into();
        self.commit(None);
    }
}
