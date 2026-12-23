//! Measuring sound. Floating point is fine here: this is the ruler, not the music.
#![allow(dead_code)]
use std::f64::consts::TAU;

use studio_core::engine::{Engine, From};
use studio_core::math::Tables;
use studio_core::song::*;
use studio_core::voice::{Note, Voice, BLOCK, NOTES};

pub struct Lab {
    pub tables: Tables,
}

impl Lab {
    pub fn new() -> Self { Lab { tables: Tables::new() } }

    /// One voice, `on` blocks held, `len` samples in all.
    pub fn play(&self, patch: &Patch, note: Note, len: usize) -> Vec<i32> {
        let mut v = Voice::new(NOTES);
        v.start(&note, patch, 3);
        self.go_on(&mut v, patch, len)
    }

    pub fn go_on(&self, v: &mut Voice, patch: &Patch, len: usize) -> Vec<i32> {
        let mut out = vec![];
        while out.len() < len {
            let mut b = [0; BLOCK];
            v.block(patch, None, &self.tables, &mut b);
            out.extend(b);
        }
        out
    }
}

pub fn note(n: u8, ms: u32) -> Note {
    Note { pitch: pitch(n), above: &[0], loud: 100, blocks: ms / 2, slide: false, held: [FREE; HELD] }
}

pub fn hz(n: f64) -> f64 { 440.0 * ((n - 69.0) / 12.0).exp2() }

/// Strength and angle of one frequency in a stretch of sound, with a window that hides its neighbours.
pub fn probe(x: &[i32], hz: f64) -> (f64, f64) {
    let n = x.len() as f64;
    let (mut re, mut im, mut all) = (0.0, 0.0, 0.0);
    for (i, v) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (TAU * i as f64 / n).cos();
        let a = TAU * hz * i as f64 / 8000.0;
        re += *v as f64 * w * a.cos();
        im -= *v as f64 * w * a.sin();
        all += w;
    }
    (2.0 * (re * re + im * im).sqrt() / all, im.atan2(re))
}

/// The frequency near `near`, from how its angle moves between two stretches.
pub fn measure(x: &[i32], near: f64) -> f64 {
    let n = x.len() * 2 / 3;
    let gap = x.len() - n;
    let (a, b) = (probe(&x[..n], near).1, probe(&x[gap..], near).1);
    let want = TAU * near * gap as f64 / 8000.0;
    let off = (b - a - want + TAU * 1000.0 * 10.0 + std::f64::consts::PI).rem_euclid(TAU) - std::f64::consts::PI;
    near + off / TAU / (gap as f64 / 8000.0)
}

/// Power at each of len/2 frequencies, windowed (four-term, 92 dB down).
pub fn spectrum(x: &[f64]) -> Vec<f64> {
    let n = x.len();
    assert!(n.is_power_of_two());
    let mut a: Vec<(f64, f64)> = x
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let t = TAU * i as f64 / n as f64;
            (v * (0.35875 - 0.48829 * t.cos() + 0.14128 * (2.0 * t).cos() - 0.01168 * (3.0 * t).cos()), 0.0)
        })
        .collect();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            a.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        for s in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (sin, cos) = (-TAU * k as f64 / len as f64).sin_cos();
                let (p, q) = (a[s + k], a[s + k + len / 2]);
                let r = (q.0 * cos - q.1 * sin, q.0 * sin + q.1 * cos);
                a[s + k] = (p.0 + r.0, p.1 + r.1);
                a[s + k + len / 2] = (p.0 - r.0, p.1 - r.1);
            }
        }
        len *= 2;
    }
    a[..n / 2].iter().map(|(r, i)| r * r + i * i).collect()
}

pub fn db(power: f64) -> f64 { 10.0 * power.max(1e-12).log10() }

pub fn render(song: &Song, from: From, seconds: f64) -> Vec<i16> {
    let mut e = Engine::new(song);
    e.play(from);
    let mut out = vec![0; (seconds * 8000.0) as usize];
    e.render(&mut out);
    out
}

pub fn checksum(x: &[i16]) -> u32 { x.iter().fold(0x811c_9dc5, |h: u32, v| (h ^ *v as u16 as u32).wrapping_mul(0x0100_0193).rotate_left(3)) }

/// Whole numbers that look like chance, the same every time.
pub struct Dice(pub u64);

impl Dice {
    pub fn below(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) % n as u64) as u32
    }

    pub fn up_to(&mut self, n: usize) -> usize { self.below(n as u32) as usize }
}

/// Any song at all, sensible or not.
pub fn wild(d: &mut Dice) -> Song {
    let mut s = Song::blank("wild");
    let h = &mut s.head;
    h.tempo = 50 + d.below(151) as u8;
    h.swing = d.below(101) as u8;
    (h.root, h.scale) = (d.below(12) as u8, d.below(8) as u8);
    (h.duck, h.echo, h.again) = (d.below(101) as u8, d.below(6) as u8, d.below(101) as u8);
    (h.room, h.tape) = ([0, d.below(101) as u8][d.below(2) as usize], [0, d.below(101) as u8][d.below(2) as usize]);
    for p in &mut h.patches {
        p.machine = Machine::ALL[d.below(9) as usize];
        p.knobs.iter_mut().for_each(|k| *k = [0, 100, d.below(101) as u8, d.below(101) as u8][d.below(4) as usize]);
    }
    h.row_count = 1 + d.below(32) as u8;
    for r in &mut h.rows[..h.row_count as usize] {
        *r = Row { pattern: d.below(16) as u8, times: 1 + d.below(4) as u8, mutes: d.below(256) as u8 & d.below(256) as u8, shift: d.below(25) as i8 - 12, section: d.below(10) as u8 };
    }
    for p in &mut s.patterns {
        for st in p.tracks.iter_mut().flatten() {
            if d.below(3) == 0 {
                *st = Step {
                    note: LOW + d.below((HIGH - LOW + 1) as u32) as u8,
                    loud: 1 + d.below(100) as u8,
                    long: 1 + d.below(64) as u8,
                    chord: d.below(14) as u8,
                    roll: 1 + d.below(4) as u8,
                    slide: d.below(4) == 0,
                    held: [FREE; HELD],
                };
                for _ in 0..d.below(4) {
                    st.hold(d.below(16) as usize, d.below(101) as u8);
                }
            }
        }
    }
    s
}
