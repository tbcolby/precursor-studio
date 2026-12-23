//! A song: eight sounds, sixteen patterns of sixteen steps, and an order to
//! play them in. Also how a song is written down and read back.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use crate::math::SEMITONE;
use crate::show::Show;
use crate::tape::Tape;

pub const TRACKS: usize = 8;
pub const STEPS: usize = 16;
pub const PATTERNS: usize = 16;
pub const ROWS: usize = 48;
pub const KNOBS: usize = 16;
/// Recordings a song can have.
pub const TAPES: usize = 4;
/// Changes one step can carry for itself.
pub const HELD: usize = 3;
/// Tracks from here on play notes; the ones before are drums.
pub const DRUMS: usize = 4;
/// The one track that can play several notes at once.
pub const CHORDS: usize = 7;
/// Lowest and highest note there is.
pub const LOW: u8 = 24;
pub const HIGH: u8 = 96;

pub const TRACK_NAMES: [&str; TRACKS] = ["Kick", "Snare", "Hat", "Perc", "Bass", "Lead", "Duet", "Chord"];

/// What makes the sound before the filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Machine {
    /// A tone that falls, with some hiss: kicks, toms, snares.
    Drum,
    /// Hiss and ringing metal: hats, claps, shakers.
    Noise,
    /// A wave from the table, doubled and thickened.
    Wave,
    /// One sine bending another.
    Fm,
    /// A plucked string.
    String,
    /// One of the song's recordings.
    Tape(u8),
    /// A drum head with its own tones, a stick, and wires below it.
    Skin,
    /// Nine pipes to a key, and a speaker that turns.
    Organ,
    /// Somebody singing vowels.
    Sing,
    /// Strings on a wooden body, strummed.
    Guitar,
}

impl Machine {
    /// Those that need no recording.
    pub const ALL: [Machine; 9] = [
        Machine::Drum,
        Machine::Skin,
        Machine::Noise,
        Machine::Wave,
        Machine::Organ,
        Machine::Sing,
        Machine::Fm,
        Machine::String,
        Machine::Guitar,
    ];
    /// By the number they are stored as. Only ever longer, never in another order.
    const CODES: [Machine; 13] = [
        Machine::Drum,
        Machine::Noise,
        Machine::Wave,
        Machine::Fm,
        Machine::String,
        Machine::Tape(0),
        Machine::Tape(1),
        Machine::Tape(2),
        Machine::Tape(3),
        Machine::Skin,
        Machine::Organ,
        Machine::Sing,
        Machine::Guitar,
    ];

    /// The number it is stored as.
    fn code(self) -> u8 {
        Self::CODES.iter().position(|m| *m == self).unwrap_or(0) as u8
    }

    /// Hit once, and as long as it likes, whatever the length of the note.
    pub fn struck(self) -> bool { matches!(self, Machine::Drum | Machine::Noise | Machine::Skin) }

    pub fn name(self) -> &'static str {
        match self {
            Machine::Drum => "Drum",
            Machine::Noise => "Noise",
            Machine::Wave => "Wave",
            Machine::Fm => "Bell",
            Machine::String => "String",
            Machine::Skin => "Skin",
            Machine::Organ => "Organ",
            Machine::Sing => "Voice",
            Machine::Guitar => "Guitar",
            Machine::Tape(i) => ["Tape 1", "Tape 2", "Tape 3", "Tape 4"][i as usize % TAPES],
        }
    }

    /// What the first four knobs do.
    pub fn knobs(self) -> [&'static str; 4] {
        match self {
            Machine::Drum => ["Tune", "Bend", "Snap", "Hiss"],
            Machine::Noise => ["Tune", "Metal", "Claps", "Apart"],
            Machine::Wave => ["Shape", "Wide", "Sub", "Air"],
            Machine::Fm => ["Ratio", "Depth", "Bite", "Rough"],
            Machine::String => ["Bright", "Ring", "Pick", "Breath"],
            Machine::Skin => ["Tune", "Where", "Stick", "Wires"],
            Machine::Organ => ["Pipes", "Bright", "Ping", "Spin"],
            Machine::Sing => ["Vowel", "Before", "Size", "Breath"],
            Machine::Guitar => ["Bright", "Ring", "Body", "Strum"],
            Machine::Tape(_) => ["From", "Long", "Slices", "Way"],
        }
    }
}

/// The knobs every sound has, after the machine's own four.
pub mod knob {
    pub const CUT: usize = 4;
    pub const PEAK: usize = 5;
    pub const SWEEP: usize = 6;
    pub const KIND: usize = 7;
    pub const ATTACK: usize = 8;
    pub const DECAY: usize = 9;
    pub const SUSTAIN: usize = 10;
    pub const RELEASE: usize = 11;
    pub const WOBBLE: usize = 12;
    pub const SPEED: usize = 13;
    pub const ECHO: usize = 14;
    pub const LEVEL: usize = 15;
    pub const NAMES: [&str; 12] = [
        "Cut", "Peak", "Sweep", "Filter", "Attack", "Decay", "Sustain", "Release", "Wobble", "Speed", "Echo", "Level",
    ];
}

/// A sound: a machine and sixteen knobs from 0 to 100.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Patch {
    pub machine: Machine,
    pub knobs: [u8; KNOBS],
}

/// One place in a pattern. Empty while `loud` is 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub note: u8,
    /// 0..=100
    pub loud: u8,
    /// In halves of a step, 1..=64.
    pub long: u8,
    /// Which of [`CHORD_NAMES`], for the chord track.
    pub chord: u8,
    /// Hits in this step, 1..=4.
    pub roll: u8,
    /// Glide here from the note before instead of starting anew.
    pub slide: bool,
    /// Knobs that are different for this step only: (knob, value), or [`FREE`].
    pub held: [(u8, u8); HELD],
}

pub const FREE: (u8, u8) = (255, 0);

impl Step {
    pub const EMPTY: Step = Step { note: 60, loud: 0, long: 2, chord: 0, roll: 1, slide: false, held: [FREE; HELD] };

    pub fn on(&self) -> bool { self.loud > 0 }

    pub fn held(&self, knob: usize) -> Option<u8> { self.held.iter().find(|h| h.0 as usize == knob).map(|h| h.1) }

    /// Give this step its own value for a knob. False if it has no room for one more.
    pub fn hold(&mut self, knob: usize, value: u8) -> bool {
        let at = self.held.iter().position(|h| h.0 as usize == knob).or_else(|| self.held.iter().position(|h| *h == FREE));
        if let Some(i) = at {
            self.held[i] = (knob as u8, value);
        }
        at.is_some()
    }
}

pub type Line = [Step; STEPS];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pattern {
    pub tracks: [Line; TRACKS],
}

impl Pattern {
    pub const EMPTY: Pattern = Pattern { tracks: [[Step::EMPTY; STEPS]; TRACKS] };

    pub fn is_empty(&self) -> bool { self.tracks.iter().flatten().all(|s| !s.on()) }
}

/// A pattern that the open song, its past and the engine have in common until one
/// of them changes it. Used like the pattern itself.
#[derive(Clone, Debug)]
pub struct Shared(Arc<Pattern>);

impl Shared {
    pub fn new(p: Pattern) -> Self { Shared(Arc::new(p)) }
}

impl PartialEq for Shared {
    fn eq(&self, other: &Self) -> bool { Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0 }
}

impl Eq for Shared {}

impl core::ops::Deref for Shared {
    type Target = Pattern;
    fn deref(&self) -> &Pattern { &self.0 }
}

impl core::ops::DerefMut for Shared {
    fn deref_mut(&mut self) -> &mut Pattern { Arc::make_mut(&mut self.0) }
}

/// One line of the song: a pattern, how often, who is silent, and how much higher.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub pattern: u8,
    pub times: u8,
    /// Bit 0 is the first track.
    pub mutes: u8,
    /// Semitones, for everything but the drums.
    pub shift: i8,
    /// Which of [`SECTIONS`] begins here. 0: the one before goes on.
    pub section: u8,
}

/// What the sections of a song can be called.
pub const SECTIONS: [&str; 10] = ["", "Intro", "Verse", "Chorus", "Bridge", "Build", "Break", "Drop", "Solo", "End"];

impl Row {
    pub const fn new(pattern: u8) -> Self { Row { pattern, times: 1, mutes: 0, shift: 0, section: 0 } }
}

pub const NAME: usize = 18;

/// A short name, kept in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Name([u8; NAME]);

impl Name {
    pub fn bytes(&self) -> [u8; NAME] { self.0 }

    /// Anything that can't be shown is left out.
    pub fn from_bytes(b: [u8; NAME]) -> Self { Self::new(core::str::from_utf8(&b).unwrap_or("")) }

    /// The letters that can be shown, as many as fit.
    pub fn new(s: &str) -> Self {
        let mut n = [0; NAME];
        let ok = s.bytes().filter(|b| (32..127).contains(b));
        for (to, from) in n.iter_mut().zip(ok) {
            *to = from;
        }
        Name(n)
    }

    pub fn as_str(&self) -> &str {
        let len = self.0.iter().position(|b| *b == 0).unwrap_or(NAME);
        core::str::from_utf8(&self.0[..len]).unwrap_or("")
    }
}

/// Everything about a song but its patterns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head {
    pub name: Name,
    /// Beats a minute, 50..=200.
    pub tempo: u8,
    /// How late every second step is, 0..=100.
    pub swing: u8,
    /// 0 is C.
    pub root: u8,
    /// Which of [`SCALES`].
    pub scale: u8,
    /// How far the kick pushes everything else down.
    pub duck: u8,
    /// Which of [`ECHOES`].
    pub echo: u8,
    /// How much of the echo comes back.
    pub again: u8,
    /// The whole mix: how hard it is pushed into the limiter, and its low and
    /// high ends. 50 leaves it as it is.
    pub push: u8,
    pub low: u8,
    pub high: u8,
    /// How large a room it is in, and how old a tape it runs over. 0: neither.
    pub room: u8,
    pub tape: u8,
    /// The [`Tape::mark`] of each recording, 0 for none. The recordings
    /// themselves are stored apart: they are large and never change.
    pub tapes: [u32; TAPES],
    pub patches: [Patch; TRACKS],
    pub rows: [Row; ROWS],
    pub row_count: u8,
}

impl Head {
    /// First and last part of the section that `i` belongs to.
    pub fn section(&self, i: usize) -> (usize, usize) {
        let rows = &self.rows[..self.row_count as usize];
        let i = i.min(rows.len() - 1);
        let from = (0..=i).rev().find(|k| rows[*k].section > 0).unwrap_or(0);
        let to = (i + 1..rows.len()).find(|k| rows[*k].section > 0).unwrap_or(rows.len()) - 1;
        (from, to)
    }

    /// First and last part of what goes together on stage: a section, or one part
    /// if there are no sections.
    pub fn scene(&self, i: usize) -> (usize, usize) {
        if self.rows[..self.row_count as usize].iter().any(|r| r.section > 0) { self.section(i) } else { (i, i) }
    }

    /// "Verse 2", or nothing if it has no name. Counted only if there is more than one.
    pub fn section_name(&self, i: usize) -> String {
        let from = self.section(i).0;
        let which = self.rows[from].section;
        let same = |n: usize| self.rows[..n].iter().filter(|r| r.section == which).count();
        let name = SECTIONS[which as usize % SECTIONS.len()];
        if which == 0 || same(self.row_count as usize) == 1 { name.into() } else { format!("{name} {}", same(from + 1)) }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Song {
    pub head: Head,
    /// Always [`PATTERNS`] of them.
    pub patterns: Vec<Shared>,
    /// The recordings named in `head.tapes`, as far as they were found.
    pub tapes: [Option<Arc<Tape>>; TAPES],
    /// The take that was kept: the song as somebody played it.
    pub show: Option<Arc<Show>>,
}

pub const TEMPO: (u8, u8) = (50, 200);

/// Echo times in steps, and what they are called.
pub const ECHOES: [(u8, &str); 6] = [(1, "1 step"), (2, "2 steps"), (3, "3 steps"), (4, "1 beat"), (6, "6 steps"), (8, "2 beats")];

/// Scales: name, and the semitones that belong to it, bit 0 the first.
pub const SCALES: [(&str, u16); 8] = [
    ("any note", 0xfff),
    ("major", 0b1010_1011_0101),
    ("minor", 0b0101_1010_1101),
    ("dorian", 0b0110_1010_1101),
    ("mixolydian", 0b0110_1011_0101),
    ("harmonic minor", 0b1001_1010_1101),
    ("five notes", 0b0010_1001_0101),
    ("blues", 0b0100_1110_1001),
];

/// Chords as semitones above the lowest note.
pub const CHORDS_ABOVE: [&[u8]; 18] = [
    &[0],
    &[0, 4, 7],
    &[0, 3, 7],
    &[0, 4, 7, 11],
    &[0, 3, 7, 10],
    &[0, 4, 7, 10],
    &[0, 4, 7, 14],
    &[0, 3, 7, 14],
    &[0, 5, 7],
    &[0, 7, 12],
    &[0, 3, 6, 10],
    // Turned round, so that hands move less from one chord to the next.
    &[0, 3, 8],
    &[0, 5, 9],
    &[0, 5, 8],
    &[0, 3, 6],
    &[0, 4, 8],
    &[0, 3, 6, 9],
    &[0, 2, 7],
];
pub const CHORD_NAMES: [&str; 18] =
    ["one note", "major", "minor", "major 7", "minor 7", "7", "major 9", "minor 9", "sus 4", "power", "half dim", "major /3", "major /5", "minor /5", "dim", "aug", "dim 7", "sus 2"];

const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

pub fn note_name(note: u8) -> &'static str { NOTE_NAMES[note as usize % 12] }

/// Middle C is C4.
pub fn octave(note: u8) -> i32 { note as i32 / 12 - 1 }

pub fn in_scale(note: u8, root: u8, scale: u8) -> bool {
    SCALES[scale as usize % SCALES.len()].1 >> ((note + 12 - root % 12) % 12) & 1 == 1
}

/// The next note of the scale above (`by` 1) or below (`by` -1).
pub fn next_note(note: u8, by: i32, root: u8, scale: u8) -> u8 {
    let mut n = note as i32 + by.signum();
    while (LOW as i32..=HIGH as i32).contains(&n) {
        if in_scale(n as u8, root, scale) {
            return n as u8;
        }
        n += by.signum();
    }
    note
}

/// The `degree`th note of the scale from the first one at or above `from`.
pub fn degree(from: u8, degree: usize, root: u8, scale: u8) -> u8 {
    (from..=HIGH).filter(|n| in_scale(*n, root, scale)).nth(degree).unwrap_or(HIGH)
}

/// How a recording is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// To its end, however short the note.
    Once,
    /// As long as the note.
    Held,
    /// Round and round, as long as the note.
    Loop,
    /// From the end to the start.
    Back,
}

/// The Way knob has four places: 0, 33, 66 and 99.
pub fn way(knob: u8) -> Way { [Way::Once, Way::Held, Way::Loop, Way::Back][(knob as usize + 16).min(131) / 33] }

/// The Slices knob has six places, 20 apart. The last is "at every hit".
pub const CUTS: [usize; 5] = [1, 2, 4, 8, 16];

/// The part of a recording that From and Long leave.
pub fn region(tape: &Tape, k: &[u8; KNOBS]) -> (usize, usize) {
    let from = tape.len() * k[0].min(99) as usize / 100;
    (from, from + ((tape.len() - from) * k[1].max(1) as usize / 100).max(1))
}

/// Hits further in than this start a new piece.
const APART: usize = 200;

pub fn pieces(tape: &Tape, k: &[u8; KNOBS]) -> usize {
    match CUTS.get((k[2] as usize + 10) / 20) {
        Some(n) => *n,
        None => {
            let (from, to) = region(tape, k);
            1 + tape.hits.iter().filter(|h| (from + APART..to).contains(&(**h as usize))).count()
        }
    }
}

/// Where the `i`th piece begins and ends.
pub fn piece(tape: &Tape, k: &[u8; KNOBS], i: usize) -> (usize, usize) {
    let (from, to) = region(tape, k);
    match CUTS.get((k[2] as usize + 10) / 20) {
        Some(n) => (from + (to - from) * i / n, (from + (to - from) * (i + 1) / n).max(from + 1)),
        None => {
            let hit = |i: usize| tape.hits.iter().map(|h| *h as usize).filter(|h| (from + APART..to).contains(h)).nth(i);
            (if i == 0 { from } else { hit(i - 1).unwrap_or(from) }, hit(i).unwrap_or(to))
        }
    }
}

impl Patch {
    pub const fn new(machine: Machine, knobs: [u8; KNOBS]) -> Self { Self { machine, knobs } }

    /// The knobs, with those a step holds for itself.
    pub fn with(&self, held: &[(u8, u8); HELD]) -> [u8; KNOBS] {
        let mut k = self.knobs;
        for (at, value) in held {
            if let Some(x) = k.get_mut(*at as usize) {
                *x = *value;
            }
        }
        k
    }

    pub fn name(&self, knob: usize) -> &'static str {
        if knob < 4 { self.machine.knobs()[knob] } else { knob::NAMES[(knob - 4) % 12] }
    }
}

impl Song {
    /// Nothing written yet, but a set of sounds to begin with.
    pub fn blank(name: &str) -> Self {
        let mut rows = [Row::new(0); ROWS];
        rows[0].times = 4;
        Song {
            head: Head {
                name: Name::new(name),
                tempo: 112,
                swing: 0,
                root: 9,
                scale: 2,
                duck: 30,
                echo: 2,
                again: 40,
                push: 50,
                low: 50,
                high: 50,
                room: 0,
                tape: 0,
                tapes: [0; TAPES],
                patches: crate::kit::START,
                rows,
                row_count: 1,
            },
            patterns: alloc::vec![Shared::new(Pattern::EMPTY); PATTERNS],
            tapes: Default::default(),
            show: None,
        }
    }

    /// For the sound check: low, middle and high tones, then everything at once.
    pub fn check() -> Self {
        let mut s = Song::blank("Sound check");
        s.head.tempo = 100;
        s.head.push = 50;
        s.head.rows[0] = Row::new(0);
        s.head.rows[1] = Row { times: 4, ..Row::new(1) };
        s.head.row_count = 2;
        let tone = |note| Step { note, loud: 90, long: 7, ..Step::EMPTY };
        let mut plain = crate::kit::START[5];
        plain.knobs = [0, 0, 0, 0, 100, 0, 50, 0, 10, 60, 100, 20, 50, 0, 0, 84];
        s.head.patches[5] = plain;
        for (i, note) in [45, 57, 69, 93].into_iter().enumerate() {
            s.patterns[0].tracks[5][i * 4] = tone(note);
        }
        let busy = [58, 60, 60, 60, 60, 60, 70, 50, 0, 70, 60, 60, 60, 60, 60, 70];
        for t in 0..TRACKS {
            if t != 5 {
                s.head.patches[t] = Patch::new(Machine::Wave, busy);
            }
            for i in (t % 4..STEPS).step_by(4) {
                s.patterns[1].tracks[t][i] = Step { note: [45, 52, 57, 60, 33, 72, 64, 57][t], loud: 60, long: 8, ..Step::EMPTY };
            }
        }
        s
    }

    /// Copy without asking for memory.
    pub fn copy_from(&mut self, other: &Song) {
        self.head = other.head;
        self.patterns.clone_from(&other.patterns);
        self.tapes.clone_from(&other.tapes);
        self.show.clone_from(&other.show);
    }

    /// Put a recording in a place, or take it out.
    pub fn set_tape(&mut self, i: usize, tape: Option<Arc<Tape>>) {
        self.head.tapes[i] = tape.as_ref().map_or(0, |t| t.mark());
        self.tapes[i] = tape;
    }

    /// The recording a sound plays, if it plays one.
    pub fn tape_of(&self, p: &Patch) -> Option<&Arc<Tape>> {
        let Machine::Tape(i) = p.machine else { return None };
        self.tapes[i as usize % TAPES].as_ref()
    }

    /// Into how many pieces a sound's recording is cut. 1 if it isn't.
    pub fn pieces(&self, p: &Patch) -> usize { self.tape_of(p).map_or(1, |t| pieces(t, &p.knobs)) }

    /// Samples there is still room for, not counting what is at `i`.
    pub fn tape_room(&self, i: usize) -> usize {
        let used: usize = (0..TAPES).filter(|t| *t != i).filter_map(|t| self.tapes[t].as_ref()).map(|t| t.len()).sum();
        crate::tape::ROOM.saturating_sub(used)
    }

    pub fn row(&self, i: usize) -> Row { self.head.rows[i.min(self.head.row_count.max(1) as usize - 1)] }

    /// Bars in the whole song.
    pub fn bars(&self) -> u32 { self.head.rows[..self.head.row_count as usize].iter().map(|r| r.times as u32).sum() }

    /// Seconds the whole song takes.
    pub fn seconds(&self) -> u32 { self.bars() * 240 / self.head.tempo.max(1) as u32 }
}

pub fn pitch(note: u8) -> i32 { note as i32 * SEMITONE }

// ---- Written down ----

/// Starts every saved song; the last byte is the version. 1 had no `push`,
/// `low` and `high`, 2 no recordings, 3 no sections,
/// 4 no room, no tape and four machines fewer, 5 four chords fewer, 6 no take.
const MARK: [u8; 5] = *b"STUD\x07";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Written by a later Studio. Leave it alone.
    Newer,
    /// Not a song, or not all of it.
    Damaged,
}

/// Catches any change to the bytes that a worn-out memory might make.
fn sum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5u32, |h, b| (h ^ *b as u32).wrapping_mul(0x0100_0193).rotate_left(5))
}

fn write_step(out: &mut Vec<u8>, at: usize, s: &Step) {
    let held = s.held.iter().filter(|h| **h != FREE).count() as u8;
    out.extend([at as u8 | held << 4 | (s.slide as u8) << 6, s.note, s.loud, s.long, s.chord & 15 | (s.roll - 1) << 4 | s.chord >> 4 << 6]);
    for h in s.held.iter().filter(|h| **h != FREE) {
        out.extend([h.0, h.1]);
    }
}

pub struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    pub fn byte(&mut self, low: u8, high: u8) -> Result<u8, Trouble> {
        let (first, rest) = self.0.split_first().ok_or(Trouble::Damaged)?;
        self.0 = rest;
        if (low..=high).contains(first) { Ok(*first) } else { Err(Trouble::Damaged) }
    }
}

impl Song {
    /// Empty steps take no room: a song is one to five thousand bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let h = &self.head;
        let mut out = Vec::with_capacity(3000);
        out.extend(MARK);
        out.extend(h.name.0);
        out.extend([h.tempo, h.swing, h.root, h.scale, h.duck, h.echo, h.again]);
        for p in &h.patches {
            out.push(p.machine.code());
            out.extend(p.knobs);
        }
        out.push(h.row_count);
        for r in &h.rows[..h.row_count as usize] {
            out.extend([r.pattern, r.times, r.mutes, r.shift as u8]);
        }
        for p in &self.patterns {
            for line in &p.tracks {
                out.push(line.iter().filter(|s| **s != Step::EMPTY).count() as u8);
                for (i, s) in line.iter().enumerate().filter(|(_, s)| **s != Step::EMPTY) {
                    write_step(&mut out, i, s);
                }
            }
        }
        out.extend([h.push, h.low, h.high]);
        h.tapes.iter().for_each(|t| out.extend(t.to_le_bytes()));
        out.extend(h.rows[..h.row_count as usize].iter().map(|r| r.section));
        out.extend([h.room, h.tape]);
        out.push(self.show.is_some() as u8);
        if let Some(s) = &self.show {
            s.to_bytes(&mut out);
        }
        let s = sum(&out);
        out.extend(s.to_le_bytes());
        out
    }

    /// The name alone, for a list.
    pub fn name_in(bytes: &[u8]) -> Result<Name, Trouble> {
        if bytes.len() < MARK.len() + NAME || bytes[..4] != MARK[..4] {
            return Err(Trouble::Damaged);
        }
        if bytes[4] > MARK[4] {
            return Err(Trouble::Newer);
        }
        let mut n = [0; NAME];
        n.copy_from_slice(&bytes[5..5 + NAME]);
        let len = n.iter().position(|b| *b == 0).unwrap_or(NAME);
        let fine = n[..len].iter().all(|b| (32..127).contains(b)) && n[len..].iter().all(|b| *b == 0);
        if fine { Ok(Name(n)) } else { Err(Trouble::Damaged) }
    }

    /// Whatever comes back Ok can be played: every number is checked.
    pub fn from_bytes(bytes: &[u8]) -> Result<Song, Trouble> {
        let name = Self::name_in(bytes)?;
        let (body, end) = bytes.split_at(bytes.len() - 4);
        if sum(body).to_le_bytes() != *end {
            return Err(Trouble::Damaged);
        }
        let mut song = Song::blank("");
        let r = &mut Reader(body.get(MARK.len() + NAME..).ok_or(Trouble::Damaged)?);
        let h = &mut song.head;
        h.name = name;
        h.tempo = r.byte(TEMPO.0, TEMPO.1)?;
        h.swing = r.byte(0, 100)?;
        h.root = r.byte(0, 11)?;
        h.scale = r.byte(0, SCALES.len() as u8 - 1)?;
        h.duck = r.byte(0, 100)?;
        h.echo = r.byte(0, ECHOES.len() as u8 - 1)?;
        h.again = r.byte(0, 100)?;
        for p in &mut h.patches {
            p.machine = Machine::CODES[r.byte(0, Machine::CODES.len() as u8 - 1)? as usize];
            for k in &mut p.knobs {
                *k = r.byte(0, 100)?;
            }
        }
        h.row_count = r.byte(1, ROWS as u8)?;
        for row in &mut h.rows[..h.row_count as usize] {
            row.pattern = r.byte(0, PATTERNS as u8 - 1)?;
            row.times = r.byte(1, 16)?;
            row.mutes = r.byte(0, 255)?;
            row.shift = r.byte(0, 255)? as i8;
            if !(-12..=12).contains(&row.shift) {
                return Err(Trouble::Damaged);
            }
        }
        for p in &mut song.patterns {
            for line in &mut p.tracks {
                for _ in 0..r.byte(0, STEPS as u8)? {
                    let first = r.byte(0, 127)?;
                    let mut s = Step { note: r.byte(LOW, HIGH)?, loud: r.byte(0, 100)?, long: r.byte(1, 64)?, ..Step::EMPTY };
                    let packed = r.byte(0, 127)?;
                    s.chord = packed & 15 | (packed >> 6) << 4;
                    s.roll = (packed >> 4 & 3) + 1;
                    s.slide = first >> 6 & 1 == 1;
                    if s.chord as usize >= CHORD_NAMES.len() {
                        return Err(Trouble::Damaged);
                    }
                    for held in s.held.iter_mut().take((first >> 4 & 3) as usize) {
                        *held = (r.byte(0, KNOBS as u8 - 1)?, r.byte(0, 100)?);
                    }
                    line[(first & 15) as usize] = s;
                }
            }
        }
        if bytes[4] >= 2 {
            let h = &mut song.head;
            for k in [&mut h.push, &mut h.low, &mut h.high] {
                *k = r.byte(0, 100)?;
            }
        }
        if bytes[4] >= 3 {
            for t in &mut song.head.tapes {
                *t = u32::from_le_bytes([r.byte(0, 255)?, r.byte(0, 255)?, r.byte(0, 255)?, r.byte(0, 255)?]);
            }
        }
        if bytes[4] >= 4 {
            let n = song.head.row_count as usize;
            for row in &mut song.head.rows[..n] {
                row.section = r.byte(0, SECTIONS.len() as u8 - 1)?;
            }
        }
        if bytes[4] >= 5 {
            let h = &mut song.head;
            for k in [&mut h.room, &mut h.tape] {
                *k = r.byte(0, 100)?;
            }
        }
        if bytes[4] >= 7 && r.byte(0, 1)? == 1 {
            song.show = Some(Arc::new(Show::read(r)?));
        }
        if r.0.is_empty() { Ok(song) } else { Err(Trouble::Damaged) }
    }
}
