//! Recordings: made from the microphone or from Studio itself, kept in eight bits
//! a sample, and looked at for their pitch and for the hits in them.

use alloc::vec::Vec;

use crate::math::{isqrt, step_of, SEMITONE};
use crate::song::Name;

/// Samples all recordings of a song may have together: six seconds.
pub const ROOM: usize = 48_000;
/// Hits found in one recording at most.
pub const HITS: usize = 16;
/// Samples looked at together: 8 ms.
const FRAME: usize = 64;

/// Eight bits to a sample, finer the quieter it is: sign, three bits of octave,
/// four bits within it. As telephones do it.
const LOUD: [i16; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let (octave, part) = ((i >> 4 & 7) as i32, (i & 15) as i32);
        let v = (((part << 3) + 132) << octave) - 132;
        t[i] = if i >= 128 { -v } else { v } as i16;
        i += 1;
    }
    t
};

pub fn pack(x: i32) -> u8 {
    let v = x.abs().min(32_600) + 132;
    let octave = v.ilog2() as i32 - 7;
    (((x < 0) as i32) << 7 | octave << 4 | (v >> (octave + 3) & 15)) as u8
}

#[inline(always)]
pub fn unpack(b: u8) -> i32 { LOUD[b as usize] as i32 }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tape {
    pub name: Name,
    /// In 256ths of a semitone, if it has one.
    pub pitch: Option<i32>,
    /// Where something new begins. The first is 0.
    pub hits: Vec<u16>,
    data: Vec<u8>,
}

/// Starts every stored recording; the last byte is the version.
const MARK: [u8; 5] = *b"TAPE\x01";

impl Tape {
    /// Look at a recording and make it as loud as the other sounds.
    pub fn new(name: &str, mut data: Vec<u8>) -> Self {
        data.truncate(ROOM);
        // The loudest eighth of a second decides, or a peak that would not fit.
        let (mut peak, mut loud) = (1, 1);
        for part in data.chunks(1000) {
            peak = peak.max(part.iter().map(|b| unpack(*b).abs()).max().unwrap_or(0));
            let power: u64 = part.iter().map(|b| (unpack(*b) as i64).pow(2) as u64).sum();
            loud = loud.max(isqrt(power / 1000) as i32);
        }
        let up = (30_000 * 256 / peak).min(9_000 * 256 / loud).min(64 * 256);
        // Once more through eight bits costs little, but not for nothing.
        if !(250..=262).contains(&up) {
            data.iter_mut().for_each(|b| *b = pack((unpack(*b) * up) >> 8));
        }
        data.shrink_to_fit();
        Tape { name: Name::new(name), pitch: pitch_of(&data), hits: hits_of(&data), data }
    }

    pub fn len(&self) -> usize { self.data.len() }

    pub fn is_empty(&self) -> bool { self.data.is_empty() }

    pub fn data(&self) -> &[u8] { &self.data }

    /// The sample at a place, silence outside.
    pub fn at(&self, i: usize) -> i32 { self.data.get(i).map_or(0, |b| unpack(*b)) }

    /// Loudest and lowest of `n` equal parts, for drawing. Of 32768.
    pub fn outline(&self, n: usize) -> impl Iterator<Item = (i32, i32)> + '_ {
        (0..n).map(move |i| {
            let part = &self.data[i * self.len() / n..((i + 1) * self.len() / n).max(i * self.len() / n + 1).min(self.len())];
            // Every third is enough: a picture of 300 columns.
            part.iter().step_by(1 + part.len() / 48).map(|b| unpack(*b)).fold((0, 0), |(a, b), v| (a.max(v), b.min(v)))
        })
    }

    /// A number that is its own for every recording. Never 0.
    pub fn mark(&self) -> u32 { sum(&self.data).max(1) }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.len() + 80);
        out.extend(MARK);
        out.extend(self.name.bytes());
        out.extend(self.pitch.unwrap_or(-1).to_le_bytes());
        out.push(self.hits.len() as u8);
        self.hits.iter().for_each(|h| out.extend(h.to_le_bytes()));
        out.extend((self.len() as u32).to_le_bytes());
        out.extend(&self.data);
        let s = sum(&out);
        out.extend(s.to_le_bytes());
        out
    }

    /// None if anything about it is wrong.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (body, s) = bytes.split_last_chunk::<4>()?;
        if sum(body) != u32::from_le_bytes(*s) {
            return None;
        }
        let body = body.strip_prefix(&MARK)?;
        let (name, body) = body.split_first_chunk()?;
        let (pitch, body) = body.split_first_chunk::<4>()?;
        let (n, body) = body.split_first()?;
        let (hits, body) = body.split_at_checked(*n as usize * 2)?;
        let (len, data) = body.split_first_chunk::<4>()?;
        let hits: Vec<u16> = hits.chunks_exact(2).map(|h| u16::from_le_bytes([h[0], h[1]])).collect();
        let fine = data.len() == u32::from_le_bytes(*len) as usize
            && (1..=ROOM).contains(&data.len())
            && (1..=HITS).contains(&hits.len())
            && hits[0] == 0
            && hits.windows(2).all(|w| w[0] < w[1])
            && hits.iter().all(|h| (*h as usize) < data.len());
        let pitch = i32::from_le_bytes(*pitch);
        fine.then(|| Tape { name: Name::from_bytes(*name), pitch: (0..128 * SEMITONE).contains(&pitch).then_some(pitch), hits, data: data.to_vec() })
    }
}

fn sum(bytes: &[u8]) -> u32 { bytes.iter().fold(0x811c_9dc5, |h, b| (h ^ *b as u32).wrapping_mul(0x0100_0193)) }

/// 8000 / 133 is 60 Hz, 8000 / 8 is 1000 Hz.
const LAGS: core::ops::Range<usize> = 8..134;
const WINDOW: usize = 400;
const FAR: usize = 540;

/// The pitch, if most of it agrees on one.
fn pitch_of(data: &[u8]) -> Option<i32> {
    if data.len() < WINDOW + FAR {
        return None;
    }
    let mut found: Vec<i32> = Vec::new();
    let mut looked = 0;
    let loudest = data.chunks(200).map(|c| c.iter().map(|b| unpack(*b).abs()).sum::<i32>() / 200).max()?;
    if loudest < 30 {
        return None;
    }
    let mut x = [0i32; WINDOW + FAR];
    for i in 0..12 {
        let from = (data.len() - WINDOW - FAR) * i / 11;
        x.iter_mut().zip(&data[from..]).for_each(|(x, b)| *x = unpack(*b) >> 3);
        // Too quiet to have a say.
        if x.iter().map(|v| v.abs()).sum::<i32>() / (WINDOW + FAR) as i32 * 8 < loudest / 4 {
            continue;
        }
        looked += 1;
        found.extend(pitch_here(&x));
    }
    found.sort_unstable();
    let middle = *found.get(found.len() / 2)?;
    let agree = found.iter().filter(|p| (**p - middle).abs() < SEMITONE).count();
    (agree * 2 > looked).then_some(middle)
}

/// How far must this be moved to look the same?
fn pitch_here(x: &[i32; WINDOW + FAR]) -> Option<i32> {
    let differ = |lag: usize| -> i64 { x[..WINDOW].iter().zip(&x[lag..]).map(|(a, b)| (a - b) as i64 * (a - b) as i64).sum() };
    // Against the mean so far, so that no lag at all doesn't always win.
    let mut before = 0i64;
    let mut at = [0i64; LAGS.end + 1];
    for (lag, at) in at.iter_mut().enumerate().skip(1) {
        let d = differ(lag);
        before += d;
        *at = d * lag as i64 * 1000 / before.max(1);
    }
    // The first dip that is deep enough, down to its bottom.
    let mut lag = LAGS.clone().find(|l| at[*l] < 200)?;
    while lag + 1 < LAGS.end && at[lag + 1] < at[lag] {
        lag += 1;
    }
    // Several turns away the same dip tells the pitch several times as well.
    // In 256ths of a sample, by the parabola through the bottom.
    let bottom = |near: usize, around: usize| {
        let l = (near.saturating_sub(around).max(2)..=near + around).min_by_key(|l| differ(*l)).unwrap_or(near);
        let (a, b, c) = (differ(l - 1), differ(l), differ(l + 1));
        let curve = a - 2 * b + c;
        l as i64 * 256 + if curve > 0 { (a - c) * 128 / curve } else { 0 }
    };
    let mut period = bottom(lag, 1);
    let mut turns = 1;
    while turns * 2 * period < (FAR as i64 - 8) * 256 && turns < 16 {
        turns *= 2;
        let near = ((period * turns + 128) >> 8) as usize;
        period = bottom(near, 1 + turns as usize / 8) / turns;
    }
    let step = ((1u64 << 40) / period.max(1) as u64) as u32;
    // Where the scale has this step.
    let (mut low, mut high) = (0, 128 * SEMITONE);
    while high - low > 1 {
        let mid = (low + high) / 2;
        if step_of(mid) <= step { low = mid } else { high = mid }
    }
    Some(low)
}

/// Listens for one steady tone, for the tuner.
pub struct Ear {
    data: [i16; WINDOW + FAR],
    at: usize,
    still: i32,
    /// Nothing yet, or not enough.
    fresh: usize,
}

impl Ear {
    pub fn new() -> Self { Ear { data: [0; WINDOW + FAR], at: 0, still: 0, fresh: 0 } }

    pub fn hear(&mut self, samples: &[i16]) {
        for s in samples {
            self.still += ((*s as i32) << 8).wrapping_sub(self.still) >> 8;
            self.data[self.at] = (*s as i32 - (self.still >> 8)).clamp(-32767, 32767) as i16;
            self.at = (self.at + 1) % self.data.len();
            self.fresh = (self.fresh + 1).min(self.data.len() * 4);
        }
    }

    /// The mean loudness of the last eighth of a second.
    pub fn level(&self) -> i32 { self.data.iter().map(|v| v.unsigned_abs() as i32).sum::<i32>() / self.data.len() as i32 }

    /// The pitch now, 256 to the semitone. None if there is none, or it is too quiet.
    pub fn pitch(&self) -> Option<i32> {
        let level = self.level();
        // The chip takes a moment to wake up, and the noise of a room has no pitch.
        if self.fresh < self.data.len() * 2 || level < 60 {
            return None;
        }
        // As fine as it goes without running over.
        let less = (level * 8).ilog2().saturating_sub(11);
        let mut x = [0i32; WINDOW + FAR];
        for (i, x) in x.iter_mut().enumerate() {
            *x = self.data[(self.at + i) % self.data.len()] as i32 >> less;
        }
        pitch_here(&x)
    }
}

impl Default for Ear {
    fn default() -> Self { Self::new() }
}

/// Where it suddenly gets louder.
fn hits_of(data: &[u8]) -> Vec<u16> {
    // Fast movement counts twice: a T or an S is quiet but quick.
    let level = |c: &[u8]| {
        let mut last = unpack(c[0]);
        let mut all = 0;
        for b in c {
            let v = unpack(*b);
            all += v.abs() + 2 * (v - last).abs();
            last = v;
        }
        all / c.len() as i32
    };
    let levels: Vec<i32> = data.chunks(FRAME).map(level).collect();
    let most = levels.iter().copied().max().unwrap_or(0);
    let mut hits = alloc::vec![0u16];
    // How strong each is, to keep the strongest if there are too many.
    let mut strong = alloc::vec![i32::MAX];
    let mut last = 0;
    for i in 2..levels.len() {
        let before = (levels[i - 1].max(levels[i - 2]) + levels[i.saturating_sub(4)..i].iter().sum::<i32>() / (i - i.saturating_sub(4)) as i32) / 2;
        let now = levels[i].max(levels.get(i + 1).copied().unwrap_or(0));
        if levels[i] * 2 > before * 3 && now > before * 2 && now > most / 12 && i - last >= 8 {
            last = i;
            // Back to the quietest place just before.
            let from = i * FRAME - FRAME;
            let at = from + (0..FRAME / 8).rev().min_by_key(|j| data[from + j * 8..from + j * 8 + 8].iter().map(|b| unpack(*b).abs()).sum::<i32>()).unwrap_or(0) * 8;
            hits.push(at as u16);
            strong.push(now - before);
        }
    }
    while hits.len() > HITS {
        let weakest = (0..hits.len()).min_by_key(|i| strong[*i]).unwrap_or(0);
        hits.remove(weakest);
        strong.remove(weakest);
    }
    hits
}

// ---- Making one ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    Microphone,
    /// What Studio itself plays.
    Studio,
}

/// Samples kept from before the first sound, so that its start isn't lost: 40 ms.
const BEFORE: usize = 320;
/// Samples not listened to at first: the key itself, and the chip waking up.
const DEAF: u32 = 2400;
/// Quiet for so long ends it: one second.
const PAUSE: usize = 8000;

/// A recording being made.
pub struct Take {
    pub from: From,
    data: Vec<u8>,
    most: usize,
    /// Waits for a sound, with the last moments in `data`.
    waiting: bool,
    deaf: u32,
    // Taking out what stands still: the microphone's zero is not quite zero.
    still: i32,
    // The level of the samples since the last whole frame, and of the last frames.
    sum: i32,
    count: usize,
    /// How loud nothing is.
    floor: i32,
    level: i32,
    /// Samples since it was last loud.
    quiet: usize,
    done: bool,
}

impl Take {
    /// `most` samples at most. From the microphone it starts by itself.
    pub fn new(from: From, most: usize) -> Self {
        let mic = from == From::Microphone;
        Take {
            from,
            data: Vec::with_capacity(most.min(ROOM)),
            most: most.min(ROOM),
            waiting: mic,
            deaf: if mic { DEAF } else { 0 },
            still: 0,
            sum: 0,
            count: 0,
            floor: i32::MAX,
            level: 0,
            quiet: 0,
            done: false,
        }
    }

    pub fn done(&self) -> bool { self.done }

    pub fn waiting(&self) -> bool { self.waiting }

    pub fn len(&self) -> usize { if self.waiting { 0 } else { self.data.len() } }

    pub fn is_empty(&self) -> bool { self.len() == 0 }

    pub fn most(&self) -> usize { self.most }

    /// The mean loudness of the last moment.
    pub fn level(&self) -> i32 { self.level }

    pub fn hear(&mut self, samples: &[i16]) {
        for s in samples {
            if self.done {
                return;
            }
            if self.from == From::Studio {
                self.data.push(pack(*s as i32));
                self.done = self.data.len() >= self.most;
                continue;
            }
            self.still += ((*s as i32) << 8).wrapping_sub(self.still) >> 8;
            let x = *s as i32 - (self.still >> 8);
            self.sum += x.abs();
            self.count += 1;
            self.data.push(pack(x));
            if self.count == 2 * FRAME {
                self.frame();
            }
            self.done |= !self.waiting && self.data.len() >= self.most;
        }
    }

    /// Every 16 ms: has it begun, is it over?
    fn frame(&mut self) {
        self.level = self.sum / self.count as i32;
        let n = self.count;
        (self.sum, self.count) = (0, 0);
        if self.waiting {
            if self.data.len() > BEFORE {
                self.data.drain(..self.data.len() - BEFORE);
            }
            if self.deaf > 0 {
                self.deaf = self.deaf.saturating_sub(n as u32);
                return;
            }
            // Down at once, up slowly: a room that gets louder is not a sound.
            self.floor = if self.level < self.floor { self.level } else { self.floor + (self.level - self.floor) / 32 };
            // Loud is loud, even if there never was silence.
            if self.level > self.floor * 3 + 150 || self.level > 2500 {
                (self.waiting, self.quiet) = (false, 0);
            }
        } else {
            self.quiet = if self.level > self.floor * 2 + 100 { 0 } else { self.quiet + n };
            self.done |= self.quiet >= PAUSE;
        }
    }

    /// Stop here. None if there is nothing on it.
    pub fn finish(mut self, name: &str) -> Option<Tape> {
        if self.waiting {
            return None;
        }
        if self.from == From::Microphone {
            // Leave 60 ms of what came after.
            let keep = self.data.len() - self.quiet.min(self.data.len()).saturating_sub(480);
            self.data.truncate(keep);
        }
        if self.data.len() < 400 || self.data.iter().all(|b| unpack(*b).abs() < 50) {
            return None;
        }
        Some(Tape::new(name, self.data))
    }
}
