//! What happens to the whole mix: the room it stands in, and the tape it runs over.
//! At 0 both leave every sample as it is.

use alloc::vec::Vec;

use crate::math::*;
use crate::voice::BLOCK;

/// How far apart the walls are, in samples: 55 to 100 ms. No two have a common part.
const WALLS: [usize; 4] = [443, 557, 677, 797];
/// Two short ones in front blur a hit into many.
const BLUR: [usize; 2] = [97, 211];
const ALL: usize = WALLS[0] + WALLS[1] + WALLS[2] + WALLS[3] + BLUR[0] + BLUR[1];

pub struct Room {
    lines: Vec<i16>,
    at: [usize; 6],
    dull: [i32; 4],
    /// How much of it is heard, times 2^15.
    wet: i32,
    knob: u8,
    /// What a wall gives back, now and where that is going.
    keep: [i32; 4],
    want: [i32; 4],
}

impl Default for Room {
    fn default() -> Self { Self::new() }
}

/// What the knob means: how much is heard, and in how many hundredths of a second
/// the room is silent again.
fn size(knob: u8) -> (i32, i32) {
    let k = knob.min(100) as i32;
    (k * (30 + k) * 3 / 2, 40 + k * k / 33)
}

impl Room {
    pub fn new() -> Self { Room { lines: alloc::vec![0; ALL], at: [0; 6], dull: [0; 4], wet: 0, knob: 0, keep: [0; 4], want: [0; 4] } }

    /// Empty it, and set it up at once.
    pub fn clear(&mut self, knob: u8) {
        self.lines.fill(0);
        (self.at, self.dull) = ([0; 6], [0; 4]);
        self.set(knob);
        self.keep = self.want;
        self.wet = if knob == 0 { 0 } else { size(knob).0 };
    }

    fn set(&mut self, knob: u8) {
        self.knob = knob;
        let time = size(knob).1;
        // 60 dB down after `time`.
        self.want = WALLS.map(|n| exp2(-(653_128 * n as i32 / (80 * time))) >> 1);
    }

    /// Add the answer of the room to `x` to `out`.
    pub fn block(&mut self, knob: u8, x: &[i32; BLOCK], out: &mut [i32; BLOCK]) {
        if knob == 0 && self.wet == 0 {
            return;
        }
        if self.wet == 0 {
            // Nothing from the last time.
            self.lines.fill(0);
            self.dull = [0; 4];
        }
        if knob != self.knob && knob > 0 {
            self.set(knob);
        }
        for (keep, want) in self.keep.iter_mut().zip(self.want) {
            *keep += (want - *keep) / 32;
        }
        let to = if knob == 0 { 0 } else { size(knob).0 };
        let by = (to - self.wet).clamp(-512, 512);
        let mut wet = self.wet << 4;
        for (x, out) in x.iter().zip(out) {
            wet += by;
            let mut v = x >> 1;
            let mut start = 0;
            for (n, at) in BLUR.into_iter().zip(&mut self.at[4..]) {
                let line = &mut self.lines[start..start + n];
                let old = line[*at] as i32;
                let new = v - ((old * 5) >> 3);
                line[*at] = new.clamp(-32767, 32767) as i16;
                v = old + ((new * 5) >> 3);
                *at = if *at + 1 == n { 0 } else { *at + 1 };
                start += n;
            }
            let mut back = [0; 4];
            let mut from = start;
            for i in 0..4 {
                let old = self.lines[from + self.at[i]] as i32;
                // Walls swallow the high end.
                self.dull[i] += (((old << 8) - self.dull[i]) * 5) >> 3;
                back[i] = part(self.dull[i] / 256, self.keep[i]);
                from += WALLS[i];
            }
            // Every wall answers to all four, and nothing is lost or won by it.
            let half = (back[0] + back[1] + back[2] + back[3]) / 2;
            let mut from = start;
            for i in 0..4 {
                let sign = if i % 2 == 0 { v } else { -v };
                self.lines[from + self.at[i]] = (back[i] - half + sign / 2).clamp(-32767, 32767) as i16;
                self.at[i] = if self.at[i] + 1 == WALLS[i] { 0 } else { self.at[i] + 1 };
                from += WALLS[i];
            }
            *out += part(back[0] - back[1] + back[2] - back[3], wet >> 4);
        }
        self.wet += by;
    }
}

/// Samples the tape remembers.
const REEL: usize = 32;

/// An old tape machine: it never runs quite evenly, rounds off what is loud, loses
/// some of the high end and hisses a little.
pub struct Reel {
    line: [i32; REEL],
    at: usize,
    /// How much of it there is, times 2^15.
    much: i32,
    wow: u32,
    flutter: u32,
    /// How late it is, in samples times 2^12.
    late: i32,
    dull: i32,
    noise: Noise,
}

impl Default for Reel {
    fn default() -> Self { Self::new() }
}

impl Reel {
    pub fn new() -> Self { Reel { line: [0; REEL], at: 0, much: 0, wow: 0, flutter: 0, late: 0, dull: 0, noise: Noise::new(9) } }

    pub fn clear(&mut self, knob: u8) {
        *self = Self::new();
        self.much = knob.min(100) as i32 * 327;
        self.late = self.want();
    }

    fn want(&self) -> i32 {
        // 10 samples and 9 around them, 0.7 times a second; a little, 7 times.
        let sway = 40_960 + (sin30(self.wow) >> 15) * 9 / 8 + (sin30(self.flutter) >> 15) / 13;
        ((sway as i64 * self.much as i64) >> 15) as i32
    }

    /// `hiss`: something sounds, so the tape may be heard too.
    pub fn block(&mut self, knob: u8, hiss: bool, x: &mut [i32; BLOCK]) {
        let to = knob.min(100) as i32 * 327;
        if to == 0 && self.much == 0 {
            for x in x {
                self.line[self.at] = *x;
                self.at = (self.at + 1) % REEL;
                self.dull = *x << 4;
            }
            return;
        }
        self.much += (to - self.much).clamp(-512, 512);
        self.wow = self.wow.wrapping_add(6_012_954);
        self.flutter = self.flutter.wrapping_add(62_706_522);
        let want = self.want();
        let by = (want - self.late) / BLOCK as i32;
        let much = self.much;
        for x in x {
            self.line[self.at] = *x;
            self.late += by;
            let (whole, part_) = ((self.late >> 12) as usize, self.late & 4095);
            // The next one isn't there yet if it is hardly late at all.
            let get = |back: usize| self.line[(self.at + REEL - back) % REEL];
            let (a, b, c, d) = (get(whole + 2), get(whole + 1), get(whole), get(whole.saturating_sub(1)));
            // A smooth line through four, from `c` back to `b`.
            let f = part_ as i64;
            let (p, q) = (3 * (c - b) + a - d, 2 * d - 5 * c + 4 * b - a);
            let y = c + ((((((((p as i64 * f) >> 12) + q as i64) * f) >> 12) + (b - d) as i64) * f) >> 13) as i32;
            // Rounder the louder: 1.5 x - 0.5 x³.
            let s = y.clamp(-32767, 32767);
            let cube = part(part(s, s), s);
            let mut z = y + part(s + s / 2 - cube / 2 - y, much / 2);
            self.dull += ((z << 4) - self.dull) >> 1;
            z += part((self.dull >> 4) - z, much / 2);
            if hiss {
                z += part(self.noise.sample() >> 9, much);
            }
            *x = z;
            self.at = (self.at + 1) % REEL;
        }
        self.late = want;
    }
}

#[inline(always)]
fn part(a: i32, b: i32) -> i32 { ((a as i64 * b as i64) >> 15) as i32 }
