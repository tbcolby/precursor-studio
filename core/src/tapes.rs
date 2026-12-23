//! Six recordings that come with Studio, for places without a microphone. Nobody
//! ever recorded them: a throat, a mouth, a cup and a roof, each worked out.

use alloc::vec::Vec;

use crate::math::{exp2, mul30, sin30, step_of, Noise, SEMITONE};
use crate::song::pitch;
use crate::tape::{pack, Tape};
use crate::voice::{Bend, Filter, Kind};

pub const NAMES: [&str; 6] = ["Aah", "Boots and cats", "Whistle", "Coffee cup", "Small choir", "Rain on tin"];

/// What each is good for.
pub const ABOUT: [&str; 6] = [
    "One long sung note. Loop it.",
    "A beat, made with the mouth. Slice it.",
    "Two notes, whistled.",
    "One tap with a spoon.",
    "Three people on one note. Loop it.",
    "Drops on a roof. Slice it, or let it run.",
];

/// The Slices and Way knobs that show it best.
pub const SUITS: [(u8, u8); 6] = [(0, 66), (100, 0), (0, 33), (0, 0), (0, 66), (100, 0)];

pub fn given(i: usize) -> Tape {
    let data = match i {
        0 => voices(&[(57, 0)], [(700, 100), (1150, 45), (2600, 30)], 11_000),
        1 => mouth(),
        2 => whistle(),
        3 => cup(),
        4 => voices(&[(52, 5), (52, -14), (64, 3)], [(480, 100), (850, 60), (2500, 14)], 12_000),
        _ => rain(),
    };
    Tape::new(NAMES[i.min(NAMES.len() - 1)], data)
}

/// The filter place for so many hertz.
fn hertz(f: u32) -> i32 {
    let step = ((f as u64) << 32) / 8000;
    (24..106).map(|n| n * SEMITONE).find(|p| step_of(*p) as u64 >= step).unwrap_or(105 * SEMITONE)
}

/// Halves every `half` samples, from 2^15.
fn fading(i: u32, half: u32) -> i32 { exp2(-((i as i64 * 65536 / half.max(1) as i64).min(15 << 16) as i32)) >> 1 }

/// Up in `up` samples, down in the last `down`. Of 2^15.
fn arch(i: u32, len: u32, up: u32, down: u32) -> i32 {
    let a = (i << 15) / up;
    let b = ((len - i) << 15) / down;
    a.min(b).min(1 << 15) as i32
}

/// Throats: a buzz of short pushes, some air, and a mouth that lets three
/// regions through. Each singer slides up to the note and wavers a little.
fn voices(who: &[(u8, i32)], mouth: [(u32, i32); 3], len: u32) -> Vec<u8> {
    let mut sum = alloc::vec![0i32; len as usize];
    for (n, (note, off)) in who.iter().enumerate() {
        let mut noise = Noise::new(77 + n as u32);
        let mut shape = mouth.map(|(f, loud)| (Filter::default(), Bend::new(hertz(f + n as u32 * 17), 93), loud));
        let (mut phase, mut waver, mut soft, mut drift) = (0u32, 0u32, 0, 0);
        for i in 0..len {
            // Two octaves of slowness: the waver comes late and small, chance pulls a bit.
            waver = waver.wrapping_add(2_900_000 + n as u32 * 170_000);
            drift += (noise.sample() - drift) >> 11;
            let come = (i as i32 / 40).min(100);
            let bent = (mul30(sin30(waver), 40) * come) / 100 - 300 * fading(i, 260) / 32768 + drift / 160;
            let step = step_of(pitch(*note) + off + bent);
            phase = phase.wrapping_add(step);
            // A push: open for a good half of the turn, shut fast.
            let open = phase >> 16;
            let push = if open < 38_000 { mul30(sin30((open as u64 * 0x8000_0000 / 38_000) as u32), 16_000) } else { -4_000 };
            let turn = push - soft;
            soft = push;
            let x = turn * 5 + noise.sample() / 40;
            let mut y = 0;
            for (f, b, loud) in &mut shape {
                y += f.run(x, b).1 * *loud / 24;
            }
            sum[i as usize] += ((y as i64 * arch(i, len, 700, 1500) as i64) >> 15) as i32 / who.len() as i32;
        }
    }
    squeeze(sum)
}

/// Boots and cats: B, Ts, K, Ts, B B, K, Ts.
fn mouth() -> Vec<u8> {
    const STEP: u32 = 2300;
    let mut out = alloc::vec![0i32; STEP as usize * 8];
    let mut noise = Noise::new(5);
    // Never quite on time.
    for (at, late, what) in [(0, 0, 'b'), (1, 90, 't'), (2, 30, 'k'), (3, 110, 't'), (4, 40, 'b'), (5, 60, 'b'), (6, 0, 'k'), (7, 70, 't')] {
        let from = at * STEP + late;
        let mut f = Filter::default();
        let mut phase = 0u32;
        let (kind, place, peak) = match what {
            'b' => (Kind::Low, hertz(700), 20),
            't' => (Kind::High, hertz(2700), 40),
            _ => (Kind::Band, hertz(1500), 55),
        };
        let bend = Bend::new(place, peak);
        for i in 0..STEP - 200 {
            let n = noise.sample();
            let x = match what {
                'b' => {
                    phase = phase.wrapping_add(step_of(pitch(36) + 14 * SEMITONE * fading(i, 220) / 32768));
                    ((mul30(sin30(phase), 26_000) * fading(i, 520)) >> 15) + ((n * fading(i, 40)) >> 16)
                }
                't' => (n * ((fading(i, 260) + fading(i, 30)) >> 1)) >> 15,
                // The tongue lets go twice.
                _ => (n * (fading(i, 60) + if i > 140 { fading(i - 140, 330) } else { 0 })) >> 15,
            };
            let (low, band, high) = f.run(x, &bend);
            out[(from + i) as usize % (8 * STEP as usize)] += match kind {
                Kind::Low => low,
                Kind::Band => band * 2,
                Kind::High => high * 2,
            };
        }
    }
    squeeze(out)
}

fn whistle() -> Vec<u8> {
    const LEN: u32 = 9000;
    let mut noise = Noise::new(9);
    let (mut f, b) = (Filter::default(), Bend::new(hertz(1400), 70));
    let (mut phase, mut waver) = (0u32, 0u32);
    let mut at = pitch(76);
    squeeze(
        (0..LEN)
            .map(|i| {
                let to = if i < 3600 { pitch(76) } else { pitch(81) };
                at += (to - at) / 180 + (to - at).signum();
                waver = waver.wrapping_add(3_100_000);
                let bent = if i > 5200 { mul30(sin30(waver), 45) } else { 0 } - 200 * fading(i, 200) / 32768;
                phase = phase.wrapping_add(step_of(at + bent));
                let breath = f.run(noise.sample(), &b).1 / 5;
                ((mul30(sin30(phase), 20_000) + breath) * (arch(i, LEN, 260, 1400) >> 4)) >> 11
            })
            .collect(),
    )
}

/// A cup rings in pairs of tones that beat against each other.
fn cup() -> Vec<u8> {
    const LEN: u32 = 6400;
    const RINGS: [(u32, i32, u32); 6] = [(1187, 9000, 1500), (1193, 3000, 1700), (2519, 6500, 800), (2533, 2500, 900), (3391, 6000, 420), (610, 5000, 130)];
    let mut noise = Noise::new(3);
    squeeze(
        (0..LEN)
            .map(|i| {
                let ring: i32 = RINGS.iter().map(|(f, loud, half)| (mul30(sin30(((*f as u64 * i as u64) << 32).wrapping_div(8000) as u32), *loud) * fading(i, *half)) >> 15).sum();
                let tap = (noise.sample() * fading(i, 25)) >> 16;
                (((ring + tap) as i64 * arch(i, LEN, 4, 1000) as i64) >> 15) as i32
            })
            .collect(),
    )
}

fn rain() -> Vec<u8> {
    const LEN: usize = 14_000;
    let mut out = alloc::vec![0i32; LEN];
    let mut noise = Noise::new(21);
    let mut chance = move |n: u32| ((noise.sample() + 32768).max(0) as u32 >> 2) * n / 16384;
    let mut at = 0;
    while at < LEN {
        let (f, loud, half) = (700 + chance(2600), 2000 + chance(100) as i32 * chance(100) as i32 * 2, 60 + chance(260));
        for i in 0..(half * 9).min((LEN - at) as u32) {
            let x = mul30(sin30((((f + 500 * fading(i, 40) as u32 / 32768) as u64 * i as u64) << 32).wrapping_div(8000) as u32), loud);
            out[at + i as usize] += (x * (fading(i, half) >> 3)) >> 12;
        }
        at += 160 + chance(1500) as usize;
    }
    let mut hush = Noise::new(8);
    let (mut f, b) = (Filter::default(), Bend::new(hertz(2200), 30));
    for (i, x) in out.iter_mut().enumerate() {
        *x += f.run(hush.sample(), &b).1 / 26;
        *x = ((*x as i64 * arch(i as u32, LEN as u32, 60, 500) as i64) >> 15) as i32;
    }
    squeeze(out)
}

/// Into eight bits, as loud as they can hold.
fn squeeze(x: Vec<i32>) -> Vec<u8> {
    let peak = x.iter().map(|v| v.abs()).max().unwrap_or(1).max(1);
    x.into_iter().map(|v| pack((v as i64 * 30_000 / peak as i64) as i32)).collect()
}
