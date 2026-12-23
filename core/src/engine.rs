//! Plays a song: keeps the time, starts the voices, mixes them.
//!
//! [`Engine::render`] is the only way sound comes out, on the device, in the web
//! page and in the tests. It never asks for memory. How many samples are asked
//! for at once makes no difference to what they are.

use crate::math::*;
use crate::song::*;
use crate::voice::*;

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
    /// How loud each track is, 0..=255.
    pub levels: [u8; TRACKS],
    /// Goes up by one each time a track starts a note.
    pub hits: [u8; TRACKS],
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
    tricks: [bool; 3],
    stutter: u8,
    sweep: i32,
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
    dc: (i32, i32),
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
            tricks: [false; 3],
            stutter: 0,
            sweep: 0,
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
            dc: (0, 0),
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

    /// Start from the top, always exactly the same way.
    pub fn play(&mut self, from: From) {
        self.voices.iter_mut().for_each(Voice::silence);
        self.line.fill(0);
        self.rolls = [None; TRACKS];
        (self.at, self.echo, self.dull, self.slow, self.late) = (0, 0, 0, 0, self.echo_length());
        (self.master, self.swept, self.dc) = (Filter::default(), 0, (0, 0));
        (self.duck, self.ducked, self.count, self.sweep) = (0, ONE, 0, 0);
        (self.step, self.until, self.time, self.next) = (0, 0, 0, None);
        self.tricks = [false; 3];
        self.skip = None;
        // What sounded until now fades from where it was.
        self.tail = if self.quiet() { 0 } else { self.last };
        self.given = BLOCK;
        self.playing = true;
        match from {
            From::Pattern(p) => (self.whole, self.pattern) = (false, p % PATTERNS as u8),
            From::Row(r) => {
                self.whole = true;
                self.row = r.min(self.song.head.row_count.max(1) - 1);
                self.pattern = self.song.row(self.row as usize).pattern;
            }
        }
    }

    /// Let everything ring out.
    pub fn stop(&mut self) {
        self.playing = false;
        self.rolls = [None; TRACKS];
        self.voices.iter_mut().for_each(Voice::stop);
        self.tricks = [false; 3];
        self.sweep = 0;
        self.next = None;
    }

    /// Everything off within a few milliseconds.
    pub fn hush(&mut self) {
        self.stop();
        self.line.fill(0);
    }

    pub fn playing(&self) -> bool { self.playing }

    /// While a pattern goes round: change to this one at the end.
    pub fn queue(&mut self, pattern: u8) { self.next = Some(pattern % PATTERNS as u8); }

    pub fn queued(&self) -> Option<u8> { self.next }

    /// Play a note by hand.
    pub fn note(&mut self, track: usize, note: u8, loud: u8, chord: u8) {
        let step = Step { note, loud, chord, long: if track < DRUMS { 64 } else { 5 }, ..Step::EMPTY };
        let n = self.as_note(&step, 0);
        self.strike(track, &n);
    }

    /// The next time this step comes on this track, leave it out: it was just
    /// played by hand, a little early.
    pub fn skip(&mut self, track: u8, step: u8) { self.skip = Some((track, step)); }

    pub fn trick(&mut self, t: Trick) {
        self.tricks[t as usize] ^= true;
        self.stutter = self.step & !1;
    }

    pub fn tricks(&self) -> [bool; 3] { self.tricks }

    /// Below 0 the mix gets duller, above it thinner. -100..=100.
    pub fn sweep(&mut self, to: i32) { self.sweep = to.clamp(-100, 100); }

    pub fn sweeping(&self) -> i32 { self.sweep }

    /// Nothing to hear for about two seconds, and nothing to come.
    pub fn quiet(&self) -> bool { !self.playing && self.quiet > 1000 }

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
        let mut buf = [0; BLOCK];
        let mut have = BLOCK;
        for o in out {
            *o = (0, 0);
            for _ in 0..each {
                if have == BLOCK {
                    if !self.spare.block(&patch, &self.tables, &mut buf) {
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
            let s = self.song.patterns[self.pattern as usize].tracks[track][shown as usize];
            if !s.on() || mutes >> track & 1 == 1 {
                continue;
            }
            if self.skip == Some((track as u8, shown)) {
                self.skip = None;
                continue;
            }
            let mut n = self.as_note(&s, if track < DRUMS { 0 } else { row.shift as i32 });
            if s.roll > 1 {
                let every = self.step_length(self.step) / s.roll as i32;
                n.blocks = (every / 256 / BLOCK as i32).max(3) as u32;
                // Each a bit quieter than the one before.
                let after = Note { loud: (n.loud as u16 * 9 / 10) as u8, slide: false, ..n };
                self.rolls[track] = Some(Roll { left: s.roll - 1, until: every, every, note: after });
            }
            self.strike(track, &n);
        }
        self.length = self.step_length(self.step);
        self.until += self.length;
    }

    /// After the last step of a bar: what comes now?
    fn turn(&mut self) {
        self.step = 0;
        self.tricks = [false; 3];
        if !self.whole {
            if let Some(p) = self.next.take() {
                self.pattern = p;
            }
            return;
        }
        self.time += 1;
        if self.time >= self.song.row(self.row as usize).times {
            self.time = 0;
            self.row += 1;
            if self.row >= self.song.head.row_count {
                self.row = 0;
            }
        }
        self.pattern = self.song.row(self.row as usize).pattern;
    }

    fn block(&mut self) {
        const BY: i32 = (BLOCK as i32) << 8;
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
        let mut buf = [0i32; BLOCK];
        let mut any = false;
        let throw = self.tricks[Trick::Throw as usize];
        for (t, v) in self.voices.iter_mut().enumerate() {
            let patch = &self.song.head.patches[t];
            if !v.block(patch, &self.tables, &mut buf) {
                continue;
            }
            any = true;
            let k = if throw && t >= DRUMS { 80 } else { v.echo(patch) as i32 };
            let share = k * k * 3; // of 32768
            let to = if t < DRUMS { &mut mix } else { &mut under };
            to.iter_mut().zip(&buf).for_each(|(to, x)| *to += x);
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
        }
        if (to - self.echo).abs() < 64 {
            self.echo = to;
        }
        if self.echo == 0 {
            self.late = want;
        }

        // Together, through the sweep, and never past the edge.
        let by = (press - self.ducked) / BLOCK as i32;
        let target = if self.sweep == 0 { 0 } else { ONE };
        let sweeping = target != 0 || self.swept != 0;
        let wet = (target - self.swept).clamp(-ONE / 16, ONE / 16);
        let f = Bend::new(cutoff(if self.sweep > 0 { (self.sweep * 7 / 10) as u8 } else { (100 + self.sweep * 3 / 4) as u8 }), 35);
        let mut loudest = 0;
        for i in 0..BLOCK {
            self.ducked += by;
            let mut x = part(mix[i] + part(under[i], self.ducked), 26_000);
            if sweeping {
                let (low, _, high) = self.master.run(x, &f);
                let y = if self.sweep > 0 { high } else { low };
                x += part(y - x, self.swept);
            }
            // Nothing below 20 Hz: it is only heat in the speaker.
            self.dc.1 += (x << 8) - self.dc.0 - (self.dc.1 >> 6);
            self.dc.0 = x << 8;
            let y = limit((self.dc.1 >> 8) + self.tail);
            self.tail -= self.tail / 32 + self.tail.signum();
            loudest |= y.unsigned_abs();
            self.ready[i] = y as i16;
            self.scope[(self.clock as usize + i) % 256] = (y >> 8) as i8;
        }
        self.swept += wet;
        self.quiet = if any || loudest > 8 { 0 } else { self.quiet.saturating_add(1) };

        if self.playing {
            self.until -= BY;
            if self.until <= 0 {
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
            levels: core::array::from_fn(|t| self.voices[t].level()),
            hits: self.hits,
        };
    }
}

/// `b` / 32768 of `a`.
#[inline(always)]
fn part(a: i32, b: i32) -> i32 { ((a as i64 * b as i64) >> 15) as i32 }

/// Straight up to three quarters, then rounder and rounder: never beyond 32000.
fn limit(x: i32) -> i32 {
    const KNEE: i32 = 24000;
    const ROOM: i32 = 8000;
    let a = x.abs();
    if a <= KNEE {
        return x;
    }
    let over = (a - KNEE).min(1 << 17);
    let y = KNEE + ROOM * over / (over + ROOM);
    if x < 0 { -y } else { y }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_is_smooth_and_holds() {
        let mut last = limit(-400_000);
        for x in -400_000..400_000 {
            let y = limit(x);
            assert!((0..=1).contains(&(y - last)), "{x}");
            assert!(y.abs() < 32000);
            last = y;
        }
    }
}
