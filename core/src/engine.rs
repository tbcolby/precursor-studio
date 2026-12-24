//! Plays a song: keeps the time, starts the voices, mixes them.
//!
//! [`Engine::render`] is the only way sound comes out, on the device, in the web
//! page and in the tests. It never asks for memory. How many samples are asked
//! for at once makes no difference to what they are.

use crate::math::*;
use crate::show::{Act, Moment, Move, Show, MOVES, TRICKS};
use crate::song::*;
use crate::space::{Reel, Room};
use crate::tape::{self, Ear, Take};
use crate::voice::*;
use alloc::sync::Arc;

/// Longest echo, just over a second.
const ECHO: usize = 8192;
/// Samples between two looks for the screen.
const LOOK: usize = 256;
/// Looks kept, so that the screen can show what is heard now and not what was
/// just worked out: half a second.
const LOOKS: usize = 16;

/// What the screens need to know about one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub playing: bool,
    pub song: bool,
    pub pattern: u8,
    pub step: u8,
    /// How far into the step, 0..=255.
    pub part: u8,
    pub row: u8,
    pub time: u8,
    /// How loud each track is, 0..=255: [`METER`] to the octave, so 6 dB.
    pub levels: [u8; TRACKS],
    /// How far the limiter turns the mix down, the same way.
    pub squeeze: u8,
    /// Goes up by one each time a track starts a note.
    pub hits: [u8; TRACKS],
    /// Where in its recording each track is, in samples. `u16::MAX` if it plays none.
    pub places: [u16; TRACKS],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    /// Go round this pattern.
    Pattern(u8),
    /// Play the song from this row.
    Row(u8),
}

/// Things to do on stage. Each ends by itself at the next bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trick {
    /// No drums.
    Drop,
    /// The same two steps over and over.
    Stutter,
    /// Everything into the echo.
    Throw,
    /// The drums roll into the next bar.
    Fill,
}

/// Several hits in one step.
#[derive(Clone, Copy)]
struct Roll {
    left: u8,
    until: i32,
    every: i32,
    note: Note,
}

pub struct Engine {
    song: Song,
    tables: Tables,
    voices: [Voice; TRACKS],
    /// For looking at a sound without playing it.
    spare: Voice,
    rolls: [Option<Roll>; TRACKS],
    // Where we are.
    playing: bool,
    whole: bool,
    pattern: u8,
    next: Option<u8>,
    row: u8,
    time: u8,
    step: u8,
    /// Samples until the next step, and in this one, times 256.
    until: i32,
    length: i32,
    /// Notes started, for noise that differs from hit to hit.
    count: u32,
    /// A step already played by hand: (track, step).
    skip: Option<(u8, u8)>,
    // Played by hand.
    pub mutes: u8,
    tricks: [bool; TRICKS],
    stutter: u8,
    sweep: i32,
    /// A fill has just ended: this bar begins with a crash.
    crash: bool,
    /// The part that comes at the next bar, whatever the song says.
    go: Option<u8>,
    /// Go round this section.
    stay: bool,
    // The take. Room for all of it is there from the start.
    now: Moment,
    log: alloc::vec::Vec<Move>,
    /// Where the take began, and where it ended. No beginning: not writing one down.
    began: Option<(u8, u8)>,
    ended: Option<Moment>,
    /// The take that is played again, and how far.
    again: Option<(Arc<Show>, usize)>,
    // Mixing.
    duck: i32,
    ducked: i32,
    line: alloc::vec::Vec<i16>,
    at: usize,
    late: usize,
    echo: i32,
    dull: i32,
    slow: i32,
    master: Filter,
    swept: i32,
    /// Which side of the middle the sweep was on. It changes only once nothing of it is heard.
    thin: bool,
    hall: Room,
    reel: Reel,
    dc: (i32, i32),
    // The tone of the whole, and the limiter, which works two milliseconds behind
    // so that it sees what comes.
    low: i32,
    high: i32,
    ahead: [i32; BLOCK],
    /// How much the block in `ahead` may be turned up, and how much it is now. Of 32768.
    room: i32,
    gain: i32,
    held_back: i32,
    /// Set by whoever listens. Not part of the song.
    volume: i32,
    /// The volume at the end of the last block. It gets to the other one in the next.
    was: i32,
    // How loud each track has been, for the meters and for [`Engine::balance`].
    peak: [i32; TRACKS],
    power: [u64; TRACKS],
    counted: [u32; TRACKS],
    /// The recording being made.
    pub take: Option<Take>,
    /// The tuner listens.
    pub ear: Option<alloc::boxed::Box<Ear>>,
    /// The last sample, and what is left of a sound that was cut off.
    last: i32,
    tail: i32,
    // Out.
    ready: [i16; BLOCK],
    given: usize,
    clock: u64,
    looks: [Look; LOOKS],
    hits: [u8; TRACKS],
    scope: [i8; 256],
    quiet: u32,
}

const ONE: i32 = 1 << 15;

impl Engine {
    pub fn new(song: &Song) -> Self {
        Engine {
            song: song.clone(),
            tables: Tables::new(),
            voices: core::array::from_fn(|i| Voice::new(if i == CHORDS { NOTES } else { 1 })),
            spare: Voice::new(1),
            rolls: [None; TRACKS],
            playing: false,
            whole: false,
            pattern: 0,
            next: None,
            row: 0,
            time: 0,
            step: 0,
            until: 0,
            length: 1,
            count: 0,
            skip: None,
            mutes: 0,
            tricks: [false; TRICKS],
            stutter: 0,
            sweep: 0,
            crash: false,
            go: None,
            stay: false,
            now: Moment::default(),
            log: alloc::vec::Vec::with_capacity(MOVES),
            began: None,
            ended: None,
            again: None,
            duck: 0,
            ducked: ONE,
            line: alloc::vec![0; ECHO],
            at: 0,
            late: 0,
            echo: 0,
            dull: 0,
            slow: 0,
            master: Filter::default(),
            swept: 0,
            thin: false,
            hall: Room::new(),
            reel: Reel::new(),
            dc: (0, 0),
            low: 0,
            high: 0,
            ahead: [0; BLOCK],
            room: ONE,
            gain: ONE,
            held_back: ONE,
            volume: ONE,
            was: ONE,
            peak: [0; TRACKS],
            power: [0; TRACKS],
            counted: [0; TRACKS],
            take: None,
            ear: None,
            last: 0,
            tail: 0,
            ready: [0; BLOCK],
            given: BLOCK,
            clock: 0,
            looks: [Look::default(); LOOKS],
            hits: [0; TRACKS],
            scope: [0; 256],
            quiet: u32::MAX / 2,
        }
    }

    /// Take over a changed song. What sounds goes on sounding.
    pub fn sync(&mut self, song: &Song) {
        self.song.copy_from(song);
        self.row = self.row.min(song.head.row_count.max(1) - 1);
    }

    /// Nothing sounds from here on, but for a fade of a few milliseconds from
    /// where the sound was.
    fn cut(&mut self) {
        self.voices.iter_mut().for_each(Voice::silence);
        self.line.fill(0);
        (self.at, self.echo, self.dull, self.slow, self.late) = (0, 0, 0, 0, self.echo_length());
        (self.master, self.swept, self.thin, self.dc) = (Filter::default(), 0, false, (0, 0));
        (self.duck, self.ducked) = (0, ONE);
        self.hall.clear(self.song.head.room);
        self.reel.clear(self.song.head.tape);
        (self.low, self.high, self.ahead, self.room, self.gain) = (0, 0, [0; BLOCK], ONE, ONE);
        self.tail = if self.quiet() { 0 } else { self.last };
        self.given = BLOCK;
    }

    /// Start from the top, always exactly the same way.
    pub fn play(&mut self, from: From) {
        self.cut();
        self.rolls = [None; TRACKS];
        (self.count, self.sweep) = (0, 0);
        (self.step, self.until, self.time, self.next) = (0, 0, 0, None);
        self.tricks = [false; TRICKS];
        (self.crash, self.go, self.stay, self.again) = (false, None, false, None);
        (self.now, self.began, self.ended) = (Moment::default(), None, None);
        self.log.clear();
        self.skip = None;
        self.playing = true;
        match from {
            From::Pattern(p) => (self.whole, self.pattern) = (false, p % PATTERNS as u8),
            From::Row(r) => {
                self.whole = true;
                self.row = r.min(self.song.head.row_count.max(1) - 1);
                self.pattern = self.song.row(self.row as usize).pattern;
                self.began = Some((self.row, self.mutes));
            }
        }
    }

    // ---- On stage ----

    /// Play the take that was kept with the song.
    pub fn perform(&mut self) {
        let Some(show) = self.song.show.clone() else { return };
        self.mutes = show.mutes;
        self.play(From::Row(show.row));
        self.again = Some((show, 0));
    }

    /// Is a take being played again?
    pub fn performing(&self) -> bool { self.again.is_some() }

    /// Done by hand. A take that was playing goes on from here with whoever did it.
    pub fn act(&mut self, act: Act) {
        self.again = None;
        self.apply(act);
    }

    fn apply(&mut self, act: Act) {
        if self.playing && self.began.is_some() && self.ended.is_none() {
            if self.log.len() < MOVES && self.now.step < u16::MAX {
                self.log.push(Move { at: self.now, act });
            } else {
                // Full: a take that leaves things out would be a lie. It ends here.
                self.ended = Some(self.now);
            }
        }
        match act {
            Act::Mutes(m) => self.mutes = m,
            Act::Trick(t) => {
                self.tricks[t as usize % TRICKS] ^= true;
                self.stutter = self.step & !1;
            }
            Act::Sweep(to) => self.sweep = to.clamp(-100, 100) as i32,
            Act::Go(r) => self.go = Some(r),
            Act::Stay(on) => self.stay = on,
            Act::Note { track, note, loud, chord } => self.by_hand(track as usize % TRACKS, note, loud, chord),
        }
    }

    /// Whatever the take did at this moment. True if it is over.
    fn follow(&mut self) -> bool {
        while let Some((show, i)) = &mut self.again {
            let Some(m) = show.moves.get(*i).filter(|m| m.at <= self.now) else {
                return self.now >= show.end;
            };
            let act = m.act;
            *i += 1;
            self.apply(act);
        }
        false
    }

    /// The part that comes at the next bar, if somebody chose one.
    pub fn going(&self) -> Option<u8> { self.go }

    pub fn staying(&self) -> bool { self.stay }

    /// Steps and moves of the take being made, or just made. None if nothing was done.
    pub fn taken(&self) -> Option<(u16, usize)> {
        self.began.filter(|_| !self.log.is_empty() && self.again.is_none())?;
        Some((self.ended.unwrap_or(self.now).step, self.log.len()))
    }

    /// The take just made, once.
    pub fn keep(&mut self) -> Option<Show> {
        self.taken()?;
        let (row, mutes) = self.began.take()?;
        Some(Show { row, mutes, end: self.ended.unwrap_or(self.now), moves: self.log.clone() })
    }

    /// Let everything ring out.
    pub fn stop(&mut self) {
        if self.playing && self.ended.is_none() {
            self.ended = Some(self.now);
        }
        if self.again.is_some() {
            // Nothing new was done.
            self.began = None;
        }
        (self.again, self.crash, self.go, self.stay) = (None, false, None, false);
        self.playing = false;
        self.rolls = [None; TRACKS];
        self.voices.iter_mut().for_each(Voice::stop);
        self.tricks = [false; TRICKS];
        self.sweep = 0;
        self.next = None;
    }

    /// Everything off within a few milliseconds.
    pub fn hush(&mut self) {
        self.stop();
        self.cut();
    }

    /// Hush, at once and altogether: the next sound begins from nothing.
    pub fn clear(&mut self) {
        self.hush();
        (self.last, self.tail, self.quiet, self.take) = (0, 0, u32::MAX / 2, None);
    }

    /// Samples until the song, or its take, has gone through once.
    pub fn length_of(&self, take: bool) -> usize {
        const BY: u64 = (BLOCK as u64) << 8;
        let bar: u64 = (0..STEPS as u8).map(|s| self.step_length(s) as u64).sum();
        let blocks = match self.song.show.as_ref().filter(|_| take) {
            None => (bar * self.song.bars() as u64).div_ceil(BY),
            Some(s) => {
                let (bars, steps) = (s.end.step as u64 / STEPS as u64, s.end.step % STEPS as u16);
                let into: u64 = (0..steps as u8).map(|s| self.step_length(s) as u64).sum();
                (bar * bars + into).div_ceil(BY) + s.end.into as u64
            }
        };
        blocks as usize * BLOCK
    }

    /// What the ear sets, apart from the song: the volume, and who is silent.
    pub(crate) fn ear(&self) -> (i32, u8) { (self.volume, self.mutes) }

    pub(crate) fn set_ear(&mut self, ear: (i32, u8)) { (self.volume, self.mutes) = ear; }

    pub fn playing(&self) -> bool { self.playing }

    /// What plays at this very moment. [`Self::look`] can be a few steps of the screen behind.
    pub fn pattern(&self) -> u8 { self.pattern }

    /// While a pattern goes round: change to this one at the end.
    pub fn queue(&mut self, pattern: u8) { self.next = Some(pattern % PATTERNS as u8); }

    pub fn queued(&self) -> Option<u8> { self.next }

    /// Play a note by hand.
    pub fn note(&mut self, track: usize, note: u8, loud: u8, chord: u8) { self.act(Act::Note { track: track as u8, note, loud, chord }); }

    fn by_hand(&mut self, track: usize, note: u8, loud: u8, chord: u8) {
        let step = Step { note, loud, chord, long: if track < DRUMS { 64 } else { 5 }, ..Step::EMPTY };
        let n = self.as_note(&step, 0);
        self.strike(track, &n);
    }

    /// The next time this step comes on this track, leave it out: it was just
    /// played by hand, a little early.
    pub fn skip(&mut self, track: u8, step: u8) { self.skip = Some((track, step)); }

    pub fn trick(&mut self, t: Trick) { self.act(Act::Trick(t as u8)); }

    pub fn tricks(&self) -> [bool; TRICKS] { self.tricks }

    /// 0 is silent, 100 as loud as it goes.
    pub fn set_volume(&mut self, knob: u8) { self.volume = loudness(knob) >> 1; }

    /// How loud each track was while it sounded, since it was last forgotten:
    /// 256 to the octave. None if there was less than half a second of it.
    pub fn loud_was(&self) -> [Option<i32>; TRACKS] {
        core::array::from_fn(|t| {
            let n = self.counted[t];
            (n > 250).then(|| log2(isqrt(self.power[t] / n as u64) as u32))
        })
    }

    pub fn forget_loud(&mut self) { (self.power, self.counted) = ([0; TRACKS], [0; TRACKS]); }

    /// Below 0 the mix gets duller, above it thinner. -100..=100.
    pub fn sweep(&mut self, to: i32) { self.act(Act::Sweep(to.clamp(-100, 100) as i8)); }

    pub fn sweeping(&self) -> i32 { self.sweep }

    /// Nothing to hear for about two seconds, and nothing to come.
    pub fn quiet(&self) -> bool { !self.playing && self.take.is_none() && self.ear.is_none() && self.quiet > 1000 }

    /// Somebody waits for the microphone.
    pub fn listening(&self) -> bool { self.ear.is_some() || self.take.as_ref().is_some_and(|t| t.from == tape::From::Microphone) }

    /// What the microphone hears, 8000 samples a second.
    pub fn hear(&mut self, samples: &[i16]) {
        self.take.iter_mut().filter(|t| t.from == tape::From::Microphone).for_each(|t| t.hear(samples));
        self.ear.iter_mut().for_each(|e| e.hear(samples));
    }

    /// Samples given out so far.
    pub fn clock(&self) -> u64 { self.clock }

    /// What is heard now, if the last `late` samples still wait to be played.
    pub fn look(&self, late: usize) -> Look {
        let back = (late / LOOK).min(LOOKS - 2);
        self.looks[(self.clock.saturating_sub(1) as usize / LOOK + LOOKS - back) % LOOKS]
    }

    /// The last 256 samples, for drawing.
    pub fn scope(&self) -> &[i8; 256] { &self.scope }

    /// Where in `scope` the oldest sample is.
    pub fn scope_at(&self) -> usize { (self.clock as usize - (self.clock as usize) % BLOCK) % 256 }

    /// Work out what one note of a sound looks like, without playing it.
    /// `out` gets the loudest and the lowest sample of each of its parts.
    pub fn outline(&mut self, patch: &Patch, note: u8, each: usize, out: &mut [(i16, i16)]) {
        let mut patch = *patch;
        patch.knobs[knob::LEVEL] = 100;
        let samples = out.len() * each;
        self.spare.silence();
        let n = Note { pitch: pitch(note), above: &[0], loud: 100, blocks: (samples * 5 / 8 / BLOCK) as u32, slide: false, held: [FREE; HELD] };
        self.spare.start(&n, &patch, 7);
        let tape = self.song.tape_of(&patch).cloned();
        let mut buf = [0; BLOCK];
        let mut have = BLOCK;
        for o in out {
            *o = (0, 0);
            for _ in 0..each {
                if have == BLOCK {
                    if !self.spare.block(&patch, tape.as_deref(), &self.tables, &mut buf) {
                        buf = [0; BLOCK];
                    }
                    have = 0;
                }
                let v = buf[have].clamp(-32767, 32767) as i16;
                *o = (o.0.max(v), o.1.min(v));
                have += 1;
            }
        }
    }

    /// Fill `out` with the next samples: 8000 a second, one channel.
    pub fn render(&mut self, out: &mut [i16]) {
        for x in out {
            if self.given == BLOCK {
                self.block();
                self.given = 0;
            }
            *x = self.ready[self.given];
            self.last = *x as i32;
            self.given += 1;
            self.clock += 1;
        }
    }

    fn echo_length(&self) -> usize {
        let h = &self.song.head;
        let mut n = 8000 * 15 * ECHOES[h.echo as usize % ECHOES.len()].0 as usize / h.tempo.max(1) as usize;
        while n >= ECHO {
            n /= 2;
        }
        n
    }

    /// How long a step is, times 256. Swing makes every second one start late.
    fn step_length(&self, step: u8) -> i32 {
        let even = 30_720_000 / self.song.head.tempo.max(1) as i32;
        let late = even / 300 * self.song.head.swing as i32;
        if step % 2 == 0 { even + late } else { even - late }
    }

    fn as_note(&self, s: &Step, shift: i32) -> Note {
        let even = 30_720_000 / self.song.head.tempo.max(1) as u32;
        let long = even as u64 * s.long as u64 / 2 / (256 * BLOCK as u64);
        Note {
            pitch: pitch((s.note as i32 + shift).clamp(LOW as i32, HIGH as i32) as u8),
            above: CHORDS_ABOVE[s.chord as usize % CHORDS_ABOVE.len()],
            loud: s.loud,
            blocks: (long as u32).max(3),
            slide: s.slide,
            held: s.held,
        }
    }

    fn strike(&mut self, track: usize, n: &Note) {
        self.quiet = 0;
        self.count += 1;
        self.voices[track].start(n, &self.song.head.patches[track], self.count);
        self.hits[track] = self.hits[track].wrapping_add(1);
        if track == 0 {
            self.duck = ONE;
        }
    }

    /// The next step begins.
    fn advance(&mut self) {
        let shown = if self.tricks[Trick::Stutter as usize] { self.stutter + (self.step & 1) } else { self.step };
        let row = if self.whole { self.song.row(self.row as usize) } else { Row::new(self.pattern) };
        let mut mutes = self.mutes | row.mutes;
        if self.tricks[Trick::Drop as usize] {
            mutes |= 0b1111;
        }
        for track in 0..TRACKS {
            let mut s = self.song.patterns[self.pattern as usize].tracks[track][shown as usize];
            if track < 3 && (self.crash || self.tricks[Trick::Fill as usize]) {
                s = self.rolling(track, s);
            }
            if !s.on() || mutes >> track & 1 == 1 {
                continue;
            }
            if self.skip == Some((track as u8, shown)) {
                self.skip = None;
                continue;
            }
            // A piece of a recording is a piece, not a pitch.
            let still = track < DRUMS || self.song.pieces(&self.song.head.patches[track]) > 1;
            let mut n = self.as_note(&s, if still { 0 } else { row.shift as i32 });
            if s.roll > 1 {
                let every = self.step_length(self.step) / s.roll as i32;
                n.blocks = (every / 256 / BLOCK as i32).max(3) as u32;
                // Each a bit quieter than the one before.
                let after = Note { loud: (n.loud as u16 * 9 / 10) as u8, slide: false, ..n };
                self.rolls[track] = Some(Roll { left: s.roll - 1, until: every, every, note: after });
            }
            self.strike(track, &n);
        }
        self.crash = false;
        self.length = self.step_length(self.step);
        self.until += self.length;
    }

    /// A step of a drum in a fill, or in the crash after it.
    fn rolling(&self, track: usize, s: Step) -> Step {
        let line = |p: usize| self.song.patterns[p].tracks[track].iter().find(|s| s.on());
        // The drum as the song tunes it.
        let like = line(self.pattern as usize).or_else(|| (0..PATTERNS).find_map(line)).copied().unwrap_or(Step::EMPTY);
        let hit = |loud: u8, roll: u8| {
            let mut s = like;
            (s.loud, s.roll, s.long) = (loud, roll, 4);
            s
        };
        if self.crash {
            return if track == 1 { s } else { hit(100, 1) };
        }
        let i = self.step;
        match track {
            0 if i % 4 == 0 => hit(90, 1),
            // Louder and louder, and twice as fast at the end.
            1 => hit(42 + i * 7 / 2, if i >= 12 { 2 } else { 1 }),
            2 if i % 4 == 2 => hit(60, 1),
            _ => Step::EMPTY,
        }
    }

    /// After the last step of a bar: what comes now?
    fn turn(&mut self) {
        self.step = 0;
        self.crash = self.tricks[Trick::Fill as usize];
        self.tricks = [false; TRICKS];
        if let Some(r) = self.go.take() {
            (self.whole, self.row, self.time) = (true, r.min(self.song.head.row_count.max(1) - 1), 0);
            self.pattern = self.song.row(self.row as usize).pattern;
            return;
        }
        if !self.whole {
            if let Some(p) = self.next.take() {
                self.pattern = p;
            }
            return;
        }
        self.time += 1;
        if self.time >= self.song.row(self.row as usize).times {
            self.time = 0;
            let (from, to) = self.song.head.scene(self.row as usize);
            self.row += 1;
            if self.stay && self.row as usize > to {
                self.row = from as u8;
            }
            if self.row >= self.song.head.row_count {
                self.row = 0;
            }
        }
        self.pattern = self.song.row(self.row as usize).pattern;
    }

    fn block(&mut self) {
        const BY: i32 = (BLOCK as i32) << 8;
        if self.playing && self.follow() {
            self.stop();
        }
        if self.playing {
            if self.until <= 0 {
                self.advance();
                // Where the last step of a bar ends the next one begins, at once.
            }
            for t in 0..TRACKS {
                let Some(r) = &mut self.rolls[t] else { continue };
                r.until -= BY;
                if r.until <= 0 {
                    r.until += r.every;
                    r.left -= 1;
                    let (n, done) = (r.note, r.left == 0);
                    if done {
                        self.rolls[t] = None;
                    }
                    self.strike(t, &n);
                }
            }
        }
        if self.clock as usize % LOOK < BLOCK {
            self.look_now();
        }

        // The kick pushes the others down for a moment.
        self.duck = ((self.duck as i64 * 31200) >> 15) as i32;
        let press = ONE - self.duck * self.song.head.duck as i32 / 110;
        let press = self.ducked + ((press - self.ducked) >> 1);
        let mut mix = [0i32; BLOCK];
        let mut under = [0i32; BLOCK];
        let mut send = [0i32; BLOCK];
        let mut hall = [0i32; BLOCK];
        let mut buf = [0i32; BLOCK];
        let mut any = false;
        let throw = self.tricks[Trick::Throw as usize];
        for (t, v) in self.voices.iter_mut().enumerate() {
            let patch = &self.song.head.patches[t];
            let tape = self.song.tape_of(patch).map(|t| &**t);
            if !v.block(patch, tape, &self.tables, &mut buf) {
                continue;
            }
            any = true;
            // Loud is how far it swings and, twice as much, how fast: ears are
            // better at high notes. A few samples of the block are enough.
            let (mut swing, mut speed) = (0, 0);
            for pair in buf.chunks_exact(4) {
                swing |= pair[0].abs();
                speed += (pair[1] - pair[0]).abs() + pair[0].abs() / 2;
            }
            self.peak[t] = self.peak[t].max(swing);
            if swing > 200 {
                self.power[t] += ((speed >> 2) as u64).pow(2);
                self.counted[t] += 1;
            }
            let k = if throw && t >= DRUMS { 80 } else { v.echo(patch) as i32 };
            let share = k * k * 3; // of 32768
            let to = if t < DRUMS { &mut mix } else { &mut under };
            to.iter_mut().zip(&buf).for_each(|(to, x)| *to += x);
            // Kick and bass hardly go into the room: it would only boom.
            if self.song.head.room > 0 {
                let less = [3, 0, 1, 0, 3, 0, 0, 0][t];
                hall.iter_mut().zip(&buf).for_each(|(to, x)| *to += x >> less);
            }
            if share > 0 {
                send.iter_mut().zip(&buf).for_each(|(to, x)| *to += (x * (share >> 5)) >> 10);
            }
        }

        // Echo. When its length changes it fades out, moves, and fades in.
        let want = self.echo_length();
        self.late = if self.late == 0 { want } else { self.late };
        let to = if want == self.late { ONE } else { 0 };
        let step = (to - self.echo).clamp(-ONE / 4, ONE / 4) / BLOCK as i32;
        let again = self.song.head.again as i32 * 290; // 0.885 at most
        for i in 0..BLOCK {
            self.echo += step;
            let back = self.line[(self.at + ECHO - self.late) % ECHO] as i32;
            // Each time round a little duller, and without the deepest part.
            self.dull += (((back << 8) - self.dull) * 5) >> 3;
            self.slow += (self.dull - self.slow) >> 6;
            let clean = (self.dull - self.slow) >> 8;
            let write = send[i] + part(clean, again);
            self.line[self.at] = write.clamp(-32767, 32767) as i16;
            self.at = (self.at + 1) % ECHO;
            under[i] += part(clean, self.echo);
            hall[i] += part(clean, self.echo) >> 1;
        }
        if (to - self.echo).abs() < 64 {
            self.echo = to;
        }
        if self.echo == 0 {
            self.late = want;
        }

        self.hall.block(self.song.head.room, &hall, &mut under);

        // Together, through the sweep, and never past the edge.
        let by = (press - self.ducked) / BLOCK as i32;
        if self.swept == 0 && self.sweep != 0 {
            self.thin = self.sweep > 0;
        }
        let target = if self.sweep == 0 || (self.sweep > 0) != self.thin { 0 } else { ONE };
        let sweeping = target != 0 || self.swept != 0;
        let wet = (target - self.swept).clamp(-ONE / 16, ONE / 16);
        let f = Bend::new(cutoff(if self.thin { self.sweep.max(0) * 7 / 10 } else { 100 + self.sweep.min(0) * 3 / 4 } as u8), 35);
        // 9 dB up or down at the ends, 12 for the push.
        let h = &self.song.head;
        let turn = |k: u8, far: i32| exp2((k as i32 - 50) * far) >> 1;
        let (low, high) = (turn(h.low, 1966) - ONE, turn(h.high, 1966) - ONE);
        let push = (turn(h.push, 2621) * 13) >> 6; // of 8192
        let mut now = [0; BLOCK];
        let mut most = 1;
        for i in 0..BLOCK {
            self.ducked += by;
            let mut x = mix[i] + part(under[i], self.ducked);
            if sweeping {
                let (low, _, high) = self.master.run(x, &f);
                let y = if self.thin { high } else { low };
                x += part(y - x, self.swept);
            }
            // Nothing below 20 Hz: it is only heat in the speaker.
            self.dc.1 += (x << 8) - self.dc.0 - (self.dc.1 >> 6);
            self.dc.0 = x << 8;
            x = self.dc.1 >> 8;
            if low != 0 || high != 0 {
                self.low += ((x << 8) - self.low) >> 3;
                self.high += ((x << 8) - self.high) >> 1;
                x += part(self.low >> 8, low) + part(x - (self.high >> 8), high);
            }
            now[i] = x;
        }
        self.reel.block(h.tape, any, &mut now);
        for x in &mut now {
            *x = ((*x as i64 * push as i64) >> 13) as i32;
            most = most.max(x.abs());
        }
        // The limiter only ever turns the whole down, in a straight line across a
        // block, and early enough. Then it lets go slowly. Nothing is bent.
        let room = if most > EDGE { ((EDGE as i64 * ONE as i64) / most as i64) as i32 } else { ONE };
        let gain = (self.gain + ((ONE - self.gain) >> 7) + 1).min(self.room).min(room);
        let mut loudest = 0;
        let mut dry = [0i16; BLOCK];
        for (i, dry) in dry.iter_mut().enumerate() {
            let g = self.gain + (gain - self.gain) * (i as i32 + 1) / BLOCK as i32;
            let y = part(self.ahead[i], g).clamp(-EDGE, EDGE);
            self.scope[(self.clock as usize + i) % 256] = (y >> 8) as i8;
            loudest |= y.unsigned_abs();
            *dry = y as i16;
            let v = self.was + (self.volume - self.was) * (i as i32 + 1) / BLOCK as i32;
            self.ready[i] = (part(y, v) + self.tail).clamp(-32000, 32000) as i16;
            self.tail -= self.tail / 32 + self.tail.signum();
        }
        if let Some(t) = self.take.as_mut().filter(|t| t.from == tape::From::Studio) {
            t.hear(&dry);
        }
        (self.gain, self.room, self.ahead, self.was) = (gain, room, now, self.volume);
        self.held_back = self.held_back.min(gain);
        self.swept += wet;
        self.quiet = if any || loudest > 8 || most > 8 { 0 } else { self.quiet.saturating_add(1) };

        if self.playing {
            self.until -= BY;
            self.now.into = self.now.into.saturating_add(1);
            if self.until <= 0 {
                self.now = Moment { step: self.now.step.saturating_add(1), into: 0 };
                self.step += 1;
                if self.step as usize == STEPS {
                    self.turn();
                }
            }
        }
    }

    fn look_now(&mut self) {
        let part = 255 - (self.until.max(0) as i64 * 255 / self.length.max(1) as i64).min(255) as u8;
        self.looks[self.clock as usize / LOOK % LOOKS] = Look {
            playing: self.playing,
            song: self.whole,
            pattern: self.pattern,
            step: self.step,
            part,
            row: self.row,
            time: self.time,
            levels: core::array::from_fn(|t| meter(core::mem::take(&mut self.peak[t]))),
            squeeze: meter(ONE) - meter(core::mem::replace(&mut self.held_back, ONE)),
            hits: self.hits,
            places: core::array::from_fn(|t| match self.song.head.patches[t].machine {
                Machine::Tape(_) => self.voices[t].place().min(u16::MAX as usize) as u16,
                _ => u16::MAX,
            }),
        };
    }
}

/// `b` / 32768 of `a`.
#[inline(always)]
fn part(a: i32, b: i32) -> i32 { ((a as i64 * b as i64) >> 15) as i32 }

/// The limiter lets nothing past this.
const EDGE: i32 = 31000;

/// Steps of a meter for each doubling.
pub const METER: i32 = 32;

/// A loudness as ears take it: 65536 is 255, and 48 dB below that is 0.
pub fn meter(x: i32) -> u8 { ((log2(x.max(1) as u32) - 8 * 256) * METER / 256).clamp(0, 255) as u8 }
