//! The song as a whole, and everything that marks, copies and pastes. A place in a
//! pattern and a part of a song are handled with the same keys.

use super::*;

/// What a part of the song can be asked for.
pub const ASKS: [&str; 4] = ["Pattern", "Times", "Higher", "Section"];

/// Steps that were copied: some tracks, from some track on.
pub(super) struct Clip {
    first: usize,
    lanes: Vec<Vec<Step>>,
}

/// Which steps are marked: from track to track, from step to step, all included.
pub type Block = ((usize, usize), (usize, usize));

fn sorted(a: usize, b: usize) -> (usize, usize) { (a.min(b), a.max(b)) }

impl Studio {
    /// The steps that are marked, on the beat page.
    pub fn block(&self) -> Option<Block> {
        let (step, track) = self.mark.filter(|_| self.page == Page::Beat)?;
        Some((sorted(track, self.track), sorted(step, self.step)))
    }

    /// The first and the last marked part, on the song page.
    pub fn stretch(&self) -> Option<(usize, usize)> {
        let (from, _) = self.mark.filter(|_| self.page == Page::Song)?;
        Some(sorted(from, self.row))
    }

    pub(super) fn copy_steps(&mut self) {
        let ((t0, t1), (s0, s1)) = match self.block() {
            Some(b) => b,
            None if self.top => ((0, TRACKS - 1), (0, STEPS - 1)),
            None => ((self.track, self.track), (0, STEPS - 1)),
        };
        let from = &self.song.patterns[self.pattern as usize].tracks;
        self.clip = Some(Clip { first: t0, lanes: from[t0..=t1].iter().map(|l| l[s0..=s1].to_vec()).collect() });
        self.say = match self.mark.take() {
            Some(_) => {
                // To where the next one goes.
                self.track = t0;
                self.step = (s1 + 1) % STEPS;
                "Copied. V puts it down, again and again."
            }
            None if self.top => "Copied the pattern. V puts it in another.",
            None => "Copied this track. V puts it elsewhere.",
        }
        .into();
    }

    pub(super) fn paste_steps(&mut self) {
        let Some(clip) = &self.clip else {
            self.say = if self.top { "C copies a pattern first." } else { "C copies a track first." }.into();
            return;
        };
        let (high, wide) = (clip.lanes.len(), clip.lanes[0].len());
        // Whole tracks go where they were, and so does everything that has all eight.
        let track = if high == TRACKS || self.top { clip.first } else { self.track };
        let step = if wide == STEPS || self.top { 0 } else { self.step };
        if track + high > TRACKS {
            self.say = format!("That is {high} tracks high. Start further up.");
            return;
        }
        if (0..high).any(|i| (clip.first + i < DRUMS) != (track + i < DRUMS)) {
            self.say = "Drums and notes don't mix.".into();
            return;
        }
        for (i, lane) in clip.lanes.iter().enumerate() {
            let to = &mut self.song.patterns[self.pattern as usize].tracks[track + i];
            for (to, from) in to[step..].iter_mut().zip(lane) {
                *to = *from;
            }
        }
        if wide < STEPS && !self.top {
            // On to where the next one goes.
            self.step = (step + wide) % STEPS;
        }
        self.mark = None;
        self.commit(None);
    }

    pub(super) fn clear_steps(&mut self) {
        let ((t0, t1), (s0, s1)) = self.block().unwrap_or(((self.track, self.track), (self.step, self.step)));
        for line in &mut self.song.patterns[self.pattern as usize].tracks[t0..=t1] {
            line[s0..=s1].fill(Step::EMPTY);
        }
        self.mark = None;
        self.commit(None);
    }

    /// Once: from here. Twice: all of it. Three times: let go.
    pub(super) fn mark_steps(&mut self) {
        let all = ((0, TRACKS - 1), (0, STEPS - 1));
        self.top = false;
        match self.block() {
            None => {
                self.mark = Some((self.step, self.track));
                self.say = "Marking: arrows stretch it. B: all of the pattern.".into();
            }
            Some(((a, b), (c, d))) if (a, c) == (b, d) => {
                self.mark = Some((0, 0));
                (self.track, self.step) = (all.0 .1, all.1 .1);
                self.say = "The whole pattern. C: copy   Backspace: empty".into();
            }
            Some(_) => self.mark = None,
        }
    }

    // ---- The song ----

    /// The parts meant: the marked ones, or the one under the cursor.
    fn meant(&self) -> (usize, usize) { self.stretch().unwrap_or((self.row, self.row)) }

    fn mark_parts(&mut self) {
        match self.stretch() {
            None => {
                self.mark = Some((self.row, 0));
                self.say = "Marking: ←→ stretch it. B: the whole section.".into();
            }
            Some((a, b)) if a == b && self.song.head.section(a) != (a, a) => {
                let (from, to) = self.song.head.section(a);
                self.mark = Some((from, 0));
                self.row = to;
                self.say = "The whole section. C: copy   Backspace: remove".into();
            }
            Some(_) => self.mark = None,
        }
    }

    fn remove_parts(&mut self) {
        let (a, b) = self.meant();
        let h = &mut self.song.head;
        let count = h.row_count as usize;
        if b - a + 1 == count {
            self.say = "A song needs one part.".into();
            return;
        }
        // A section that loses its first part keeps its name.
        let last = h.rows[a..=b].iter().rev().map(|r| r.section).find(|s| *s > 0);
        if let Some(s) = last.filter(|_| b + 1 < count && h.rows[b + 1].section == 0) {
            h.rows[b + 1].section = s;
        }
        h.rows.copy_within(b + 1..ROWS, a);
        h.row_count -= (b - a + 1) as u8;
        self.row = a.min(count - (b - a + 1) - 1);
        self.mark = None;
        self.commit(None);
    }

    fn paste_parts(&mut self) {
        let n = self.parts.len();
        let count = self.song.head.row_count as usize;
        if n == 0 {
            self.say = "C copies parts first.".into();
            return;
        }
        if count + n > ROWS {
            self.say = format!("A song has room for {ROWS} parts. No room for {n} more.");
            return;
        }
        let at = self.row;
        let h = &mut self.song.head;
        // In the middle of a section: what follows is still what it was.
        if at < count && h.rows[at].section == 0 && self.parts.iter().any(|r| r.section > 0) {
            h.rows[at].section = h.rows[h.section(at).0].section;
        }
        h.rows.copy_within(at..ROWS - n, at + n);
        h.rows[at..at + n].copy_from_slice(&self.parts);
        h.row_count += n as u8;
        self.row = (at + n).min(ROWS - 1);
        self.mark = None;
        self.commit(None);
    }

    /// `n` and `m`, on all the parts meant.
    fn change_parts(&mut self, by: i32, far: bool) {
        let (a, b) = self.meant();
        if a == self.song.head.row_count as usize {
            self.say = "Enter puts a part here first.".into();
            return;
        }
        for r in &mut self.song.head.rows[a..=b] {
            match self.ask {
                0 => r.pattern = round(r.pattern as usize, by * if far { 4 } else { 1 }, PATTERNS) as u8,
                1 => r.times = turned(r.times, by * if far { 4 } else { 1 }, 1, 16),
                2 => r.shift = (r.shift as i32 + by * if far { 12 } else { 1 }).clamp(-12, 12) as i8,
                _ => {
                    r.section = round(r.section as usize, by, SECTIONS.len()) as u8;
                    break;
                }
            }
        }
        self.pattern = self.song.head.rows[self.row].pattern;
        self.commit(Some((60 + self.ask as u8, a as u8, b as u8)));
    }

    pub(super) fn song_key(&mut self, key: Key) {
        if let Some(i) = self.setting {
            return self.setting_key(i, key);
        }
        if let Some((by, far)) = Self::less_more(key) {
            return self.change_parts(by, far);
        }
        let count = self.song.head.row_count as usize;
        let new = self.row >= count;
        match key {
            Key::Left | Key::Right if self.mark.is_some() => {
                self.row = (self.row + 1).saturating_sub(if key == Key::Left { 2 } else { 0 }).min(count - 1);
            }
            // One place further than the song is long: there it grows.
            Key::Left => self.row = round(self.row, -1, (count + 1).min(ROWS)),
            Key::Right => self.row = round(self.row, 1, (count + 1).min(ROWS)),
            Key::Up if self.top => (self.setting, self.mark) = (Some(SETTINGS.len() - 2), None),
            Key::Up if self.track == 0 => self.top = true,
            Key::Up => self.track -= 1,
            Key::Down if self.top => (self.top, self.track) = (false, 0),
            Key::Down if self.track == TRACKS - 1 => self.top = true,
            Key::Down => self.track += 1,
            Key::Enter if new => {
                // As the last one, and the next pattern.
                let mut r = self.song.row(count);
                r.pattern = (r.pattern + 1) % PATTERNS as u8;
                r.section = 0;
                self.song.head.rows[count] = r;
                self.song.head.row_count += 1;
                self.commit(None);
            }
            Key::Enter if self.top => {
                self.page = Page::Beat;
                self.top = false;
            }
            Key::Enter => {
                let (a, b) = self.meant();
                let (bit, off) = (1 << self.track, self.song.head.rows[self.row].mutes >> self.track & 1 == 1);
                for r in &mut self.song.head.rows[a..=b] {
                    r.mutes = if off { r.mutes & !bit } else { r.mutes | bit };
                }
                self.commit(None);
            }
            Key::Backspace if new => self.say = "Nothing here yet.".into(),
            Key::Backspace if self.top || self.mark.is_some() => self.remove_parts(),
            Key::Backspace => {
                self.song.head.rows[self.row].mutes |= 1 << self.track;
                self.commit(None);
            }
            Key::Char('b') => self.ask = round(self.ask, 1, ASKS.len()),
            Key::Char('B') if new => self.say = "Nothing here yet.".into(),
            Key::Char('B') => self.mark_parts(),
            Key::Char('C') if new => self.say = "Nothing here yet.".into(),
            Key::Char('C') => {
                let (a, b) = self.meant();
                self.parts = self.song.head.rows[a..=b].to_vec();
                self.mark = None;
                // Right behind it is where a copy goes most often.
                self.row = (b + 1).min(ROWS - 1);
                self.say = if a == b { "Copied this part. V puts one here.".into() } else { format!("Copied {} parts. V puts them here.", b - a + 1) };
            }
            Key::Char('V') => self.paste_parts(),
            _ => {}
        }
        if self.row < self.song.head.row_count as usize {
            self.pattern = self.song.head.rows[self.row].pattern;
        }
    }
}
