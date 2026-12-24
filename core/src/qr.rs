//! Square codes that a phone can read: the letters-and-digits kind, up to 101
//! dots wide, with the lightest repair (a screen has no scratches).

use alloc::vec;
use alloc::vec::Vec;

/// The largest made here: 3 dots to a square on a screen 336 wide.
pub const LARGEST: usize = 21;
/// Repair bytes to a block, and blocks, for each size from 1 on.
const REPAIR: [usize; LARGEST] = [7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28];
const BLOCKS: [usize; LARGEST] = [1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8];
const SIGNS: &[u8; 45] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";

/// A finished code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Qr {
    pub wide: usize,
    dark: Vec<bool>,
}

/// Bytes in a code, repair included.
fn bytes_in(size: usize) -> usize {
    let mut dots = (16 * size + 128) * size + 64;
    if size >= 2 {
        let n = size / 7 + 2;
        dots -= (25 * n - 10) * n - 55;
        if size >= 7 {
            dots -= 36;
        }
    }
    dots / 8
}

/// Signs that fit.
pub const fn room(size: usize) -> usize {
    // The same sums as above, before anything runs.
    let mut dots = (16 * size + 128) * size + 64;
    if size >= 2 {
        let n = size / 7 + 2;
        dots -= (25 * n - 10) * n - 55;
        if size >= 7 {
            dots -= 36;
        }
    }
    let bits = 8 * (dots / 8 - REPAIR[size - 1] * BLOCKS[size - 1]) - 4 - count_bits(size);
    bits / 11 * 2 + (bits % 11 >= 6) as usize
}

const fn count_bits(size: usize) -> usize { if size < 10 { 9 } else { 11 } }

/// Multiply in the field of 256 the code counts in.
fn times(a: u8, b: u8) -> u8 {
    let mut z = 0u8;
    for i in (0..8).rev() {
        z = (z << 1) ^ ((z >> 7) * 0x1d);
        z ^= (b >> i & 1) * a;
    }
    z
}

/// The repair bytes of a block.
fn repair(data: &[u8], n: usize) -> Vec<u8> {
    let mut by = vec![0; n];
    by[n - 1] = 1;
    let mut root = 1;
    for _ in 0..n {
        for j in 0..n {
            by[j] = times(by[j], root);
            if j + 1 < n {
                by[j] ^= by[j + 1];
            }
        }
        root = times(root, 2);
    }
    let mut left = vec![0; n];
    for b in data {
        let f = b ^ left.remove(0);
        left.push(0);
        left.iter_mut().zip(&by).for_each(|(l, g)| *l ^= times(*g, f));
    }
    left
}

/// The smallest code that holds the text. None if it has signs that don't fit in,
/// or too many.
pub fn code(text: &str) -> Option<Qr> {
    // One at a time: each takes ten thousand bytes.
    let mut best = code_with(text, 0)?;
    let mut least = best.ugly();
    for mask in 1..8 {
        let q = code_with(text, mask)?;
        let n = q.ugly();
        if n < least {
            (best, least) = (q, n);
        }
    }
    Some(best)
}

/// With one of the eight patterns that keep it from having large plain parts.
pub fn code_with(text: &str, mask: u8) -> Option<Qr> {
    let size = (1..=LARGEST).find(|s| room(*s) >= text.len())?;
    // The text, two signs in eleven bits.
    let mut bits: Vec<bool> = Vec::new();
    let mut put = |n: usize, long: usize| bits.extend((0..long).rev().map(|i| n >> i & 1 == 1));
    put(2, 4);
    put(text.len(), count_bits(size));
    for two in text.as_bytes().chunks(2) {
        let at = |c: u8| SIGNS.iter().position(|s| *s == c);
        match two {
            [a, b] => put(at(*a)? * 45 + at(*b)?, 11),
            _ => put(at(two[0])?, 6),
        }
    }
    let (n, each) = (BLOCKS[size - 1], REPAIR[size - 1]);
    let all = bytes_in(size);
    let most = all - n * each;
    let end = (bits.len() + 4).min(most * 8).next_multiple_of(8);
    bits.resize(end, false);
    let mut data: Vec<u8> = bits.chunks(8).map(|b| b.iter().fold(0, |n, b| n << 1 | *b as u8)).collect();
    let filled = data.len();
    data.extend((filled..most).map(|i| if (i - filled) % 2 == 0 { 0xec } else { 0x11 }));
    // In blocks, the last ones a byte longer; then the first byte of each, and so on.
    let (short, long) = (most / n, most % n);
    let mut blocks = Vec::new();
    let mut rest = &data[..];
    for i in 0..n {
        let (b, r) = rest.split_at(short + (i >= n - long) as usize);
        blocks.push((b, repair(b, each)));
        rest = r;
    }
    let mut out = Vec::with_capacity(all);
    out.extend((0..=short).flat_map(|i| blocks.iter().filter_map(move |b| b.0.get(i))));
    out.extend((0..each).flat_map(|i| blocks.iter().map(move |b| b.1[i])));

    let mut q = Drawing::new(size);
    q.signs(mask);
    q.data(&out, mask);
    Some(Qr { wide: q.wide, dark: q.dark })
}

struct Drawing {
    size: usize,
    wide: usize,
    dark: Vec<bool>,
    /// Belongs to the frame, not to the text.
    fixed: Vec<bool>,
}

impl Drawing {
    fn new(size: usize) -> Self {
        let wide = 17 + 4 * size;
        Drawing { size, wide, dark: vec![false; wide * wide], fixed: vec![false; wide * wide] }
    }

    fn put(&mut self, x: usize, y: usize, dark: bool) {
        (self.dark[y * self.wide + x], self.fixed[y * self.wide + x]) = (dark, true);
    }

    fn signs(&mut self, mask: u8) {
        let w = self.wide;
        for i in 0..w {
            self.put(6, i, i % 2 == 0);
            self.put(i, 6, i % 2 == 0);
        }
        for (cx, cy) in [(3i32, 3i32), (w as i32 - 4, 3), (3, w as i32 - 4)] {
            for (dx, dy) in (-4..=4).flat_map(|x| (-4..=4).map(move |y| (x, y))) {
                let (x, y, far) = (cx + dx, cy + dy, dx.abs().max(dy.abs()));
                if (0..w as i32).contains(&x) && (0..w as i32).contains(&y) {
                    self.put(x as usize, y as usize, far != 2 && far != 4);
                }
            }
        }
        // The small eyes.
        if self.size >= 2 {
            let n = self.size / 7 + 2;
            let step = (self.size * 4 + n * 2 + 1) / (n * 2 - 2) * 2;
            let at: Vec<usize> = (0..n).map(|i| if i == 0 { 6 } else { w - 7 - (n - 1 - i) * step }).collect();
            for (i, j) in (0..n).flat_map(|i| (0..n).map(move |j| (i, j))) {
                if (i, j) == (0, 0) || (i, j) == (0, n - 1) || (i, j) == (n - 1, 0) {
                    continue;
                }
                for (dx, dy) in (0..5usize).flat_map(|x| (0..5usize).map(move |y| (x, y))) {
                    self.put(at[i] + dx - 2, at[j] + dy - 2, dx.abs_diff(2).max(dy.abs_diff(2)) != 1);
                }
            }
        }
        // Which repair and which pattern, twice.
        let what = 1 << 3 | mask as u32;
        let mut r = what;
        for _ in 0..10 {
            r = (r << 1) ^ ((r >> 9) * 0x537);
        }
        let bits = (what << 10 | r) ^ 0x5412;
        let bit = |i: usize| bits >> i & 1 == 1;
        for i in 0..6 {
            self.put(8, i, bit(i));
        }
        self.put(8, 7, bit(6));
        self.put(8, 8, bit(7));
        self.put(7, 8, bit(8));
        for i in 9..15 {
            self.put(14 - i, 8, bit(i));
        }
        for i in 0..8 {
            self.put(w - 1 - i, 8, bit(i));
        }
        for i in 8..15 {
            self.put(8, w - 15 + i, bit(i));
        }
        self.put(8, w - 8, true);
        // How large it is, twice.
        if self.size >= 7 {
            let mut r = self.size as u32;
            for _ in 0..12 {
                r = (r << 1) ^ ((r >> 11) * 0x1f25);
            }
            let bits = (self.size as u32) << 12 | r;
            for i in 0..18 {
                let (a, b, dark) = (w - 11 + i % 3, i / 3, bits >> i & 1 == 1);
                self.put(a, b, dark);
                self.put(b, a, dark);
            }
        }
    }

    /// Up and down in pairs of columns from the right.
    fn data(&mut self, bytes: &[u8], mask: u8) {
        let w = self.wide;
        let mut i = 0;
        let mut right = w - 1;
        loop {
            let up = (right + 1) & 2 == 0;
            for k in 0..w {
                for x in [right, right - 1] {
                    let y = if up { w - 1 - k } else { k };
                    if self.fixed[y * w + x] {
                        continue;
                    }
                    let bit = bytes.get(i / 8).is_some_and(|b| b >> (7 - i % 8) & 1 == 1);
                    i += 1;
                    let turn = match mask {
                        0 => (x + y) % 2 == 0,
                        1 => y % 2 == 0,
                        2 => x % 3 == 0,
                        3 => (x + y) % 3 == 0,
                        4 => (x / 3 + y / 2) % 2 == 0,
                        5 => x * y % 2 + x * y % 3 == 0,
                        6 => (x * y % 2 + x * y % 3) % 2 == 0,
                        _ => ((x + y) % 2 + x * y % 3) % 2 == 0,
                    };
                    self.dark[y * w + x] = bit != turn;
                }
            }
            right = match right {
                1 => return,
                8 => 5,
                r => r - 2,
            };
        }
    }
}

impl Qr {
    pub fn dark(&self, x: usize, y: usize) -> bool { self.dark[y * self.wide + x] }

    /// How hard it is to read: long lines, plain patches, false eyes, too dark or too light.
    fn ugly(&self) -> usize {
        let w = self.wide;
        let mut bad = 0;
        for turned in [false, true] {
            let at = |a: usize, b: usize| if turned { self.dark(b, a) } else { self.dark(a, b) };
            for b in 0..w {
                let (mut run, mut eye) = (0, 0u32);
                for a in 0..w {
                    run = if a > 0 && at(a, b) == at(a - 1, b) { run + 1 } else { 1 };
                    bad += match run {
                        5 => 3,
                        6.. => 1,
                        _ => 0,
                    };
                    eye = (eye << 1 | at(a, b) as u32) & 0x7ff;
                    if a >= 10 && (eye == 0b101_1101_0000 || eye == 0b000_0101_1101) {
                        bad += 40;
                    }
                }
            }
        }
        for (x, y) in (1..w).flat_map(|x| (1..w).map(move |y| (x, y))) {
            let d = self.dark(x, y);
            bad += 3 * (d == self.dark(x - 1, y) && d == self.dark(x, y - 1) && d == self.dark(x - 1, y - 1)) as usize;
        }
        let dark = self.dark.iter().filter(|d| **d).count() * 100 / (w * w);
        bad + dark.abs_diff(50) / 5 * 10
    }
}
