//! One track's sound. Works in blocks of 16 samples: envelopes and knobs are
//! looked at once a block and drawn as straight lines within it.

use alloc::vec::Vec;

use crate::math::*;
use crate::song::{knob, piece, pieces, way, Machine, Patch, Way, FREE, HELD, KNOBS};
use crate::tape::Tape;

/// Samples in a block: 2 ms.
pub const BLOCK: usize = 16;
pub type Buf = [i32; BLOCK];

/// Longest string: the lowest note there is, 32.7 Hz.
const STRING: usize = 256;
/// Notes a chord can have.
pub const NOTES: usize = 4;

/// Speeds of the bending wave against the bent one, in 256ths.
pub const RATIOS: [(i32, &str); 14] = [
    (128, "1/2"),
    (256, "1"),
    (384, "1 1/2"),
    (512, "2"),
    (640, "2 1/2"),
    (768, "3"),
    (896, "3 1/2"),
    (1024, "4"),
    (1280, "5"),
    (1536, "6"),
    (1792, "7"),
    (362, "1.41"),
    (707, "2.76"),
    (1383, "5.40"),
];

pub fn ratio(knob: u8) -> (i32, &'static str) { RATIOS[knob.min(100) as usize * (RATIOS.len() - 1) / 100] }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Low,
    Band,
    High,
}

/// The filter knob has three places.
pub fn kind(knob: u8) -> Kind {
    match knob {
        0..=33 => Kind::Low,
        34..=66 => Kind::Band,
        _ => Kind::High,
    }
}

/// How many claps the Noise machine makes.
pub fn claps(knob: u8) -> u8 { 1 + knob / 26 }

/// Pitch the filter is set to, in 256ths of a semitone: 58 Hz to 3730 Hz.
pub fn cutoff(knob: u8) -> i32 { (34 << 8) + knob as i32 * 72 * SEMITONE / 100 }

/// Phase steps of the wobble: 0.1 to 14 turns a second.
pub fn wobble_step(knob: u8) -> u32 { ((53_687u64 * exp2(knob as i32 * 4680) as u64) >> 16) as u32 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Attack,
    Hold,
    Release,
    Off,
}

/// Two integrators in the shape that keeps still while its knobs move.
#[derive(Clone, Copy, Default)]
pub struct Filter {
    a: i32,
    b: i32,
}

#[derive(Clone, Copy)]
pub struct Bend {
    /// Times 2^31, see [`high`].
    a1: i32,
    a2: i32,
    a3: i32,
    /// 2 is none, close to 0 rings. Times 2^14.
    damp: i32,
}

impl Bend {
    /// `pitch` as [`cutoff`], `peak` 0..=100.
    pub fn new(pitch: i32, peak: u8) -> Self {
        let half = step_of(pitch.clamp(24 * SEMITONE, 106 * SEMITONE)) / 2;
        let (s, c) = (sin30(half) as i64, sin30(half + (1 << 30)) as i64);
        let damp = 32768 - peak.min(100) as i32 * 305;
        // With g = s/c everything has the same divisor, 1 + s·c·damp.
        let sc = (s * c) >> 30;
        let over = (1i64 << 30) + ((sc * damp as i64) >> 14);
        let r = (u32::MAX / (over >> 14) as u32) as i64; // times 2^16
        let twice = |v: i64| ((v * r) >> 16 << 1).min(i32::MAX as i64) as i32;
        Bend { a1: twice((c * c) >> 30), a2: twice(sc), a3: twice((s * s) >> 30), damp }
    }
}

/// `x` times `part`, which is times 2^31. One instruction and a shift on the
/// device; `x` has room to spare.
#[inline(always)]
fn high(x: i32, part: i32) -> i32 { (((x << 1) as i64 * part as i64) >> 32) as i32 }

impl Filter {
    /// The low part alone, which costs less.
    #[inline(always)]
    fn low(&mut self, x: i32, k: &Bend) -> i32 {
        let v3 = (x << 4) - self.b;
        let v1 = high(self.a, k.a1) + high(v3, k.a2);
        let v2 = self.b + high(self.a, k.a2) + high(v3, k.a3);
        self.a = 2 * v1 - self.a;
        self.b = 2 * v2 - self.b;
        v2 >> 4
    }

    /// Low, band and high parts of one sample.
    #[inline(always)]
    pub fn run(&mut self, x: i32, k: &Bend) -> (i32, i32, i32) {
        let x = x << 4;
        let v3 = x - self.b;
        let v1 = high(self.a, k.a1) + high(v3, k.a2);
        let v2 = self.b + high(self.a, k.a2) + high(v3, k.a3);
        self.a = 2 * v1 - self.a;
        self.b = 2 * v2 - self.b;
        let band = mul30(v1, k.damp << 15) * 2;
        (v2 >> 4, band >> 4, (x - band - v2) >> 4)
    }
}

/// What follows from the knobs alone, worked out again only when one is turned.
#[derive(Clone, Copy, Default)]
struct Set {
    knobs: [u8; KNOBS],
    /// How much the attack adds in a block, and what decay, release and bending keep.
    attack: i32,
    decay: i32,
    release: i32,
    own: i32,
    level: i32,
    wobble: u32,
}

impl Set {
    fn new(machine: Machine, knobs: [u8; KNOBS]) -> Self {
        let k = &knobs;
        Set {
            // A drum may hit within a block. A tuned note that did would click.
            attack: ((1 << 30) / blocks(k[knob::ATTACK]).max(if machine.struck() || matches!(machine, Machine::Tape(_)) { 256 } else { 384 })) << 8,
            decay: fade(blocks(k[knob::DECAY])),
            release: fade(blocks(k[knob::RELEASE]).max(800)),
            // The bending envelope has a knob of its own.
            own: fade(match machine {
                Machine::Drum => blocks(part(k[2], 55)),
                // How long the mouth takes, how long an organ pings, how fast a skin gives way.
                Machine::Sing => blocks(50),
                Machine::Organ => blocks(58),
                Machine::Skin => blocks(34),
                Machine::Fm if k[2] > 0 => blocks(100 - part(k[2], 65)),
                _ => 1 << 24,
            }),
            level: loudness(k[knob::LEVEL]),
            wobble: wobble_step(k[knob::SPEED]) << 4,
            knobs,
        }
    }
}

/// How a string loops, worked out again only when it changes.
#[derive(Clone, Copy, Default)]
struct Loop {
    /// Pitch, brightness and ring it was made for.
    made_for: (u32, u8, i32),
    whole: usize,
    pass: i32,
    keep: i32,
    soft: i32,
}

impl Loop {
    fn new(step: u32, bright: u8, ring: i32) -> Self {
        let (whole, pass, period) = length(step);
        // What is left after one turn, if the note halves in `ring` / 256 blocks.
        let half = ring as i64 * BLOCK as i64 / 256;
        let keep = exp2(-(period as i64 * 256 / half.max(1)).min(1 << 20) as i32) << 14;
        // Duller strings lose their high overtones in the loop. Never so much
        // that the lowest one goes more than twice as fast as asked.
        let c = sin30(step.wrapping_add(1 << 30)) as i64;
        let lost = ((1i64 << 30) - keep as i64) * 256 / (((1i64 << 30) - c) >> 8).max(1);
        let soft = ((100 - bright as i64) * 65).min(lost >> 3).clamp(0, 8192) as i32; // times 2^14 for the pair
        Loop { made_for: (step, bright, ring), whole, pass, keep, soft }
    }
}

/// What one note of a chord needs to remember.
#[derive(Clone, Copy, Default)]
struct Osc {
    a: u32,
    b: u32,
    c: u32,
    /// The bending wave's last value, or the string's all-pass.
    last: i32,
    /// The string's last two samples.
    past: [i32; 2],
    at: usize,
    turn: Loop,
}

/// A note as asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    /// In 256ths of a semitone.
    pub pitch: i32,
    pub above: &'static [u8],
    /// 0..=100
    pub loud: u8,
    /// Blocks until it is let go.
    pub blocks: u32,
    pub slide: bool,
    pub held: [(u8, u8); HELD],
}

pub struct Voice {
    stage: Stage,
    /// Loudness envelope and the one that bends, times 2^30.
    env: i32,
    bend: i32,
    set: Set,
    left: u32,
    pitch: i32,
    target: i32,
    above: &'static [u8],
    loud: i32,
    stopped: bool,
    /// What makes the sound, and whether it or a knob changed under the note just now.
    machine: Machine,
    turned: bool,
    held: [(u8, u8); HELD],
    lfo: u32,
    /// The recording hasn't been found its place yet.
    fresh: bool,
    osc: [Osc; NOTES],
    filter: Filter,
    /// Throat and nose of a voice, or the wood of a guitar.
    mouth: [Filter; 3],
    noise: Noise,
    claps: u8,
    until_clap: i32,
    /// Loudness at the end of the last block, times 2^16.
    gain: i32,
    /// Depth of the bending at the end of the last block.
    depth: i32,
    /// The last sample, and what is left of the sound that was cut off.
    out: i32,
    rest: i32,
    /// A loop of samples for each note a string machine can play.
    strings: Vec<i32>,
}

impl Voice {
    pub fn new(notes: usize) -> Self {
        Voice {
            stage: Stage::Off,
            env: 0,
            bend: 0,
            set: Set::default(),
            left: 0,
            pitch: 0,
            target: 0,
            above: &[0],
            loud: 0,
            stopped: false,
            machine: Machine::Drum,
            turned: false,
            held: [FREE; HELD],
            lfo: 0,
            fresh: true,
            osc: [Osc::default(); NOTES],
            filter: Filter::default(),
            mouth: [Filter::default(); 3],
            noise: Noise::new(1),
            claps: 0,
            until_clap: 0,
            gain: 0,
            depth: 0,
            out: 0,
            rest: 0,
            strings: alloc::vec![0; STRING * notes],
        }
    }

    pub fn on(&self) -> bool { self.stage != Stage::Off || self.rest != 0 }

    /// The echo knob as it is for the note that sounds.
    pub fn echo(&self, patch: &Patch) -> u8 {
        self.held.iter().find(|h| h.0 as usize == knob::ECHO).map_or(patch.knobs[knob::ECHO], |h| h.1)
    }

    pub fn silence(&mut self) {
        let strings = core::mem::take(&mut self.strings);
        *self = Voice { strings, ..Voice::new(0) };
    }

    /// Let go, and be gone within a few seconds whatever the knob says.
    pub fn stop(&mut self) {
        self.release();
        self.stopped = true;
    }

    /// Let go of the note.
    pub fn release(&mut self) {
        if self.stage != Stage::Off {
            self.stage = Stage::Release;
        }
    }

    pub fn start(&mut self, n: &Note, patch: &Patch, seed: u32) {
        let slide = n.slide && self.stage != Stage::Off && !patch.machine.struck();
        self.stopped = false;
        self.target = n.pitch;
        self.left = n.blocks.max(1);
        self.loud = loudness_of(n.loud);
        self.held = n.held;
        self.above = &n.above[..n.above.len().min(NOTES).min((self.strings.len() / STRING).max(1))];
        if slide {
            self.stage = Stage::Hold;
            return;
        }
        // Whatever still sounds fades from where it is, so there is no step.
        self.rest += self.out;
        self.out = 0;
        self.pitch = n.pitch;
        self.stage = Stage::Attack;
        (self.env, self.bend, self.gain, self.depth) = (0, 1 << 30, 0, 0);
        self.lfo = 0;
        self.fresh = true;
        self.filter = Filter::default();
        self.mouth = [Filter::default(); 3];
        self.noise = Noise::new(seed);
        self.set = Set::default();
        let k = patch.with(&n.held);
        self.claps = if patch.machine == Machine::Noise { claps(k[2]) - 1 } else { 0 };
        self.until_clap = apart(k[3]);
        for (i, o) in self.osc.iter_mut().enumerate() {
            // Apart from each other, so that a chord doesn't start as one big peak.
            let from = (i as u32).wrapping_mul(0x5a00_0000);
            *o = Osc { a: from, b: from.wrapping_add(if i == 0 { 0 } else { 0x3000_0000 }), c: from, ..Osc::default() };
        }
        if patch.machine == Machine::String {
            self.osc.iter_mut().for_each(|o| o.c = 0);
            self.pluck(&k, k[2]);
        }
        if patch.machine == Machine::Guitar {
            self.pluck(&k, 34);
            // The hand goes down, and up the next time.
            let n = self.above.len();
            for i in 0..n {
                let turn = if seed % 2 == 0 { i } else { n - 1 - i };
                self.osc[i].c = turn as u32 * k[3] as u32 / 5;
            }
        }
    }

    /// Pull the strings aside and let go.
    fn pluck(&mut self, k: &[u8; KNOBS], from_end: u8) {
        for i in 0..self.above.len() {
            let line = &mut self.strings[i * STRING..(i + 1) * STRING];
            line.fill(0);
            let len = length(string_step(self.pitch + self.above[i] as i32 * SEMITONE)).0 + 2;
            let soft = 4096 - (100 - k[0] as i32) * 38; // part of 4096 that is new
            let (mut low, mut total) = (0, 0);
            for (j, x) in line[..len].iter_mut().enumerate() {
                // The slope of a string pulled aside gives every note the same body,
                // the noise makes it a finger and not a machine.
                let slope = 24000 - 48000 * j as i32 / len as i32;
                low += ((slope + self.noise.sample() / 2 - low) * soft) >> 12;
                *x = low;
                total += low;
            }
            // Plucked away from the end: a comb takes some overtones out.
            let gap = (len * from_end as usize / 200).max(1);
            if from_end > 0 {
                for j in (gap..len).rev() {
                    let d = line[j - gap];
                    total -= line[j];
                    line[j] = (line[j] - d) * 3 / 4;
                    total += line[j];
                }
            }
            // No standing push to one side, and always the same strength.
            let mean = total / len as i32;
            let mut power = 0u64;
            for x in &mut line[..len] {
                *x -= mean;
                power += (*x as i64 * *x as i64) as u64;
            }
            let rms = isqrt(power / len as u64).max(1) as i32;
            // Seven more bits, so that a quiet string doesn't get stuck.
            let up = (9500 << 15) / rms;
            for x in &mut line[..len] {
                *x = ((*x as i64 * up as i64) >> 8) as i32;
            }
            self.osc[i].at = len;
        }
    }

    /// The next 16 samples, added to nothing: `out` is overwritten.
    /// Returns false, and leaves `out` alone, if there is nothing to hear.
    /// `tape` is the recording the patch asks for.
    pub fn block(&mut self, patch: &Patch, tape: Option<&Tape>, t: &Tables, out: &mut Buf) -> bool {
        if !self.on() {
            return false;
        }
        out.fill(0);
        if self.stage != Stage::Off {
            let k = patch.with(&self.held);
            let before = self.out;
            self.turned = false;
            self.sound(patch.machine, &k, tape, t, out);
            // A big turn may leave a step. It fades, like a sound that was cut off.
            let step = before - out[0];
            if self.turned && step.abs() > 300 + 2 * (out[1] - out[0]).abs() {
                self.rest += step;
            }
        }
        if self.rest != 0 {
            for x in out.iter_mut() {
                *x += self.rest;
                self.rest -= (self.rest >> 6) + (self.rest > 0) as i32;
            }
            if self.rest.abs() <= 1 {
                self.rest = 0;
            }
        }
        true
    }

    fn sound(&mut self, machine: Machine, k: &[u8; KNOBS], tape: Option<&Tape>, t: &Tables, out: &mut Buf) {
        let mut k = *k;
        if self.stopped {
            k[knob::RELEASE] = k[knob::RELEASE].min(68);
        }
        if self.set.knobs != k || self.set.attack == 0 || self.machine != machine {
            self.turned = self.set.attack != 0;
            self.machine = machine;
            self.set = Set::new(machine, k);
        }
        let set = self.set;
        let k = &k;
        // Envelopes.
        let drum = machine.struck();
        // A recording that is played to its end doesn't care how long the note is.
        let to_end = matches!(machine, Machine::Tape(_)) && matches!(way(k[3]), Way::Once | Way::Back);
        if self.left > 0 {
            self.left -= 1;
            if self.left == 0 && !drum && !to_end {
                self.stage = Stage::Release;
            }
        }
        let one = 1 << 30;
        match self.stage {
            Stage::Attack => {
                self.env = self.env.saturating_add(set.attack).min(one);
                if self.claps > 0 {
                    // Each clap starts loud and falls fast; the last one is the long one.
                    self.until_clap -= 256;
                    if self.until_clap <= 0 {
                        self.claps -= 1;
                        self.until_clap += apart(k[3]);
                    } else {
                        self.env = mul30(self.env, one / 4 * 3);
                    }
                } else if self.env >= one {
                    self.stage = Stage::Hold;
                }
            }
            Stage::Hold => {
                let floor = if drum { 0 } else { k[knob::SUSTAIN] as i32 * (one / 100) };
                self.env = floor + mul30(self.env - floor, set.decay);
            }
            Stage::Release => self.env = mul30(self.env, set.release),
            Stage::Off => {}
        }
        let bend = self.bend;
        self.bend = mul30(self.bend, set.own);

        // Pitch.
        self.pitch += (self.target - self.pitch) >> 3;
        if (self.target - self.pitch).abs() < 8 {
            self.pitch = self.target;
        }
        let wave = t.sin(self.lfo) >> 2; // 2^13 at most
        self.lfo = self.lfo.wrapping_add(set.wobble);
        // Below the middle the wobble moves the filter, above it the pitch.
        let far = k[knob::WOBBLE] as i32 - 50;
        let vibrato = if far > 0 { (wave * far) >> 11 } else { 0 };
        let mut lift = if far < 0 { (wave * -far * 24) >> 10 } else { 0 };
        let pitch = self.pitch + vibrato;

        // Sound. Everything comes out at about the same strength.
        let mut over = false;
        match machine {
            Machine::Drum => self.drum(k, t, bend, out),
            Machine::Noise => self.metal(k, t, out),
            Machine::Wave => self.wave(k, t, pitch, out),
            Machine::Fm => self.fm(k, t, pitch, bend, out),
            Machine::String => self.string(k, k[3], out),
            Machine::Skin => self.skin(k, t, bend, out),
            Machine::Organ => self.organ(k, t, pitch, bend, out),
            Machine::Sing => self.sing(k, t, pitch, bend, out),
            Machine::Guitar => {
                self.string(k, 0, out);
                self.wood(k[2], out);
            }
            Machine::Tape(_) => over = tape.is_none_or(|tape| self.tape(k, tape, pitch, out)),
        }

        // Filter.
        let sweep = k[knob::SWEEP] as i32 - 50;
        lift += (((self.env >> 15) * sweep) >> 7) * 6 / 5; // five octaves at the ends
        let kind = kind(k[knob::KIND]);
        let mut less = 256;
        if !(kind == Kind::Low && k[knob::CUT] == 100 && far >= 0 && sweep >= 0) {
            let f = Bend::new(cutoff(k[knob::CUT]) + lift, k[knob::PEAK]);
            // A peak adds loudness: take some back.
            less = 32768 / (128 + k[knob::PEAK] as i32);
            match kind {
                Kind::Low => out.iter_mut().for_each(|x| *x = self.filter.low(*x, &f)),
                Kind::Band => out.iter_mut().for_each(|x| *x = self.filter.run(*x, &f).1 * 2),
                Kind::High => out.iter_mut().for_each(|x| *x = self.filter.run(*x, &f).2),
            }
        } else {
            // Ready to go on from here, should somebody turn it down now.
            self.filter = Filter { a: 0, b: out[BLOCK - 1] << 4 };
        }

        // Loudness, a straight line across the block.
        let gain = (((self.env >> 15) as i64 * self.loud as i64) >> 15) as i32;
        let gain = (((gain as i64 * set.level as i64) >> 15) as i32 * less) >> 8;
        let by = (gain - self.gain) / BLOCK as i32;
        let mut g = self.gain;
        for x in out.iter_mut() {
            g += by;
            *x = ((*x as i64 * g as i64) >> 16) as i32;
        }
        self.gain = gain;
        self.out = out[BLOCK - 1];
        let done = match self.stage {
            Stage::Release => self.env < one >> 13,
            Stage::Hold => self.env < one >> 13 && (drum || k[knob::SUSTAIN] == 0),
            _ => false,
        };
        if done || over {
            self.stage = Stage::Off;
            self.rest += self.out;
            self.out = 0;
        }
    }

    fn drum(&mut self, k: &[u8; KNOBS], t: &Tables, bend: i32, out: &mut Buf) {
        let base = (24 << 8) + k[0] as i32 * 48 * SEMITONE / 100 + self.pitch - 60 * SEMITONE;
        let to = |b: i32| step_of((base + (((b >> 15) * k[1] as i32) >> 9) * 48 / 25).min(106 * SEMITONE));
        let (from, end) = (to(bend), to(self.bend));
        let by = (end as i32 - from as i32) / BLOCK as i32;
        let hiss = k[3] as i32;
        // With hiss the tone is gone in half the time: the loudness envelope twice.
        let tone = if hiss == 0 { 32767 } else { (100 - hiss * 7 / 10) * if self.stage == Stage::Attack { 327 } else { (self.env >> 15) / 100 } };
        let o = &mut self.osc[0];
        let mut step = from as i32;
        for x in out.iter_mut() {
            step += by;
            o.a = o.a.wrapping_add(step as u32);
            let body = (t.sin(o.a) * tone) >> 15;
            let air = if hiss > 0 { (self.noise.sample() * hiss) >> 7 } else { 0 };
            *x = body + air;
        }
    }

    fn metal(&mut self, k: &[u8; KNOBS], t: &Tables, out: &mut Buf) {
        /// Six bars of metal, in 256ths of the lowest.
        const BARS: [u32; 6] = [256, 343, 392, 456, 556, 637];
        let base = step_of((72 << 8) + k[0] as i32 * 24 * SEMITONE / 100 + self.pitch - 60 * SEMITONE).min(805_306_368);
        let ring = k[1] as i32 * 128 / 100;
        let hiss = 100 - k[1] as i32;
        // The phases of three bars live in each of two oscillators.
        let mut p = [self.osc[0].a, self.osc[0].b, self.osc[0].c, self.osc[1].a, self.osc[1].b, self.osc[1].c];
        let mut by = BARS.map(|b| (base >> 8) * b);
        // One that would go past 3.9 kHz folds down an octave instead of around.
        by.iter_mut().filter(|b| **b > 2_093_796_556).for_each(|b| *b /= 2);
        for x in out.iter_mut() {
            let mut sum = 0;
            if ring > 0 {
                for (p, by) in p.iter_mut().zip(by) {
                    *p = p.wrapping_add(by);
                    sum += t.rough_sin(*p);
                }
                sum = ((sum >> 2) * ring) >> 7;
            }
            *x = sum + ((self.noise.sample() * hiss) >> 7);
        }
        [self.osc[0].a, self.osc[0].b, self.osc[0].c, self.osc[1].a, self.osc[1].b, self.osc[1].c] = p;
    }

    fn wave(&mut self, k: &[u8; KNOBS], t: &Tables, pitch: i32, out: &mut Buf) {
        let place = k[0] as i32 * (SHAPES.len() as i32 - 1) * 128 / 100;
        let (shape, mix) = ((place >> 7) as usize, place & 127);
        // 50 is a quarter of a semitone apart.
        let wide = k[1] as i32 * 128 / 100;
        let sub = k[2] as i32 * 5;
        let air = k[3] as i32;
        let n = self.above.len();
        let share = CROWD[n - 1] * if wide > 0 { 90 } else { 128 } / 128;
        for (o, above) in self.osc[..n].iter_mut().zip(self.above) {
            let p = pitch + *above as i32 * SEMITONE;
            let (s1, s2) = (step_of(p - wide / 2), step_of(p + (wide + 1) / 2));
            let (one, two) = (t.wave(shape, s2), t.wave(shape + (mix > 0) as usize, s2));
            for x in out.iter_mut() {
                o.a = o.a.wrapping_add(s1);
                let mut v = if mix > 0 { one.between(&two, mix, o.a) } else { one.at(o.a) };
                if wide > 0 {
                    o.b = o.b.wrapping_add(s2);
                    v += if mix > 0 { one.between(&two, mix, o.b) } else { one.at(o.b) };
                }
                *x += (v * share) >> 7;
            }
        }
        if sub > 0 {
            let s = step_of(pitch - 12 * SEMITONE);
            let o = &mut self.osc[0];
            for x in out.iter_mut() {
                o.c = o.c.wrapping_add(s);
                *x += (t.sin(o.c) * sub) >> 9;
            }
        }
        if air > 0 {
            for x in out.iter_mut() {
                *x += (self.noise.sample() * air) >> 7;
            }
        }
    }

    fn fm(&mut self, k: &[u8; KNOBS], t: &Tables, pitch: i32, bend: i32, out: &mut Buf) {
        let n = self.above.len();
        let ratio = ratio(k[0]).0 as u64;
        let share = CROWD[n - 1] * 3 / 4;
        // Depth in turns times 2^17; at 100 the wave is pushed 1.1 turns.
        let want = (((k[1] as i64 * k[1] as i64 * 15) * (bend >> 15) as i64) >> 15) as i32;
        let from = self.depth;
        for (o, above) in self.osc[..n].iter_mut().zip(self.above) {
            let s = step_of(pitch + *above as i32 * SEMITONE);
            let m = (s as u64 * ratio) >> 8;
            // Every side tone sits one step of the bending wave further out. Only
            // as much bending as keeps them below 4 kHz.
            let top = 2_093_796_556u32;
            let room = (top.saturating_sub(s) / ((m >> 8) as u32).max(1)).min(4096) as i32;
            // A rough wave has overtones of its own, which need room too.
            let rough = (k[3] as i32 * 160).min((room - 512).max(0) * 6);
            let most = most_bend(room * 5000 / (5000 + rough));
            let (d0, d1) = (from.min(most), want.min(most));
            let by = (d1 - d0) / BLOCK as i32;
            let mut d = d0;
            let m = m as u32;
            for x in out.iter_mut() {
                d += by;
                o.a = o.a.wrapping_add(s);
                o.b = o.b.wrapping_add(m);
                let bent = t.sin(o.b.wrapping_add((o.last.wrapping_mul(rough)) as u32));
                // The mean of two, or it would howl.
                o.last = (o.last + bent) >> 1;
                *x += (t.sin(o.a.wrapping_add(bent.wrapping_mul(d) as u32)) * share) >> 7;
            }
        }
        self.depth = want;
    }

    fn string(&mut self, k: &[u8; KNOBS], breath: u8, out: &mut Buf) {
        let n = self.above.len();
        let share = CROWD[n - 1];
        // How long the lowest overtone takes to halve, in samples.
        let ring = if self.stage == Stage::Release { blocks(k[knob::RELEASE]).max(1200) } else { blocks(40 + part(k[1], 60)) };
        let breath = breath as i32;
        for i in 0..n {
            let s = string_step(self.pitch + self.above[i] as i32 * SEMITONE);
            let o = &mut self.osc[i];
            if o.c > 0 {
                // The hand isn't there yet.
                o.c -= 1;
                continue;
            }
            if o.turn.made_for != (s, k[0], ring) {
                o.turn = Loop::new(s, k[0], ring);
            }
            let Loop { whole, pass, keep, soft, .. } = o.turn;
            let line = &mut self.strings[i * STRING..(i + 1) * STRING];
            for x in out.iter_mut() {
                let v = line[(o.at + STRING - whole) % STRING];
                // Three in a row, the outer two equal: late by exactly one sample at every pitch.
                let mid = o.past[0];
                let mixed = mid + (((v - mid + o.past[1] - mid) as i64 * soft as i64) >> 14) as i32;
                o.past = [v, mid];
                // All-pass: late by the part of a sample that is missing.
                let y = o.last + mul30(mixed, pass);
                o.last = mixed - mul30(y, pass);
                let mut back = mul30(y, keep);
                if breath > 0 {
                    back += self.noise.sample() * breath / 4;
                    back -= back >> 8;
                }
                line[o.at] = back.clamp(-(60_000 << 7), 60_000 << 7);
                o.at = (o.at + 1) % STRING;
                *x += ((y >> 7).clamp(-60000, 60000) * share) >> 7;
            }
        }
    }
}

/// The tones of a round skin, in 256ths of the lowest, and how strong each is when
/// it is hit in the middle and at the edge, of 128.
const SKIN: [(u32, i32, i32); 6] = [(256, 128, 60), (408, 0, 100), (547, 0, 84), (588, 74, 30), (679, 0, 66), (747, 34, 50)];

/// Five registrations of nine pipes: which overtone of the note an octave below,
/// and how strong each is.
const PIPES: [u32; 9] = [1, 3, 2, 4, 6, 8, 10, 12, 16];
const STOPS: [[i32; 9]; 5] =
    [[0, 0, 8, 2, 0, 0, 0, 0, 0], [8, 8, 8, 0, 0, 0, 0, 0, 0], [6, 4, 8, 6, 0, 3, 0, 0, 3], [2, 0, 8, 7, 3, 6, 0, 3, 5], [8, 8, 8, 8, 8, 8, 8, 8, 8]];

/// oo, oh, ah, eh, ee: where the three humps are, as pitches, and how strong the
/// upper two against a wave whose overtones get weaker as they go up. Of 256.
const VOWELS: [([i32; 3], [i32; 2]); 5] = [
    ([16323, 19722, 25416], [87, 36]),
    ([17764, 20314, 25907], [128, 128]),
    ([19722, 21724, 25370], [202, 230]),
    ([17562, 23782, 25536], [261, 307]),
    ([15821, 24371, 26022], [315, 358]),
];
pub const VOWEL_NAMES: [&str; 5] = ["oo", "oh", "ah", "eh", "ee"];

impl Voice {
    fn skin(&mut self, k: &[u8; KNOBS], t: &Tables, bend: i32, out: &mut Buf) {
        // Hit hard, a skin is tighter for a moment.
        let give = (((bend >> 15) as i64 * self.loud as i64) >> 16) as i32 * 3 / 128;
        let base = (24 << 8) + k[0] as i32 * 48 * SEMITONE / 100 + self.pitch - 60 * SEMITONE + give;
        let (edge, stick) = (k[1] as i32, k[2] as i32);
        let first = step_of(base.min(90 * SEMITONE)) >> 8;
        // The higher a tone, the sooner it is gone.
        let e = if self.stage == Stage::Attack { 32767 } else { self.env >> 15 };
        let mut left = 32768;
        let mut p = [self.osc[0].a, self.osc[0].b, self.osc[0].c, self.osc[1].a, self.osc[1].b, self.osc[1].c];
        for (i, (p, (at, middle, side))) in p.iter_mut().zip(SKIN).enumerate() {
            let strong = (middle * (100 - edge) + side * edge) / 100;
            let strong = if i == 0 { strong } else { strong * (40 + stick) / 100 };
            let by = first * at;
            if strong > 0 && by < 2_093_796_556 {
                for x in out.iter_mut() {
                    *p = p.wrapping_add(by);
                    *x += (((t.sin(*p) * strong) >> 8) * left) >> 15;
                }
            }
            left = (left * e) >> 15;
        }
        [self.osc[0].a, self.osc[0].b, self.osc[0].c, self.osc[1].a, self.osc[1].b, self.osc[1].c] = p;
        // The stick itself: a few thousandths of a second.
        if self.fresh {
            (self.fresh, self.depth) = (false, stick * 200);
        }
        let wires = k[3] as i32;
        if self.depth > 32 || wires > 0 {
            for x in out.iter_mut() {
                let n = self.noise.sample();
                // Only the high end of it: what is left is wire and wood.
                let sharp = (n - self.osc[2].last) / 2;
                self.osc[2].last = n;
                *x += ((n * self.depth) >> 16) + ((sharp * wires) >> 6);
            }
            self.depth = self.depth * 3 / 5;
        }
    }

    fn organ(&mut self, k: &[u8; KNOBS], t: &Tables, pitch: i32, bend: i32, out: &mut Buf) {
        let n = self.above.len();
        // Which pipes.
        let place = k[0].min(100) as usize * 4;
        let (at, mix) = (place / 100, (place % 100) as i32);
        let next = STOPS[(at + 1).min(4)];
        let ping = ((bend >> 15) * k[2] as i32) >> 9; // of 6400
        let mut strong = [0i32; 9];
        let mut power = 0;
        for i in 0..9 {
            let s = STOPS[at][i] * (100 - mix) + next[i] * mix;
            strong[i] = if i > 2 { s * (10 + k[1] as i32) / 60 } else { s };
            power += (strong[i] * strong[i]) as u64;
        }
        let share = CROWD[n - 1] * 160 / isqrt(power).max(1) as i32;
        strong[3] += ping / 5;
        strong[4] += ping / 8;
        // A speaker that turns: nearer and further, higher and lower, slow or fast.
        let spin = k[3] as i32;
        let turn = t.sin(self.osc[0].c);
        if spin > 0 {
            self.osc[0].c = self.osc[0].c.wrapping_add(wobble_step(38 + (spin * 45 / 100) as u8) << 4);
        }
        let deep = spin.min(25);
        let pitch = pitch + ((turn * deep) >> 14);
        let near = 256 + ((t.sin(self.osc[0].c.wrapping_add(1 << 30)) * deep) >> 13);
        for (o, above) in self.osc[..n].iter_mut().zip(self.above) {
            let s = step_of(pitch + (*above as i32 - 12) * SEMITONE);
            for (h, strong) in PIPES.into_iter().zip(strong) {
                if strong == 0 || s as u64 * h as u64 > 2_093_796_556 {
                    continue;
                }
                let strong = (((strong * share) >> 7) * near) >> 8;
                let (mut p, by) = (o.a.wrapping_mul(h), s * h);
                for x in out.iter_mut() {
                    p = p.wrapping_add(by);
                    *x += (t.sin(p) * strong) >> 9;
                }
            }
            o.a = o.a.wrapping_add(s.wrapping_mul(BLOCK as u32));
        }
    }

    fn sing(&mut self, k: &[u8; KNOBS], t: &Tables, pitch: i32, bend: i32, out: &mut Buf) {
        let n = self.above.len();
        let share = CROWD[n - 1];
        for (o, above) in self.osc[..n].iter_mut().zip(self.above) {
            let s = step_of(pitch + *above as i32 * SEMITONE);
            let wave = t.wave(2, s);
            for x in out.iter_mut() {
                o.a = o.a.wrapping_add(s);
                *x += (wave.at(o.a) * share) >> 7;
            }
        }
        let breath = k[3] as i32;
        if breath > 0 {
            for x in out.iter_mut() {
                *x = *x * (140 - breath) / 140 + ((self.noise.sample() * breath) >> 9);
            }
        }
        // The mouth goes from the vowel before to this one.
        let open = k[0] as i32 * 256 + (k[1] as i32 - k[0] as i32) * (bend >> 22);
        let place = open.clamp(0, 25600) * 4 / 100;
        let (at, mix) = ((place >> 8) as usize, place & 255);
        let (one, two) = (VOWELS[at], VOWELS[(at + 1).min(4)]);
        let between = |a: i32, b: i32| a + (((b - a) * mix) >> 8);
        // A larger head sounds lower.
        let size = (50 - k[2] as i32) * SEMITONE / 6;
        let f: [Bend; 3] = core::array::from_fn(|i| Bend::new(between(one.0[i], two.0[i]) + size, [92, 96, 98][i]));
        let (g1, g2) = (between(one.1[0], two.1[0]), between(one.1[1], two.1[1]));
        for x in out.iter_mut() {
            let v = *x;
            let a = self.mouth[0].run(v, &f[0]).1;
            let b = self.mouth[1].run(v, &f[1]).1;
            let c = self.mouth[2].run(v, &f[2]).1;
            *x = a * 2 + ((b * g1 + c * g2) >> 7) + (v >> 4);
        }
    }

    /// The box of a guitar: two of its tones answer to whatever the strings do.
    fn wood(&mut self, much: u8, out: &mut Buf) {
        if much == 0 {
            return;
        }
        let much = much as i32;
        let (air, top) = (Bend::new(45 * SEMITONE, 72), Bend::new(56 * SEMITONE + 128, 78));
        for x in out.iter_mut() {
            let box_ = self.mouth[0].run(*x, &air).1 + self.mouth[1].run(*x, &top).1;
            *x += ((box_ * much) >> 6) - ((*x * much) >> 9);
        }
    }

    /// Where in the recording it is.
    pub fn place(&self) -> usize { if self.fresh || self.stage == Stage::Off { usize::MAX } else { (self.osc[0].a >> 16) as usize } }

    /// True when it has come to its end.
    fn tape(&mut self, k: &[u8; KNOBS], tape: &Tape, pitch: i32, out: &mut Buf) -> bool {
        let n = self.above.len();
        let cut = pieces(tape, k);
        let way = way(k[3]);
        let share = CROWD[n - 1];
        let data = tape.data();
        let mut over = true;
        for (o, above) in self.osc[..n].iter_mut().zip(self.above) {
            let note = pitch + *above as i32 * SEMITONE;
            // Cut up, a note says which piece. Whole, it says how fast.
            let ((from, to), speed) = if cut > 1 {
                let i = (self.target / SEMITONE + *above as i32 - 60).rem_euclid(cut as i32) as usize;
                (piece(tape, k, i), exp2((pitch - self.target) * 64 / 3))
            } else {
                (piece(tape, k, 0), exp2((note - tape.pitch.unwrap_or(60 * SEMITONE)) * 64 / 3))
            };
            let (first, last) = ((from as u32) << 16, (to as u32) << 16);
            let speed = speed.clamp(1 << 10, 8 << 16);
            // Where a loop comes round, its end and its start are mixed.
            let long = to - from;
            let blend = if way == Way::Loop && long > 200 { (long / 4).min(480) } else { 0 };
            if self.fresh {
                (o.a, o.c) = (if way == Way::Back { last - (1 << 16) } else { first }, 0);
            }
            // `c` is set when this note is over.
            if o.c != 0 {
                continue;
            }
            let read = |at: u32| {
                let i = (at >> 16) as usize;
                let f = ((at & 0xffff) >> 2) as i32;
                let get = |i: usize| data.get(i).map_or(0, |b| crate::tape::unpack(*b));
                // A smooth line through four neighbours.
                let (a, b, c, d) = (get(i.wrapping_sub(1)), get(i), get(i + 1), get(i + 2));
                let (p, q) = (3 * (b - c) + d - a, 2 * a - 5 * b + 4 * c - d);
                b + ((((((((p * (f >> 2)) >> 12) + q) * (f >> 2)) >> 12) + c - a) * (f >> 2)) >> 13)
            };
            for x in out.iter_mut() {
                let mut y = read(o.a);
                if blend > 0 {
                    let left = (last.saturating_sub(o.a) >> 16) as usize;
                    if left < blend {
                        let w = ((blend - left) * 32768 / blend) as i32;
                        let early = read(o.a - (((long - blend) as u32) << 16));
                        y += (((early - y) as i64 * w as i64) >> 15) as i32;
                    }
                } else {
                    // The last millisecond fades, or the cut would click.
                    let left = if way == Way::Back { o.a.saturating_sub(first) } else { last.saturating_sub(o.a) };
                    let left = (left / speed as u32) as i32;
                    if left < 16 {
                        y = y * left / 16;
                    }
                }
                *x += (y * share) >> 7;
                if way == Way::Back {
                    if o.a < first + speed as u32 {
                        o.c = 1;
                        break;
                    }
                    o.a -= speed as u32;
                } else {
                    o.a = o.a.saturating_add(speed as u32);
                    if o.a >= last {
                        if way != Way::Loop {
                            o.c = 1;
                            break;
                        }
                        o.a = (o.a - (((long - blend) as u32) << 16)).max(first);
                    }
                }
            }
            over &= o.c != 0;
        }
        self.fresh = false;
        over
    }
}

/// How far a wave may be bent, times 20861 to the radian, when there is room for
/// `room` / 256 side tones: the first one without room is then 50 dB down.
fn most_bend(room: i32) -> i32 {
    const MOST: [i32; 14] = [0, 0, 3200, 10800, 21500, 34000, 47400, 61500, 76300, 91800, 108_000, 125_000, 142_000, 150_000];
    let i = (room >> 8).clamp(0, 12) as usize;
    MOST[i] + (((MOST[i + 1] - MOST[i]) * (room & 255)) >> 8)
}

/// Several notes at once, each a little quieter. Of 128.
const CROWD: [i32; NOTES] = [128, 100, 86, 78];

/// So many hundredths of a knob.
fn part(knob: u8, hundredths: u32) -> u8 { (knob as u32 * hundredths / 100) as u8 }

fn apart(knob: u8) -> i32 { (3 << 8) + knob as i32 * 33 }

/// How loud a step is, from 0..=100, times 2^16.
pub fn loudness_of(loud: u8) -> i32 { if loud == 0 { 0 } else { exp2(-(100 - loud.min(100) as i32) * 2400) } }

/// A loop can't be shorter than three samples: notes above that sound an octave lower.
fn string_step(pitch: i32) -> u32 {
    let over = (pitch - 100 * SEMITONE).max(0);
    step_of(pitch - ((over + 12 * SEMITONE - 1) / (12 * SEMITONE)) * 12 * SEMITONE)
}

/// For a string that goes round at `step`: whole samples to wait, how much the
/// all-pass turns (times 2^30), and the whole way round in 256ths of a sample.
fn length(step: u32) -> (usize, i32, u32) {
    let period = ((1u64 << 40) / step.max(1) as u64) as u32; // samples times 256
    // The filter takes one sample, the all-pass between 0.4 and 1.4, and writing
    // before reading one less.
    let whole = (period - 256 - 102) >> 8;
    // Exactly as late as needed at the pitch itself, not only at 0 Hz.
    let w = step as u64;
    let part = (1u64 << 40) - (whole as u64 + 1) * (w << 8); // of a turn, times 2^40: the all-pass's share
    let (d, full) = ((part >> 8) as u32, w as u32);
    let up = if full < d { -sin30((d - full) / 2) } else { sin30((full - d) / 2) } as i64;
    let down = sin30((full + d) / 2) as i64;
    (whole as usize, ((up << 30) / down.max(1)) as i32, period)
}
