//! The page that helps with the tune. What it writes is ordinary steps: they can
//! be changed on the beat page, and one comma takes each thing back.

use super::*;
use crate::ideas::*;

/// The lines of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Hits,
    OutOf,
    Turn,
    Push,
    Follow,
    Octaves,
    Long,
    Bars,
}

pub const ALL_ASKS: [Ask; 8] = [Ask::Hits, Ask::OutOf, Ask::Turn, Ask::Push, Ask::Bars, Ask::Follow, Ask::Octaves, Ask::Long];

pub struct Ideas {
    pub idea: Idea,
    pub line: usize,
    /// All four bars, or only the one shown.
    pub four: bool,
    /// On the chord track: which of the eight places, and how chords are played.
    pub slot: usize,
    pub how: usize,
    /// The track as it was, and as this page left it.
    from: [Line; BARS],
    wrote: [Line; BARS],
    of: (usize, usize),
    /// How often it was asked to surprise.
    pub(super) dice: u32,
}

impl Ideas {
    pub(super) fn new() -> Self {
        let none = [[Step::EMPTY; STEPS]; BARS];
        Ideas { idea: Idea::of(&none[0]), line: 0, four: true, slot: 0, how: 0, from: none, wrote: none, of: (TRACKS, 0), dice: 0 }
    }
}

impl Studio {
    pub fn asks(&self) -> &'static [Ask] { &ALL_ASKS[..if self.track < DRUMS { 5 } else { 8 }] }

    /// The bar on the page: the one that is heard, if it is one of the four.
    pub fn idea_bar(&self) -> usize {
        let heard = self.look.playing && first_bar(self.look.pattern) == first_bar(self.pattern);
        (if heard { self.look.pattern } else { self.pattern }) as usize
    }

    fn bars(&self) -> core::ops::Range<usize> {
        let first = first_bar(self.pattern);
        if self.ideas.four { first..first + BARS } else { self.pattern as usize..self.pattern as usize + 1 }
    }

    fn lines_now(&self) -> [Line; BARS] {
        let first = first_bar(self.pattern);
        core::array::from_fn(|i| self.song.patterns[first + i].tracks[self.track])
    }

    /// The lowest note of what this page writes for a track.
    fn low(&self, track: usize) -> u8 { (self.octaves[track] * 12 + 4).max(LOW) }

    /// Look at the track afresh, unless it is as this page left it.
    pub(super) fn tune_in(&mut self) {
        if self.page != Page::Ideas {
            return;
        }
        let (now, of) = (self.lines_now(), (self.track, first_bar(self.pattern)));
        let most = self.asks().len() - 1;
        let i = &mut self.ideas;
        if i.of != of || i.wrote != now {
            (i.from, i.wrote, i.of) = (now, now, of);
            i.idea = Idea::of(&now[self.pattern as usize % BARS]);
        }
        i.line = i.line.min(most);
    }

    /// While the page is open the four bars go round. True if the engine should
    /// play the next one after this.
    pub(super) fn goes_round(&self) -> bool { self.page == Page::Ideas && (self.ideas.four || self.track == CHORDS) }

    pub(super) fn ideas_key(&mut self, key: Key) {
        match key {
            Key::Enter => return self.surprise_me(),
            Key::Char('b') => return self.surprise_all(),
            _ => {}
        }
        if self.track == CHORDS {
            return self.chords_key(key);
        }
        let by = match key {
            Key::Up => return self.ideas.line = round(self.ideas.line, -1, self.asks().len()),
            Key::Down => return self.ideas.line = round(self.ideas.line, 1, self.asks().len()),
            Key::Left => -1,
            Key::Right => 1,
            Key::Backspace => {
                self.say = if self.ideas.wrote == self.ideas.from { "It is as it was." } else { "As it was before." }.into();
                let first = first_bar(self.pattern);
                for i in 0..BARS {
                    self.song.patterns[first + i].tracks[self.track] = self.ideas.from[i];
                }
                self.ideas.of.0 = TRACKS;
                return self.commit(None);
            }
            _ => match Self::less_more(key) {
                Some((by, far)) => by * if far { 4 } else { 1 },
                None => return,
            },
        };
        let ask = self.asks()[self.ideas.line];
        let d = &mut self.ideas.idea;
        let steps = STEPS as u8;
        match ask {
            Ask::Hits => d.hits = turned(d.hits, by, 0, d.out_of),
            Ask::OutOf => {
                d.out_of = turned(d.out_of, by, 1, steps);
                d.hits = d.hits.min(d.out_of);
                d.turn = d.turn.min(d.out_of - 1);
            }
            Ask::Turn => d.turn = round(d.turn as usize, by, d.out_of as usize) as u8,
            Ask::Push => d.push = round(d.push as usize, by, PUSHES.len()) as u8,
            Ask::Follow => d.follow = round(d.follow as usize, by, FOLLOWS.len()) as u8,
            Ask::Octaves => d.octaves = turned(d.octaves, by, 1, 3),
            Ask::Long => d.long = round(d.long as usize, by, LONGS.len()) as u8,
            Ask::Bars => {
                self.ideas.four ^= true;
                self.say = if self.ideas.four { "What you turn now changes all four bars." } else { "What you turn now changes this bar only." }.into();
                return;
            }
        }
        self.write_idea(ask as u8);
    }

    /// Higher or lower was asked for: notes that follow the chords come along.
    pub(super) fn idea_moved(&mut self) {
        if self.page == Page::Ideas && self.track != CHORDS && self.track >= DRUMS && self.ideas.idea.follow > 0 {
            self.write_idea(ALL_ASKS.len() as u8);
        }
    }

    fn write_idea(&mut self, ask: u8) {
        let (idea, bars, from) = (self.ideas.idea, self.bars(), self.ideas.from);
        let low = self.low(self.track);
        // Bars that aren't asked for stay as they are.
        idea.write(&mut self.song, self.track, bars, &from, self.last[self.track], low);
        self.ideas.wrote = self.lines_now();
        self.commit(Some((200 + ask, self.track as u8, self.pattern | (self.ideas.four as u8) << 4)));
    }

    // ---- Surprises ----

    /// Another number each time, and others for another song.
    fn seed(&mut self) -> u32 {
        self.ideas.dice += 1;
        let name = self.song.head.name.bytes().iter().fold(7u32, |h, b| h.wrapping_mul(31) ^ *b as u32);
        name.wrapping_mul(0x9e37_79b9) ^ self.ideas.dice.wrapping_mul(0x85eb_ca6b)
    }

    fn surprise_one(&mut self, track: usize, bars: core::ops::Range<usize>, seed: u32, feel: Option<usize>) {
        let like = Step { long: 2, ..self.last[track] };
        let at = Place { track, first: bars.start, bars: bars.len(), low: self.low(track), like };
        surprise(&mut self.song, at, seed, feel);
    }

    fn surprise_me(&mut self) {
        let seed = self.seed();
        let first = first_bar(self.pattern);
        // Chords go somewhere: that takes four bars.
        let bars = if self.track == CHORDS { first..first + BARS } else { self.bars() };
        self.surprise_one(self.track, bars, seed, None);
        self.say = "How about this? Enter: another   Comma: no".into();
        self.commit(None);
    }

    pub(super) fn surprise_all(&mut self) {
        let seed = self.seed();
        let first = first_bar(self.pattern);
        let feel = (seed >> 13) as usize % FEELS;
        // Everybody listens to the chords, and the bass to the drums.
        for t in [CHORDS, 0, 1, 2, 3, 4, 5, 6] {
            self.surprise_one(t, first..first + BARS, seed, Some(feel));
        }
        // A song that is nothing yet becomes these four bars.
        let h = &mut self.song.head;
        if h.row_count == 1 && h.rows[0] == (Row { times: h.rows[0].times, ..Row::new(h.rows[0].pattern) }) && first_bar(h.rows[0].pattern) == first {
            for i in 0..BARS {
                h.rows[i] = Row::new((first + i) as u8);
            }
            h.row_count = BARS as u8;
        }
        self.say = "Eight tracks, four bars. b: another   Comma: no".into();
        self.commit(None);
    }

    // ---- Chords ----

    /// The chord just before a place, if there is one.
    fn before_slot(&self, slot: usize) -> Option<(u8, u8)> {
        let all = slots(&self.song, self.pattern);
        // Round the end: the last chord leads to the first.
        (1..SLOTS).find_map(|i| all[(slot + SLOTS - i) % SLOTS])
    }

    /// The chords that go well after the one before the cursor, by degree.
    pub fn good_next(&self) -> &'static [usize] {
        let h = &self.song.head;
        self.before_slot(self.ideas.slot).and_then(|c| degree_of(h, c.0, c.1)).map_or(&[0], |d| leads(h.scale, d))
    }

    /// The chord a letter stands for: the low row has three notes, the high one four.
    pub fn chord_key(&self, c: char) -> Option<(u8, u8)> {
        let c = c.to_ascii_lowercase();
        let (d, rich) = LOWER.find(c).map(|i| (i, false)).or_else(|| UPPER.find(c).map(|i| (i, true)))?;
        let at = self.low(CHORDS) as i32 + 7;
        let hand = self.before_slot(self.ideas.slot).map_or(at, |c| (hands(c) + at) / 2);
        (d < 7).then(|| near(&self.song.head, d, rich, hand))
    }

    /// A letter on the page of the chord track. True if it was one.
    pub(super) fn place_chord(&mut self, c: char) -> bool {
        if self.page != Page::Ideas || self.track != CHORDS || !(LOWER.contains(c.to_ascii_lowercase()) || UPPER.contains(c.to_ascii_lowercase())) {
            return false;
        }
        let Some((note, chord)) = self.chord_key(c) else { return true };
        (self.struck, self.struck_for) = (Some(c.to_ascii_lowercase()), 4);
        let slot = self.ideas.slot;
        self.write_slot(slot, Some((note, chord)));
        let last = &mut self.last[CHORDS];
        (last.note, last.chord) = (note, chord);
        let loud = last.loud;
        if !self.look.playing {
            self.orders.push(Order::Note { track: CHORDS as u8, note, loud, chord });
        }
        // The first of each bar, unless somebody is filling in the second ones.
        self.ideas.slot = (slot + 2 - slot % 2) % SLOTS;
        self.commit(None);
        true
    }

    fn write_slot(&mut self, slot: usize, chord: Option<(u8, u8)>) {
        let bar = slot / 2;
        let mut two = pair(&slots(&self.song, self.pattern), bar);
        two[slot % 2] = chord;
        let line = &mut self.song.patterns[first_bar(self.pattern) + bar].tracks[CHORDS];
        write_bar(line, two, self.ideas.how, Step { long: 2, ..self.last[CHORDS] });
    }

    fn chords_key(&mut self, key: Key) {
        let slot = self.ideas.slot;
        match key {
            Key::Left => self.ideas.slot = round(slot, -1, SLOTS),
            Key::Right => self.ideas.slot = round(slot, 1, SLOTS),
            Key::Backspace => {
                self.write_slot(slot, None);
                self.commit(None);
            }
            _ => {
                let by = match key {
                    Key::Up => -1,
                    Key::Down => 1,
                    _ => match Self::less_more(key) {
                        Some((by, _)) => by,
                        None => return,
                    },
                };
                self.ideas.how = round(self.ideas.how, by, HOWS.len());
                let all = slots(&self.song, self.pattern);
                for bar in (0..BARS).filter(|b| all[b * 2].or(all[b * 2 + 1]).is_some()) {
                    let two = pair(&all, bar);
                    let like = Step { long: 2, ..self.last[CHORDS] };
                    write_bar(&mut self.song.patterns[first_bar(self.pattern) + bar].tracks[CHORDS], two, self.ideas.how, like);
                }
                self.commit(Some((210, self.pattern, 0)));
            }
        }
    }
}
