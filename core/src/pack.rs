//! A song made small, and written in letters that any phone or person can pass on.
//!
//! The packer guesses each bit from what came before, in several ways at once, and
//! trusts the ways that have been right lately. Whole numbers only: it comes out the
//! same everywhere.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// Ways to guess: from the byte before, from two and three before, from the same
/// place one step of a song back, and from nothing but the bits so far.
const WAYS: usize = 6;
const TABLE: usize = 1 << 12;

/// Natural logarithm of p/(1-p), 256 to one, for p of 4096.
fn stretch(p: i32) -> i32 {
    let p = p.clamp(1, 4095);
    let log = |x: i32| crate::math::log2(x as u32);
    (log(p) - log(4096 - p)) * 177 / 256
}

/// And back.
fn squash(x: i32) -> i32 {
    let x = x.clamp(-2047, 2047);
    // e to the x, from powers of two: 65536 is one.
    let e = crate::math::exp2((x.abs() as i64 * 65536 * 1000 / (256 * 693)) as i32) as i64;
    let big = (4096 * e / (e + 65536)) as i32;
    (if x < 0 { 4096 - big } else { big }).clamp(1, 4095)
}

struct Guess {
    tables: Vec<u16>,
    weights: Vec<i32>,
    at: [usize; WAYS],
    says: [i32; WAYS + 1],
    seen: Vec<u8>,
    /// The bits of this byte so far, with a one in front.
    bits: usize,
    /// Where the last bytes came once before, and for how long they have agreed.
    twin: usize,
    long: usize,
    p: i32,
}

impl Guess {
    fn new() -> Self {
        let mut g = Guess {
            tables: vec![2048; TABLE * WAYS],
            weights: vec![20_000; (WAYS + 1) * 8],
            at: [0; WAYS],
            says: [0; WAYS + 1],
            seen: Vec::new(),
            bits: 1,
            twin: 0,
            long: 0,
            p: 2048,
        };
        g.look();
        g
    }

    /// Guess the next bit: how likely a one is, of 4096.
    fn look(&mut self) {
        let n = self.seen.len();
        let back = |i: usize| if i <= n { self.seen[n - i] as u32 } else { 0 };
        let of = [0, back(1), back(1) | back(2) << 8, back(1) | back(2) << 8 | back(3) << 16, back(5) | 1 << 8, back(5) | back(1) << 8 | back(10) << 16];
        for (i, c) in of.into_iter().enumerate() {
            let h = (c.wrapping_mul(0x9e37_79b1) ^ (self.bits as u32).wrapping_mul(0x85eb_ca6b)).wrapping_add(i as u32).wrapping_mul(0xc2b2_ae35);
            self.at[i] = i * TABLE + (h >> 20) as usize;
            self.says[i] = stretch(self.tables[self.at[i]] as i32 >> 4);
        }
        // What came after the same bytes before.
        self.says[WAYS] = 0;
        if self.long > 0 {
            let next = self.seen[self.twin] as usize | 256;
            let done = 8 - (usize::BITS - 1 - self.bits.leading_zeros()) as usize;
            if next >> done == self.bits {
                let sure = (self.long as i32 * 40 + 80).min(700);
                self.says[WAYS] = if next >> (done - 1) & 1 == 1 { sure } else { -sure };
            }
        }
        let w = self.set();
        let sum: i64 = self.says.iter().zip(&self.weights[w..]).map(|(s, w)| *s as i64 * *w as i64).sum();
        self.p = squash((sum >> 16) as i32);
    }

    /// Weights apart for how well the past repeats itself.
    fn set(&self) -> usize { self.long.min(7) * (WAYS + 1) }

    fn learn(&mut self, bit: usize) {
        let off = ((bit as i32) << 12) - self.p;
        let w = self.set();
        for (s, w) in self.says.iter().zip(&mut self.weights[w..]) {
            *w += (*s * off * 6) >> 10;
        }
        for i in self.at {
            let t = &mut self.tables[i];
            // Quick at first, slower once it knows: the low bits count.
            let seen = (*t & 15) as i32;
            let now = (*t >> 4) as i32;
            let next = now + (((bit as i32) << 12) - now) * 2 / (2 * seen + 3);
            *t = (next.clamp(1, 4095) as u16) << 4 | (seen + 1).min(9) as u16;
        }
        self.bits = self.bits << 1 | bit;
        if self.bits > 255 {
            let b = self.bits as u8;
            self.long = if self.long > 0 && self.seen[self.twin] == b { self.long + 1 } else { 0 };
            self.seen.push(b);
            self.bits = 1;
            self.twin += 1;
            let n = self.seen.len();
            if self.long == 0 && n > 3 {
                let last = &self.seen[n - 3..];
                if let Some(i) = (3..n).rev().find(|i| &self.seen[i - 3..*i] == last) {
                    (self.twin, self.long) = (i, 1);
                }
            }
        }
        self.look();
    }
}

/// Longest thing that is packed.
pub const MOST: usize = 20_000;

/// In the length: these bytes can't be made any smaller and are here as they are.
const PLAIN: u16 = 1 << 15;

/// Make bytes small. Two bytes of length, then the rest.
pub fn pack(bytes: &[u8]) -> Vec<u8> {
    let n = bytes.len().min(MOST);
    let mut out = Vec::with_capacity(n / 2 + 8);
    out.extend((n as u16).to_le_bytes());
    let mut g = Guess::new();
    let (mut low, mut high) = (0u32, u32::MAX);
    for b in &bytes[..n] {
        for i in (0..8).rev() {
            let bit = (b >> i & 1) as usize;
            let mid = low + (((high - low) as u64 * g.p as u64) >> 12) as u32;
            if bit == 1 { high = mid } else { low = mid + 1 }
            g.learn(bit);
            while (low ^ high) >> 24 == 0 {
                out.push((high >> 24) as u8);
                (low, high) = (low << 8, high << 8 | 255);
            }
        }
    }
    // As few bytes as still land between the two; what is missing reads as zero.
    let mut keep = 1;
    while keep < 4 {
        let mask = u32::MAX >> (8 * keep);
        if low.checked_add(mask).is_some_and(|x| x & !mask <= high) {
            break;
        }
        keep += 1;
    }
    let mask = if keep < 4 { u32::MAX >> (8 * keep) } else { 0 };
    let end = low.saturating_add(mask) & !mask;
    out.extend(&end.to_be_bytes()[..keep]);
    if out.len() > n + 2 {
        out.clear();
        out.extend((n as u16 | PLAIN).to_le_bytes());
        out.extend(&bytes[..n]);
    }
    out
}

/// None if it can't have been packed here. Whoever asks checks what comes out.
pub fn unpack(bytes: &[u8]) -> Option<Vec<u8>> {
    let (len, rest) = bytes.split_first_chunk::<2>()?;
    let len = u16::from_le_bytes(*len);
    let n = (len & !PLAIN) as usize;
    if len & PLAIN != 0 {
        return (rest.len() == n).then(|| rest.to_vec());
    }
    if n > MOST {
        return None;
    }
    let mut rest = rest.iter().copied().chain(core::iter::repeat(0));
    let mut code = 0u32;
    for _ in 0..4 {
        code = code << 8 | rest.next()? as u32;
    }
    let mut g = Guess::new();
    let (mut low, mut high) = (0u32, u32::MAX);
    while g.seen.len() < n {
        let mid = low + (((high - low) as u64 * g.p as u64) >> 12) as u32;
        let bit = (code <= mid) as usize;
        if bit == 1 { high = mid } else { low = mid + 1 }
        g.learn(bit);
        while (low ^ high) >> 24 == 0 {
            (low, high) = (low << 8, high << 8 | 255);
            code = code << 8 | rest.next()? as u32;
        }
    }
    Some(g.seen)
}

// ---- In letters ----

/// Forty-one signs that every square code takes in its short form, that survive
/// a message or a web address, and that nobody loses at the end of a line.
const SIGNS: &[u8; 41] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ+-./:";
const BEGIN: &str = "STUDIO";

fn letters(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 3 / 2 + 3);
    for two in bytes.chunks(2) {
        // A single one at the end takes two signs.
        let (mut n, signs) = if let [a, b] = two { (*a as usize | (*b as usize) << 8, 3) } else { (two[0] as usize, 2) };
        for _ in 0..signs {
            out.push(SIGNS[n % 41] as char);
            n /= 41;
        }
    }
    out
}

fn bytes(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 2 / 3);
    for three in text.as_bytes().chunks(3) {
        let mut n = 0;
        for c in three.iter().rev() {
            n = n * 41 + SIGNS.iter().position(|s| *s == c.to_ascii_uppercase())?;
        }
        match three.len() {
            3 if n < 65536 => out.extend((n as u16).to_le_bytes()),
            2 if n < 256 => out.push(n as u8),
            _ => return None,
        }
    }
    Some(out)
}

/// Four signs that tell songs apart.
fn mark(bytes: &[u8]) -> String {
    let mut n = bytes.iter().fold(0x811c_9dc5u32, |h, b| (h ^ *b as u32).wrapping_mul(0x0100_0193));
    let mut s = String::new();
    for _ in 0..4 {
        s.push(SIGNS[n as usize % 36] as char);
        n /= 36;
    }
    s
}

/// Packed bytes as pieces of text of at most `most` signs: `STUDIO/2/3/K7QM/...`.
pub fn to_text(packed: &[u8], most: usize) -> Vec<String> {
    let all = letters(packed);
    let head = BEGIN.len() + 12;
    // The last sign of a piece ends a group of three.
    let each = (most.saturating_sub(head) / 3 * 3).max(3);
    let n = all.len().div_ceil(each).max(1);
    // All about as long: small squares are easier to read than large ones.
    let each = all.len().div_ceil(n).next_multiple_of(3).max(3);
    let id = mark(packed);
    (0..n).map(|i| format!("{BEGIN}/{}/{n}/{id}/{}", i + 1, &all[(i * each).min(all.len())..((i + 1) * each).min(all.len())])).collect()
}

/// What is wrong with a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// No song in it.
    None,
    /// These pieces are still missing, of so many.
    Missing(Vec<usize>, usize),
    /// Something was changed or lost on the way.
    Spoiled,
}

/// Find the pieces in any text, in any order, and put them together.
pub fn from_text(text: &str) -> Result<Vec<u8>, Wrong> {
    let mut pieces: Vec<Option<&str>> = Vec::new();
    let mut id = "";
    for word in text.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ',' | '<' | '>' | '=')) {
        let mut part = word.splitn(5, '/');
        if !part.next().is_some_and(|b| b.eq_ignore_ascii_case(BEGIN)) {
            continue;
        }
        let mut number = || part.next()?.parse::<usize>().ok().filter(|n| (1..=99).contains(n));
        let (Some(i), Some(n)) = (number(), number()) else { return Err(Wrong::Spoiled) };
        let (Some(of), Some(data)) = (part.next(), part.next()) else { return Err(Wrong::Spoiled) };
        if pieces.is_empty() {
            (pieces, id) = (vec![None; n], of);
        }
        // Pieces of two songs don't make one.
        if n != pieces.len() || i > n || !of.eq_ignore_ascii_case(id) {
            return Err(Wrong::Spoiled);
        }
        pieces[i - 1] = Some(data);
    }
    if pieces.is_empty() {
        return Err(Wrong::None);
    }
    let missing: Vec<usize> = pieces.iter().enumerate().filter(|p| p.1.is_none()).map(|p| p.0 + 1).collect();
    if !missing.is_empty() {
        return Err(Wrong::Missing(missing, pieces.len()));
    }
    let all: String = pieces.into_iter().flatten().collect();
    bytes(&all).filter(|b| mark(b).eq_ignore_ascii_case(id)).ok_or(Wrong::Spoiled)
}
