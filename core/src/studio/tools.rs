//! The metronome and the tuner. Both borrow the engine: the metronome is a song
//! made of clicks, so it keeps time as exactly as the music does.

use super::*;
use crate::tape::Ear;

/// Beats a minute the metronome goes.
pub const PACE: (u8, u8) = (30, 240);
/// Bars until the metronome's song comes round.
const CYCLE: usize = 4;

/// What is played instead of the song.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Other {
    Click,
    Tone,
    Listen,
}

/// The lines of the metronome.
pub const PACES: [&str; 4] = ["Tempo", "Beats in a bar", "Between them", "Silent bars"];
pub const BETWEEN: [&str; 3] = ["nothing", "one", "three"];
pub const SILENT: [&str; 3] = ["none", "every fourth", "every second"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Metro {
    pub tempo: u8,
    pub beats: u8,
    pub between: u8,
    pub silent: u8,
}

impl Metro {
    pub fn is_silent(&self, bar: usize) -> bool { [false, bar % 4 == 3, bar % 2 == 1][self.silent as usize % 3] }

    /// Four bars of it, whatever their length, fill as many patterns as a bar has beats.
    pub fn song(&self) -> Song {
        let mut s = Song::blank("Metronome");
        let h = &mut s.head;
        (h.tempo, h.duck, h.echo) = (self.tempo, 0, 0);
        for (p, sound) in h.patches.iter_mut().zip([kit::BLOCK, kit::BLOCK, kit::HAT]) {
            *p = sound;
            p.knobs[knob::ECHO] = 0;
        }
        h.row_count = self.beats;
        (0..self.beats as usize).for_each(|i| h.rows[i] = Row::new(i as u8));
        for beat in 0..CYCLE * self.beats as usize {
            if self.is_silent(beat / self.beats as usize) {
                continue;
            }
            for part in 0..4 {
                let step = beat * 4 + part;
                let (track, note, loud) = match part {
                    0 if beat % self.beats as usize == 0 => (0, 72, 100),
                    0 => (1, 62, 74),
                    2 if self.between > 0 => (2, 60, 44),
                    _ if self.between > 1 => (2, 60, 30),
                    _ => continue,
                };
                s.patterns[step / STEPS].tracks[track][step % STEPS] = Step { note, loud, ..Step::EMPTY };
            }
        }
        s
    }
}

pub struct Tools {
    pub metro: Metro,
    pub line: usize,
    /// When it was tapped, in ms.
    taps: Vec<u32>,
    /// The bar and the beat that is heard.
    pub at: Option<(usize, usize)>,
    /// The note the tuner gives.
    pub note: u8,
    /// What it hears: 256 to the semitone. It stays for a moment.
    pub heard: Option<i32>,
    since: u8,
    pub level: i32,
}

impl Tools {
    pub(super) fn new() -> Self {
        let metro = Metro { tempo: 100, beats: 4, between: 0, silent: 0 };
        Tools { metro, line: 0, taps: Vec::new(), at: None, note: 69, heard: None, since: 0, level: 0 }
    }
}

/// The strings of a guitar, high to low, as people count them.
pub const STRINGS: [u8; 6] = [64, 59, 55, 50, 45, 40];

/// One note without end.
fn tone(note: u8) -> Song {
    let mut s = Song::blank("Tone");
    let h = &mut s.head;
    (h.duck, h.tempo) = (0, 60);
    // A sine and a little of what is above it, so that low notes come through.
    h.patches[5] = Patch::new(Machine::Fm, [8, 30, 60, 0, 100, 0, 50, 0, 20, 60, 100, 30, 50, 0, 0, 80]);
    s.patterns[0].tracks[5][0] = Step { note, loud: 80, long: 64, slide: true, ..Step::EMPTY };
    h.rows[0] = Row::new(0);
    s
}

impl Studio {
    pub(super) fn open_tools(&mut self, page: Page) {
        if page == Page::Metronome {
            self.tools.metro.tempo = self.song.head.tempo;
        }
        self.tools.taps.clear();
        self.page = page;
    }

    /// The engine goes back to the song.
    pub fn end_tools(&mut self) {
        if self.other.take().is_some() {
            self.orders.push(Order::Other(None));
        }
        (self.tools.at, self.tools.heard) = (None, None);
    }

    fn start_other(&mut self, o: Other) {
        self.other = Some(o);
        self.orders.push(Order::Other(Some(o)));
    }

    pub(super) fn conduct_other(&mut self, e: &mut Engine, o: Option<Other>) {
        e.ear = None;
        match o {
            None => {
                // Before the song's sounds take the place of the tool's.
                e.hush();
                e.sync(&self.song);
                e.mutes = self.mutes;
            }
            Some(Other::Listen) => {
                e.stop();
                e.ear = Some(alloc::boxed::Box::new(Ear::new()));
            }
            Some(o) => {
                e.sync(&if o == Other::Click { self.tools.metro.song() } else { tone(self.tools.note) });
                e.mutes = 0;
                e.play(From::Row(0));
            }
        }
    }

    pub(super) fn metronome_key(&mut self, key: Key) {
        let t = &mut self.tools;
        let (by, far) = match key {
            Key::Char(' ') if self.other.is_some() => return self.end_tools(),
            Key::Char(' ') => return self.start_other(Other::Click),
            Key::Enter => return self.tap(),
            Key::Up => return t.line = round(t.line, -1, PACES.len()),
            Key::Down => return t.line = round(t.line, 1, PACES.len()),
            Key::Left => (-1, false),
            Key::Right => (1, false),
            Key::Char('c') => {
                let to = t.metro.tempo.clamp(TEMPO.0, TEMPO.1);
                self.song.head.tempo = to;
                self.say = format!("{} goes at {to} now.", self.song.head.name.as_str());
                return self.commit(None);
            }
            _ => match Self::less_more(key) {
                Some(x) => x,
                None => return,
            },
        };
        let m = &mut t.metro;
        match t.line {
            0 => m.tempo = turned(m.tempo, by * if far { 10 } else { 1 }, PACE.0, PACE.1),
            1 => m.beats = turned(m.beats, by, 1, 7),
            2 => m.between = round(m.between as usize, by, BETWEEN.len()) as u8,
            _ => m.silent = round(m.silent as usize, by, SILENT.len()) as u8,
        }
        if self.other.is_some() {
            // Another tempo goes on from here. Another bar begins at its beginning.
            self.orders.push(if t.line == 0 { Order::Pace } else { Order::Other(Some(Other::Click)) });
        }
    }

    /// The tempo from the time between taps.
    fn tap(&mut self) {
        let t = &mut self.tools;
        // Slower than the slowest: a new beginning.
        if t.taps.last().is_some_and(|l| self.now.wrapping_sub(*l) > 2200) {
            t.taps.clear();
        }
        if t.taps.len() == 8 {
            t.taps.remove(0);
        }
        t.taps.push(self.now);
        let n = t.taps.len() as u32 - 1;
        if n < 2 {
            self.say = "Go on, tap Enter in time.".into();
            return;
        }
        let all = self.now.wrapping_sub(t.taps[0]).max(1);
        t.metro.tempo = ((60_000 * n + all / 2) / all).clamp(PACE.0 as u32, PACE.1 as u32) as u8;
        self.say = format!("{} beats a minute. Space starts it.", t.metro.tempo);
        if self.other.is_some() {
            self.orders.push(Order::Pace);
        }
    }

    pub(super) fn tuner_key(&mut self, key: Key) {
        let note = self.tools.note;
        let to = match key {
            Key::Char(' ') if self.other == Some(Other::Tone) => return self.end_tools(),
            Key::Char(' ') => return self.start_other(Other::Tone),
            Key::Enter if self.other == Some(Other::Listen) => return self.end_tools(),
            Key::Enter if !self.microphone => {
                self.say = "No microphone here. Space gives you the note.".into();
                return;
            }
            Key::Enter => return self.start_other(Other::Listen),
            Key::Left | Key::Char('n') => note - 1,
            Key::Right | Key::Char('m') => note + 1,
            Key::Down | Key::Char('N') => note - 12,
            Key::Up | Key::Char('M') => note + 12,
            Key::Char(c @ '1'..='6') => STRINGS[c as usize - '1' as usize],
            _ => return,
        };
        self.tools.note = if (LOW..=HIGH).contains(&to) { to } else { note };
        if self.other == Some(Other::Tone) {
            self.orders.push(Order::Other(Some(Other::Tone)));
        }
    }

    /// See what the metronome and the tuner are doing.
    pub(super) fn watch_tools(&mut self, e: &Engine) {
        let t = &mut self.tools;
        if self.other == Some(Other::Click) && self.look.playing {
            let beat = (self.look.row as usize * STEPS + self.look.step as usize) / 4;
            t.at = Some((beat / t.metro.beats as usize % CYCLE, beat % t.metro.beats as usize));
        }
        // Four times a second is as fast as anybody turns a peg.
        if let Some(ear) = e.ear.as_ref().filter(|_| self.ticks % 4 == 0) {
            t.level = ear.level();
            match ear.pitch() {
                Some(p) => (t.heard, t.since) = (Some(p), 0),
                None => {
                    t.since = t.since.saturating_add(1);
                    if t.since > 6 {
                        t.heard = None;
                    }
                }
            }
        }
    }
}

/// The nearest note, and how many hundredths of a semitone away.
pub fn nearest(pitch: i32) -> (u8, i32) {
    let note = (pitch + SEMITONE / 2) / SEMITONE;
    let off = (pitch - note * SEMITONE) * 100;
    (note as u8, (off + off.signum() * SEMITONE / 2) / SEMITONE)
}
