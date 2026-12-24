//! Whole-number mathematics for sound. Nothing here uses a floating point
//! number, so the same song gives the same samples on every machine.


/// Samples a second.
pub const RATE: u32 = 8000;

/// Sine of a phase, where 2^32 is a whole turn. Result times 2^30.
pub fn sin30(phase: u32) -> i32 {
    // Fold into the first quarter, 0..=2^30.
    let quarter = phase >> 30;
    let within = (phase & 0x3fff_ffff) as i64;
    let x = if quarter & 1 == 1 { (1 << 30) - within } else { within };
    // Radians times 2^30, then the usual series; good to one part in ten million.
    let t = (x * 1_686_629_713) >> 30;
    let t2 = (t * t) >> 30;
    let mut sum = 1i64 << 30;
    // One part in 110, 72, 42, 20 and 6: a division costs the device far more.
    for part in [39_045_158i64, 59_652_324, 102_261_126, 214_748_365, 715_827_883] {
        sum = (1 << 30) - ((((t2 * sum) >> 30) * part) >> 32);
    }
    let s = ((t * sum) >> 30).min(1 << 30) as i32;
    if quarter >= 2 { -s } else { s }
}

/// Two to the power of `x` / 65536, times 65536. From 2^-16 to 2^14.
pub fn exp2(x: i32) -> i32 {
    let whole = x >> 16;
    let f = (x & 0xffff) as i64;
    // Fits 2^f on 0..1 to about one part in a million.
    let y = 65536 + ((f * (45426 + ((f * (15743 + ((f * (3638 + ((f * (630 + ((f * 99) >> 16))) >> 16))) >> 16))) >> 16))) >> 16);
    match whole {
        ..=-17 => 0,
        w if w < 0 => (y >> -w) as i32,
        w => ((y << w.min(14)).min(i32::MAX as i64)) as i32,
    }
}

/// Phase steps a sample for the twelve notes from C8, times nothing: a turn is 2^32.
const TOP: [u32; 12] = [
    2_247_346_494, 2_380_980_670, 2_522_561_148, 2_672_560_440, 2_831_479_154, 2_999_847_666,
    3_178_227_890, 3_367_215_155, 3_567_440_188, 3_779_571_220, 4_004_316_221, 4_242_425_254,
];

/// A pitch is a note number (60 is middle C, 69 is A at 440) times 256.
pub const SEMITONE: i32 = 256;

/// How far a phase moves each sample at `pitch`.
pub fn step_of(pitch: i32) -> u32 {
    let pitch = pitch.clamp(0, 119 * SEMITONE);
    let (note, part) = (pitch / SEMITONE, (pitch % SEMITONE) as u64);
    let base = TOP[(note % 12) as usize] as u64;
    // 2^(x/12) for x below one, as 1 + x·ln + (x·ln)²/2, a twentieth of a cent off at worst.
    let a = (part * 248_055_132) >> 8; // times 2^32
    let up = a + ((a * a) >> 33);
    ((base + ((base * up) >> 32)) >> (9 - note / 12)) as u32
}

/// How often `x` can be halved, times 256. Within a twelfth of an octave.
pub fn log2(x: u32) -> i32 {
    let n = x.max(1).ilog2();
    let part = if n >= 8 { x >> (n - 8) } else { x.max(1) << (8 - n) } as i32 - 256;
    n as i32 * 256 + part
}

/// How loud a knob at 0..=100 is, times 65536. Off at 0, then 48 dB of range.
pub fn loudness(knob: u8) -> i32 {
    if knob == 0 { 0 } else { exp2(-(100 - knob.min(100) as i32) * 5243) }
}

/// Blocks of 16 samples (2 ms) for a time knob: 2 ms at 0, 8 seconds at 100. Times 256.
pub fn blocks(knob: u8) -> i32 { exp2(knob.min(100) as i32 * 7864) >> 8 }

/// What is left after one block of something that halves in `blocks` / 256 blocks. Times 2^30.
pub fn fade(blocks: i32) -> i32 { exp2(-((1 << 24) / blocks.max(16))) << 14 }

/// `a` times `b`, where `b` is a part of 2^30.
#[inline(always)]
pub fn mul30(a: i32, b: i32) -> i32 { ((a as i64 * b as i64) >> 30) as i32 }

/// Shapes the wavetable knows, in the order the knob goes through them.
pub const SHAPES: [&str; 7] = ["sine", "triangle", "saw", "square", "pulse", "organ", "voice"];

/// How many overtones each level of a wavetable keeps, and its length. Twice an
/// octave there is a duller one, so that nothing ever goes past 4 kHz.
const LEVELS: [(u32, u32); 12] =
    [(90, 9), (64, 9), (45, 9), (32, 9), (22, 8), (16, 8), (11, 8), (8, 7), (5, 7), (4, 7), (2, 7), (1, 7)];
/// The fastest a phase may move for each level: its last overtone at 3850 Hz, which
/// leaves a little room for a pitch that wobbles.
const FASTEST: [u32; 12] = {
    let mut f = [0; 12];
    let mut i = 0;
    while i < 12 {
        f[i] = 2_066_953_011 / LEVELS[i].0;
        i += 1;
    }
    f
};
const SHAPE_LEN: usize = 4 * 512 + 3 * 256 + 5 * 128;
const SINE_BITS: u32 = 10;

/// One more than a turn, so that a neighbour is always there.
const SINE_LEN: usize = (1 << SINE_BITS) + 1;

/// The tables, worked out beforehand by the formula in the tests below, which
/// check every number. They stay in flash: 50 KB less memory, and nothing to wait
/// for at the start.
static TABLES: [i16; SINE_LEN + SHAPES.len() * SHAPE_LEN] = {
    let bytes = include_bytes!("waves.bin");
    let mut all = [0; SINE_LEN + SHAPES.len() * SHAPE_LEN];
    assert!(bytes.len() == 2 * all.len());
    let mut i = 0;
    while i < all.len() {
        all[i] = i16::from_le_bytes([bytes[2 * i], bytes[2 * i + 1]]);
        i += 1;
    }
    all
};

pub struct Tables {
    sine: &'static [i16],
    waves: &'static [i16],
}

/// One level of one shape.
#[derive(Clone, Copy)]
pub struct Wave<'a> {
    pub table: &'a [i16],
    pub shift: u32,
}

impl Default for Tables {
    fn default() -> Self { Self::new() }
}

impl Tables {
    pub fn new() -> Self {
        let (sine, waves) = TABLES.split_at(SINE_LEN);
        Self { sine, waves }
    }

    /// Sine, 32767 at most.
    #[inline(always)]
    pub fn sin(&self, phase: u32) -> i32 {
        let i = (phase >> (32 - SINE_BITS)) as usize;
        let part = ((phase >> (32 - SINE_BITS - 15)) & 0x7fff) as i32;
        let (a, b) = (self.sine[i] as i32, self.sine[i + 1] as i32);
        a + (((b - a) * part) >> 15)
    }

    /// The same without looking between two entries: for metal, where nobody can tell.
    #[inline(always)]
    pub fn rough_sin(&self, phase: u32) -> i32 { self.sine[(phase >> (32 - SINE_BITS)) as usize] as i32 }

    /// The richest table of a shape that stays below half the sample rate.
    pub fn wave(&self, shape: usize, step: u32) -> Wave<'_> {
        let mut at = shape.min(SHAPES.len() - 1) * SHAPE_LEN;
        for (i, (_, bits)) in LEVELS.iter().enumerate() {
            let len = 1usize << bits;
            if step <= FASTEST[i] || i + 1 == LEVELS.len() {
                return Wave { table: &self.waves[at..at + len], shift: 32 - bits };
            }
            at += len;
        }
        unreachable!()
    }
}

impl Wave<'_> {
    #[inline(always)]
    pub fn at(&self, phase: u32) -> i32 {
        let i = (phase >> self.shift) as usize;
        let part = ((phase >> (self.shift - 15)) & 0x7fff) as i32;
        let mask = self.table.len() - 1;
        let (a, b) = (self.table[i & mask] as i32, self.table[(i + 1) & mask] as i32);
        a + (((b - a) * part) >> 15)
    }

    /// Between this and `other`, which has the same length; `mix` is a part of 128.
    #[inline(always)]
    pub fn between(&self, other: &Wave, mix: i32, phase: u32) -> i32 {
        let i = (phase >> self.shift) as usize;
        let part = ((phase >> (self.shift - 15)) & 0x7fff) as i32;
        let mask = self.table.len() - 1;
        let (i, j) = (i & mask, (i + 1) & mask);
        let two = &other.table[..=mask];
        let (a, b) = (self.table[i] as i32, two[i] as i32);
        let a = a + (((self.table[j] as i32 - a) * part) >> 15);
        let b = b + (((two[j] as i32 - b) * part) >> 15);
        a + (((b - a) * mix) >> 7)
    }
}

pub fn isqrt(n: u64) -> u64 {
    let mut r = 0u64;
    let mut bit = 1u64 << 62;
    let mut n = n;
    while bit > n {
        bit >>= 2;
    }
    while bit != 0 {
        if n >= r + bit {
            n -= r + bit;
            r = (r >> 1) + bit;
        } else {
            r >>= 1;
        }
        bit >>= 2;
    }
    r
}

/// Noise. The same start always gives the same noise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Self { Self(seed.wrapping_mul(2_654_435_769) | 1) }

    #[inline(always)]
    pub fn word(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// -32768..=32767
    #[inline(always)]
    pub fn sample(&mut self) -> i32 { (self.word() as i32) >> 16 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    #[test]
    fn sine_is_a_sine() {
        for i in 0..100_000u32 {
            let p = i.wrapping_mul(42_949_673);
            let want = (p as f64 / 4294967296.0 * core::f64::consts::TAU).sin();
            assert!((sin30(p) as f64 / 1073741824.0 - want).abs() < 2e-7, "{p}");
        }
    }

    #[test]
    fn powers_of_two() {
        for x in (-16 * 65536..14 * 65536).step_by(977) {
            let want = (x as f64 / 65536.0).exp2() * 65536.0;
            assert!((exp2(x) as f64 - want).abs() <= 1.0 + want * 3e-5, "{x} {} {want}", exp2(x));
        }
        assert_eq!(exp2(-20 * 65536), 0);
        assert!(exp2(i32::MAX) > 0);
    }

    /// The numbers behind every note, for every hundredth of a semitone.
    #[test]
    fn pitches_are_within_a_tenth_of_a_cent() {
        for p in 21 * 256..108 * 256 {
            let hz = step_of(p) as f64 / 4294967296.0 * 8000.0;
            let want = 440.0 * ((p as f64 / 256.0 - 69.0) / 12.0).exp2();
            assert!((1200.0 * (hz / want).log2()).abs() < 0.1, "{p}: {hz} {want}");
        }
    }

    #[test]
    fn knobs_go_one_way() {
        for k in 1..=100u8 {
            assert!(loudness(k) > loudness(k - 1));
            assert!(blocks(k) >= blocks(k - 1));
            assert!(fade(blocks(k)) >= fade(blocks(k - 1)));
        }
        assert_eq!((loudness(0), loudness(100)), (0, 65536));
        assert!(fade(blocks(100)) < 1 << 30);
    }

    /// Strength of overtone `h` in a shape, times 65536.
    fn overtone(shape: usize, h: u32) -> i32 {
        let odd = h % 2 == 1;
        let one = 65536 / h as i32;
        match shape {
            0 => (h == 1) as i32 * 65536,
            1 if odd => one / h as i32 * if h % 4 == 1 { 1 } else { -1 },
            2 => one,
            3 if odd => one,
            // A narrow pulse: every fifth overtone is missing.
            4 => ((sin30((h * 5) % 50 * (u32::MAX / 100)) as i64 * one as i64) >> 30) as i32,
            5 => match h {
                1 => 60000,
                2 => 52000,
                3 => 30000,
                4 => 34000,
                6 => 15000,
                8 => 18000,
                _ => 0,
            },
            // Humps around the third and the eighth overtone, like an open mouth.
            6 => {
                let hump = |at: i32, wide: i32, tall: i32| tall * wide / (wide + (h as i32 - at) * (h as i32 - at));
                hump(1, 2, 30000) + hump(4, 3, 52000) + hump(9, 4, 26000) + one / 8
            }
            _ => 0,
        }
    }

    /// Every number in the file is what the formula says. To make the file again:
    /// `WAVES=1 cargo test --lib tables_are`.
    #[test]
    fn tables_are_worked_out_right() {
        let n = 1usize << SINE_BITS;
        let sine: Vec<i16> = (0..=n).map(|i| (sin30((i << (32 - SINE_BITS)) as u32) / 32770) as i16).collect();
        let mut waves = Vec::with_capacity(SHAPES.len() * SHAPE_LEN);
        let mut sum = alloc::vec![0i64; 512];
        let fine: Vec<i32> = (0..512u32).map(|i| sin30(i << 23)).collect();
        for shape in 0..SHAPES.len() {
            for (most, bits) in LEVELS {
                // The same power in every shape and level.
                let power: i64 = (1..=most).map(|h| (overtone(shape, h) as i64).pow(2) >> 16).sum();
                let level = isqrt((power as u64) << 16) as i64;
                let len = 1usize << bits;
                sum[..len].fill(0);
                for h in 1..=most {
                    let strong = overtone(shape, h) as i64;
                    if strong != 0 {
                        for (i, s) in sum[..len].iter_mut().enumerate() {
                            *s += (fine[((i as u32 * h) as usize % len) << (9 - bits)] as i64 * strong) >> 16;
                        }
                    }
                }
                waves.extend(sum[..len].iter().map(|s| ((s * 13000 / level) >> 14).clamp(-32767, 32767) as i16));
            }
        }
        let all: Vec<i16> = sine.into_iter().chain(waves).collect();
        if std::env::var("WAVES").is_ok() {
            std::fs::write("src/waves.bin", all.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap();
        }
        assert!(all == TABLES);
    }

    /// No table holds anything above the overtone it promises.
    #[test]
    fn tables_keep_to_their_overtones() {
        let t = Tables::new();
        for shape in 0..SHAPES.len() {
            let mut at = shape * SHAPE_LEN;
            for (most, bits) in LEVELS {
                let len = 1usize << bits;
                let w = &t.waves[at..at + len];
                at += len;
                assert!(w.iter().any(|v| v.abs() > 5000), "{shape} {most} is too quiet");
                assert!(w.iter().all(|v| v.abs() < 32767), "{shape} {most} is cut off");
                for h in most as usize + 1..len / 2 {
                    let (mut re, mut im) = (0.0, 0.0);
                    for (i, v) in w.iter().enumerate() {
                        let a = (i * h % len) as f64 / len as f64 * core::f64::consts::TAU;
                        re += *v as f64 * a.cos();
                        im += *v as f64 * a.sin();
                    }
                    let strong = (re * re + im * im).sqrt() * 2.0 / len as f64;
                    assert!(strong < 1.5, "{shape} level {most}, overtone {h}: {strong}");
                }
            }
        }
        assert_eq!(t.waves.len(), SHAPES.len() * SHAPE_LEN);
    }
}
