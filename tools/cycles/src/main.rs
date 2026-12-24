//! Counts what [`studio_core::engine::Engine::render`] costs on the device's kind
//! of processor, a 32-bit RISC-V with multiply and short instructions, by running
//! it there one instruction at a time.
//!
//! The device runs at 100 MHz: 12,500 cycles for each of the 8000 samples a second.
//! Costs are those of the VexRiscv in a Precursor, near enough: one cycle for most
//! things, two for a load, three for a jump taken, 34 for a division. What the
//! memory adds when the caches miss is NOT counted: only a real device can say.
use std::process::exit;

const BASE: u32 = 0x8000_0000;
const SIZE: usize = 0x80_0000;

struct Machine {
    x: [u32; 32],
    pc: u32,
    mem: Vec<u8>,
    instructions: u64,
    cycles: u64,
}

impl Machine {
    fn load(&self, at: u32, n: usize) -> u32 {
        let i = at.wrapping_sub(BASE) as usize;
        let Some(b) = self.mem.get(i..i + n) else {
            eprintln!("read outside memory: {at:#x} at pc {:#x}", self.pc);
            exit(1)
        };
        b.iter().rev().fold(0, |v, b| v << 8 | *b as u32)
    }

    fn store(&mut self, at: u32, n: usize, v: u32) {
        let i = at.wrapping_sub(BASE) as usize;
        self.mem[i..i + n].copy_from_slice(&v.to_le_bytes()[..n]);
    }

    fn set(&mut self, r: u32, v: u32) {
        if r != 0 {
            self.x[r as usize] = v;
        }
    }

    /// One instruction. True if it was a call to us.
    fn step(&mut self) -> bool {
        let low = self.load(self.pc, 2);
        let (word, len) = if low & 3 == 3 { (self.load(self.pc, 4), 4) } else { (long(low), 2) };
        self.instructions += 1;
        self.cycles += 1;
        let (rd, f3, r1, r2, f7) = (word >> 7 & 31, word >> 12 & 7, word >> 15 & 31, word >> 20 & 31, word >> 25);
        let (a, b) = (self.x[r1 as usize], self.x[r2 as usize]);
        let imm = (word as i32 >> 20) as u32;
        let mut next = self.pc.wrapping_add(len);
        match word & 127 {
            0x37 => self.set(rd, word & 0xffff_f000),
            0x17 => self.set(rd, self.pc.wrapping_add(word & 0xffff_f000)),
            0x6f => {
                let off = (word as i32 >> 31 << 20) as u32 | word & 0xff000 | (word >> 20 & 1) << 11 | (word >> 21 & 0x3ff) << 1;
                self.set(rd, next);
                next = self.pc.wrapping_add(off);
                self.cycles += 2;
            }
            0x67 => {
                self.set(rd, next);
                next = a.wrapping_add(imm) & !1;
                self.cycles += 2;
            }
            0x63 => {
                let yes = match f3 {
                    0 => a == b,
                    1 => a != b,
                    4 => (a as i32) < b as i32,
                    5 => a as i32 >= b as i32,
                    6 => a < b,
                    _ => a >= b,
                };
                if yes {
                    let off = (word as i32 >> 31 << 12) as u32 | (word >> 7 & 1) << 11 | (word >> 25 & 63) << 5 | (word >> 8 & 15) << 1;
                    next = self.pc.wrapping_add(off);
                    self.cycles += 2;
                }
            }
            0x03 => {
                let at = a.wrapping_add(imm);
                let v = match f3 {
                    0 => self.load(at, 1) as i8 as u32,
                    1 => self.load(at, 2) as i16 as u32,
                    2 => self.load(at, 4),
                    4 => self.load(at, 1),
                    _ => self.load(at, 2),
                };
                self.set(rd, v);
                self.cycles += 1;
            }
            0x23 => {
                let off = (word as i32 >> 25 << 5) as u32 | rd;
                self.store(a.wrapping_add(off), 1 << f3, b);
            }
            0x13 => {
                let v = match f3 {
                    0 => a.wrapping_add(imm),
                    1 => a << (r2 & 31),
                    2 => ((a as i32) < imm as i32) as u32,
                    3 => (a < imm) as u32,
                    4 => a ^ imm,
                    5 if f7 & 32 != 0 => (a as i32 >> r2) as u32,
                    5 => a >> r2,
                    6 => a | imm,
                    _ => a & imm,
                };
                self.set(rd, v);
            }
            0x33 if f7 == 1 => {
                let (sa, sb) = (a as i32 as i64, b as i32 as i64);
                let v = match f3 {
                    0 => a.wrapping_mul(b),
                    1 => (sa * sb >> 32) as u32,
                    2 => (sa * b as i64 >> 32) as u32,
                    3 => (a as u64 * b as u64 >> 32) as u32,
                    4 => if b == 0 { !0 } else { (a as i32).wrapping_div(b as i32) as u32 },
                    5 => a.checked_div(b).unwrap_or(!0),
                    6 => if b == 0 { a } else { (a as i32).wrapping_rem(b as i32) as u32 },
                    _ => if b == 0 { a } else { a % b },
                };
                if f3 >= 4 {
                    self.cycles += 33;
                }
                self.set(rd, v);
            }
            0x33 => {
                let v = match (f3, f7) {
                    (0, 0) => a.wrapping_add(b),
                    (0, _) => a.wrapping_sub(b),
                    (1, _) => a << (b & 31),
                    (2, _) => ((a as i32) < b as i32) as u32,
                    (3, _) => (a < b) as u32,
                    (4, _) => a ^ b,
                    (5, 0) => a >> (b & 31),
                    (5, _) => (a as i32 >> (b & 31)) as u32,
                    (6, _) => a | b,
                    _ => a & b,
                };
                self.set(rd, v);
            }
            0x0f => {}
            // Counting who shares a recording. One core, so nobody comes between.
            0x2f => {
                let old = self.load(a, 4);
                match f7 >> 2 {
                    0 => self.store(a, 4, old.wrapping_add(b)),
                    1 | 3 => self.store(a, 4, b),
                    _ => {}
                }
                self.set(rd, if f7 >> 2 == 3 { 0 } else { old });
                self.cycles += 3;
            }
            0x73 => {
                self.pc = next;
                return true;
            }
            _ => {
                eprintln!("don't know {word:#010x} at {:#x}", self.pc);
                exit(1)
            }
        }
        self.pc = next;
        false
    }
}

/// A short instruction written out in full.
fn long(c: u32) -> u32 {
    let bits = |hi: u32, lo: u32| c >> lo & ((1 << (hi - lo + 1)) - 1);
    let sign = |v: u32, n: u32| ((v << (32 - n)) as i32 >> (32 - n)) as u32;
    let i = |op: u32, f3: u32, rd: u32, r1: u32, imm: u32| (imm & 0xfff) << 20 | r1 << 15 | f3 << 12 | rd << 7 | op;
    let s = |f3: u32, r1: u32, r2: u32, imm: u32| (imm >> 5 & 127) << 25 | r2 << 20 | r1 << 15 | f3 << 12 | (imm & 31) << 7 | 0x23;
    let r = |f7: u32, f3: u32, rd: u32, r1: u32, r2: u32| f7 << 25 | r2 << 20 | r1 << 15 | f3 << 12 | rd << 7 | 0x33;
    let j = |rd: u32, off: u32| (off >> 20 & 1) << 31 | (off >> 1 & 0x3ff) << 21 | (off >> 11 & 1) << 20 | off & 0xff000 | rd << 7 | 0x6f;
    let b = |f3: u32, r1: u32, off: u32| {
        (off >> 12 & 1) << 31 | (off >> 5 & 63) << 25 | r1 << 15 | f3 << 12 | (off >> 1 & 15) << 8 | (off >> 11 & 1) << 7 | 0x63
    };
    let (rd, r2) = (bits(11, 7), bits(6, 2));
    let (d, e) = (bits(4, 2) + 8, bits(9, 7) + 8);
    let imm6 = sign(bits(12, 12) << 5 | r2, 6);
    let word_at = bits(12, 10) << 3 | bits(6, 6) << 2 | bits(5, 5) << 6;
    let jump = sign(
        bits(12, 12) << 11 | bits(11, 11) << 4 | bits(10, 9) << 8 | bits(8, 8) << 10 | bits(7, 7) << 6 | bits(6, 6) << 7 | bits(5, 3) << 1 | bits(2, 2) << 5,
        12,
    );
    let branch = sign(bits(12, 12) << 8 | bits(11, 10) << 3 | bits(6, 5) << 6 | bits(4, 3) << 1 | bits(2, 2) << 5, 9);
    match (c & 3, bits(15, 13)) {
        (0, 0) => i(0x13, 0, d, 2, bits(12, 11) << 4 | bits(10, 7) << 6 | bits(6, 6) << 2 | bits(5, 5) << 3),
        (0, 2) => i(0x03, 2, d, e, word_at),
        (0, 6) => s(2, e, d, word_at),
        (1, 0) => i(0x13, 0, rd, rd, imm6),
        (1, 1) => j(1, jump),
        (1, 2) => i(0x13, 0, rd, 0, imm6),
        (1, 3) if rd == 2 => {
            let v = bits(12, 12) << 9 | bits(6, 6) << 4 | bits(5, 5) << 6 | bits(4, 3) << 7 | bits(2, 2) << 5;
            i(0x13, 0, 2, 2, sign(v, 10))
        }
        (1, 3) => imm6 << 12 | rd << 7 | 0x37,
        (1, 4) => match (bits(11, 10), bits(12, 12), bits(6, 5)) {
            (0, ..) => i(0x13, 5, e, e, r2),
            (1, ..) => i(0x13, 5, e, e, r2 | 0x400),
            (2, ..) => i(0x13, 7, e, e, imm6),
            (_, 0, 0) => r(0x20, 0, e, e, d),
            (_, 0, 1) => r(0, 4, e, e, d),
            (_, 0, 2) => r(0, 6, e, e, d),
            (_, 0, _) => r(0, 7, e, e, d),
            _ => 0,
        },
        (1, 5) => j(0, jump),
        (1, 6) => b(0, e, branch),
        (1, 7) => b(1, e, branch),
        (2, 0) => i(0x13, 1, rd, rd, r2),
        (2, 2) => i(0x03, 2, rd, 2, bits(12, 12) << 5 | bits(6, 4) << 2 | bits(3, 2) << 6),
        (2, 4) => match (bits(12, 12), rd, r2) {
            (0, _, 0) => i(0x67, 0, 0, rd, 0),
            (0, ..) => r(0, 0, rd, 0, r2),
            (_, 0, 0) => 0x0010_0073,
            (_, _, 0) => i(0x67, 0, 1, rd, 0),
            _ => r(0, 0, rd, rd, r2),
        },
        (2, 6) => s(2, 2, r2, bits(12, 9) << 2 | bits(8, 7) << 6),
        _ => 0,
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("which program?");
    let elf = std::fs::read(path).expect("can't read it");
    let u32_at = |i: usize| u32::from_le_bytes(elf[i..i + 4].try_into().unwrap());
    let u16_at = |i: usize| u16::from_le_bytes(elf[i..i + 2].try_into().unwrap()) as usize;
    let mut m = Machine { x: [0; 32], pc: u32_at(24), mem: vec![0; SIZE], instructions: 0, cycles: 0 };
    for p in 0..u16_at(44) {
        let h = u32_at(28) as usize + p * u16_at(42);
        if u32_at(h) == 1 {
            let (from, to, n) = (u32_at(h + 4) as usize, (u32_at(h + 8) - BASE) as usize, u32_at(h + 16) as usize);
            m.mem[to..to + n].copy_from_slice(&elf[from..from + n]);
        }
    }
    const NAMES: [&str; 20] = [
        "Night bus", "Glass stairs", "Tin robots", "Low tide", "Market day", "Last train", "Paper boats", "Corner shop", "Kite weather", "Second helping", "eight Drums", "eight Skins", "eight Noises",
        "eight Waves", "eight Organs", "eight Voices", "eight Bells", "eight Strings", "eight Guitars", "eight Tapes",
    ];
    println!("cycles a sample                 mean   most (in one block of 256)");
    let (mut which, mut start, mut blocks) = (0, (0, 0), vec![]);
    loop {
        if !m.step() {
            continue;
        }
        match m.x[10] {
            1 => {
                which = m.x[11] as usize;
                start = (m.instructions, m.cycles);
            }
            2 => println!("{:16} starts in {:3} ms, {:3} KB", NAMES[which], (m.cycles - start.1) / 100_000, m.x[11] / 1024),
            3 => start = (m.instructions, m.cycles),
            4 => {
                blocks.push(((m.instructions - start.0) as f64 / 256.0, (m.cycles - start.1) as f64 / 256.0));
                if blocks.len() == 125 {
                    let mean = |f: fn(&(f64, f64)) -> f64| blocks.iter().map(f).sum::<f64>() / 125.0;
                    let most = |f: fn(&(f64, f64)) -> f64| blocks.iter().map(f).fold(0.0, f64::max);
                    println!("{:28} {:7.0} {:6.0}   instructions {:5.0} {:5.0}", "", mean(|b| b.1), most(|b| b.1), mean(|b| b.0), most(|b| b.0));
                    blocks.clear();
                }
            }
            0 => return,
            _ => {
                eprintln!("the engine panicked");
                exit(1)
            }
        }
    }
}
