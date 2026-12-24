//! A one-bit picture, and what it takes to turn one into the next.

use alloc::vec::Vec;

use crate::font::{Glyph, ASCII, SIGNS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Dark,
    Light,
    /// Dark becomes light and the other way round.
    Flip,
    /// One dot in four.
    Mist,
    /// Every second dot.
    Grey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Small,
    Bold,
    /// Twice the size.
    Big,
    /// Three times the size.
    Huge,
}

impl Face {
    /// From one line to the next.
    pub fn height(self) -> i32 { self.scale() * 11 }

    fn scale(self) -> i32 {
        match self {
            Face::Small | Face::Bold => 1,
            Face::Big => 2,
            Face::Huge => 3,
        }
    }
}

/// Corners, the second one just outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

/// `w` by `h` with its top left corner at `x`, `y`.
pub const fn area(x: i32, y: i32, w: i32, h: i32) -> Area { Area { x0: x, y0: y, x1: x + w, y1: y + h } }

impl Area {
    pub fn inside(self, by: i32) -> Area { Area { x0: self.x0 + by, y0: self.y0 + by, x1: self.x1 - by, y1: self.y1 - by } }
}

/// 1 is dark. The lowest bit of a word is its leftmost dot.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    w: i32,
    h: i32,
    stride: usize,
    bits: Vec<u32>,
}

fn glyph(c: char) -> &'static Glyph {
    match c as u32 {
        32..=126 => &ASCII[c as usize - 32],
        _ => SIGNS.iter().find(|s| s.0 == c).map_or(&ASCII['?' as usize - 32], |s| &s.1),
    }
}

impl Picture {
    pub fn new(w: i32, h: i32) -> Self {
        let stride = (w.max(0) as usize).div_ceil(32);
        Self { w, h, stride, bits: alloc::vec![0; stride * h.max(0) as usize] }
    }

    pub fn size(&self) -> (i32, i32) { (self.w, self.h) }

    pub fn clear(&mut self) { self.bits.fill(0); }

    pub fn get(&self, x: i32, y: i32) -> bool {
        (0..self.w).contains(&x) && (0..self.h).contains(&y) && self.bits[y as usize * self.stride + x as usize / 32] >> (x % 32) & 1 == 1
    }

    /// Every second row off: what is behind a question. By dots it would look softer, but take the device thousands of boxes more.
    pub fn fade(&mut self, y0: i32, y1: i32) {
        for y in (y0.max(0)..y1.min(self.h)).filter(|y| y & 1 == 1) {
            let row = y as usize * self.stride;
            self.bits[row..row + self.stride].fill(0);
        }
    }

    pub fn dot(&mut self, x: i32, y: i32, ink: Ink) { self.bits_at(x, y, 1, ink); }

    /// Up to 32 dots of a row at once: the lowest bit is the one at `x`.
    fn bits_at(&mut self, x: i32, y: i32, bits: u32, ink: Ink) {
        if !(0..self.h).contains(&y) || x <= -32 || x >= self.w {
            return;
        }
        let bits = bits & match ink {
            Ink::Mist if y % 2 == 1 => 0,
            Ink::Mist => (0x1111_1111u32 << (y & 2)).rotate_right(x as u32 & 31),
            Ink::Grey => (0x5555_5555u32 << (y & 1)).rotate_right(x as u32 & 31),
            _ => !0,
        };
        // Two words may share it. Nothing goes past the right edge.
        let (word, by) = (x.div_euclid(32), x.rem_euclid(32) as u32);
        let row = y as usize * self.stride;
        for (i, part) in [(word, bits << by), (word + 1, if by == 0 { 0 } else { bits >> (32 - by) })] {
            let room = self.w - i * 32;
            if part == 0 || i < 0 || room <= 0 {
                continue;
            }
            let part = if room < 32 { part & ((1 << room) - 1) } else { part };
            let w = &mut self.bits[row + i as usize];
            match ink {
                Ink::Light => *w &= !part,
                Ink::Flip => *w ^= part,
                _ => *w |= part,
            }
        }
    }

    pub fn fill(&mut self, a: Area, ink: Ink) {
        let (x0, x1) = (a.x0.max(0), a.x1.min(self.w));
        if x0 >= x1 {
            return;
        }
        for y in a.y0.max(0)..a.y1.min(self.h) {
            // The greys keep to one grid, wherever they start.
            let dots = match ink {
                Ink::Mist if y % 2 == 1 => continue,
                Ink::Mist => 0x1111_1111 << (y & 2),
                Ink::Grey => 0x5555_5555 << (y & 1),
                _ => !0,
            };
            for i in x0 / 32..=(x1 - 1) / 32 {
                let (left, right) = ((x0 - i * 32).max(0), (x1 - i * 32).min(32));
                let mask = (!0u32 << left) & (!0u32 >> (32 - right)) & dots;
                let w = &mut self.bits[y as usize * self.stride + i as usize];
                match ink {
                    Ink::Light => *w &= !mask,
                    Ink::Flip => *w ^= mask,
                    _ => *w |= mask,
                }
            }
        }
    }

    pub fn frame(&mut self, a: Area, thick: i32, ink: Ink) {
        self.fill(Area { y1: a.y0 + thick, ..a }, ink);
        self.fill(Area { y0: a.y1 - thick, ..a }, ink);
        let (y0, y1) = (a.y0 + thick, a.y1 - thick);
        self.fill(Area { x1: a.x0 + thick, y0, y1, ..a }, ink);
        self.fill(Area { x0: a.x1 - thick, y0, y1, ..a }, ink);
    }

    /// A box with its corners off.
    pub fn pill(&mut self, a: Area, ink: Ink) {
        self.fill(Area { x0: a.x0 + 2, x1: a.x1 - 2, y1: a.y0 + 1, ..a }, ink);
        self.fill(Area { x0: a.x0 + 1, x1: a.x1 - 1, y0: a.y0 + 1, y1: a.y0 + 2 }, ink);
        self.fill(Area { y0: a.y0 + 2, y1: a.y1 - 2, ..a }, ink);
        self.fill(Area { x0: a.x0 + 1, x1: a.x1 - 1, y0: a.y1 - 2, y1: a.y1 - 1 }, ink);
        self.fill(Area { x0: a.x0 + 2, x1: a.x1 - 2, y0: a.y1 - 1, ..a }, ink);
    }

    pub fn line(&mut self, a: (i32, i32), b: (i32, i32), ink: Ink) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let n = dx.abs().max(dy.abs()).max(1);
        for i in 0..=n {
            // Rounded to the nearest dot.
            let at = |from: i32, d: i32| from + (2 * d * i + n * d.signum()) / (2 * n);
            self.dot(at(a.0, dx), at(a.1, dy), ink);
        }
    }

    /// A filled circle.
    pub fn disc(&mut self, x: i32, y: i32, r: i32, ink: Ink) {
        for dy in -r..=r {
            let mut wide = r;
            while wide * wide + dy * dy > r * r + r {
                wide -= 1;
            }
            self.fill(area(x - wide, y + dy, 2 * wide + 1, 1), ink);
        }
    }

    pub fn ring(&mut self, x: i32, y: i32, r: i32, thick: i32, ink: Ink) {
        for dy in -r..=r {
            for dx in -r..=r {
                let d = dx * dx + dy * dy;
                let i = r - thick;
                if d <= r * r + r && d > i * i + i {
                    self.dot(x + dx, y + dy, ink);
                }
            }
        }
    }

    /// How wide a text is, without the gap after its last letter.
    pub fn width(text: &str, face: Face) -> i32 {
        let extra = 1 + (face == Face::Bold) as i32;
        text.chars().map(|c| glyph(c).0 as i32 + extra).sum::<i32>().saturating_sub(1).max(0) * face.scale()
    }

    /// Write, with `y` the top of the capital letters. Returns where the next letter would go.
    pub fn text(&mut self, x: i32, y: i32, face: Face, ink: Ink, text: &str) -> i32 {
        let k = face.scale();
        let mut x = x;
        for c in text.chars() {
            let (w, rows) = glyph(c);
            for (dy, row) in rows.iter().enumerate() {
                let bits = if face == Face::Bold { *row as u32 | (*row as u32) << 1 } else { *row as u32 };
                if bits == 0 {
                    continue;
                }
                // Larger letters are the same dots, each of them k wide and k high.
                let wide = match k {
                    1 => bits,
                    _ => (0..9).filter(|d| bits >> d & 1 == 1).fold(0, |all, d| all | ((1 << k) - 1) << (d * k)),
                };
                (0..k).for_each(|i| self.bits_at(x, y + dy as i32 * k + i, wide, ink));
            }
            x += (*w as i32 + 1 + (face == Face::Bold) as i32) * k;
        }
        x
    }

    pub fn right(&mut self, x: i32, y: i32, face: Face, ink: Ink, text: &str) { self.text(x - Self::width(text, face), y, face, ink, text); }

    pub fn middle(&mut self, x: i32, y: i32, face: Face, ink: Ink, text: &str) { self.text(x - Self::width(text, face) / 2, y, face, ink, text); }

    /// Everything that differs from `shown`, as few boxes as is worth the trouble,
    /// and make `shown` the same. The device takes about 25 microseconds for a box
    /// and one for each dot in it.
    pub fn changes(&self, shown: &mut Picture, mut paint: impl FnMut(Area, bool)) {
        debug_assert_eq!((self.w, self.h), (shown.w, shown.h));
        for dark in [false, true] {
            let mut open: Vec<Area> = Vec::new();
            let mut next: Vec<Area> = Vec::new();
            let flip = if dark { 0 } else { !0 };
            for y in 0..self.h {
                let at = y as usize * self.stride;
                let (new, old) = (&self.bits[at..at + self.stride], &shown.bits[at..at + self.stride]);
                // By the word: the machine's own comparison goes by the byte.
                if new.iter().zip(old).any(|(a, b)| a != b) {
                    // Dots that must be painted in this colour, and those that may be.
                    let must = |i: usize| (new[i] ^ old[i]) & (new[i] ^ flip);
                    let may = |i: usize| new[i] ^ flip;
                    let mut x = seek(self.w, 0, must);
                    while x < self.w {
                        let limit = seek(self.w, x, |i| !may(i));
                        let mut end = seek(self.w, x, |i| !must(i));
                        let mut more = seek(self.w, end, must);
                        while more < limit && more - end <= 20 {
                            end = seek(self.w, more, |i| !must(i));
                            more = seek(self.w, end, must);
                        }
                        // The same stretch as in the row above: make that box taller.
                        let above = open.iter_mut().find(|a| a.x0 == x && a.x1 == end);
                        next.push(match above {
                            Some(a) => {
                                let taller = Area { y1: y + 1, ..*a };
                                a.x1 = -1;
                                taller
                            }
                            None => Area { x0: x, y0: y, x1: end, y1: y + 1 },
                        });
                        x = more;
                    }
                }
                open.drain(..).filter(|a| a.x1 >= 0).for_each(|a| paint(a, dark));
                core::mem::swap(&mut open, &mut next);
            }
            open.drain(..).for_each(|a| paint(a, dark));
        }
        shown.bits.copy_from_slice(&self.bits);
    }

    /// The same picture with every dot turned: nothing of it is what is shown.
    pub fn spoil(&mut self, wanted: &Picture) { self.bits.iter_mut().zip(&wanted.bits).for_each(|(s, w)| *s = !w); }
}

/// The first set bit at or after `x`, or `w`.
fn seek(w: i32, x: i32, word: impl Fn(usize) -> u32) -> i32 {
    if x >= w {
        return w;
    }
    let mut i = x / 32;
    let mut v = word(i as usize) & (!0 << (x % 32));
    while v == 0 {
        i += 1;
        if i * 32 >= w {
            return w;
        }
        v = word(i as usize);
    }
    (i * 32 + v.trailing_zeros() as i32).min(w)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Painting the changes on the old picture gives the new one, always.
    #[test]
    fn changes_are_complete() {
        let mut seed = 9u32;
        let mut dice = |n: i32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (seed >> 16) as i32 % n
        };
        for (w, h) in [(336, 60), (45, 30), (64, 20)] {
            let mut glass = Picture::new(w, h);
            let mut shown = Picture::new(w, h);
            let mut p = Picture::new(w, h);
            for round in 0..200 {
                if dice(5) == 0 {
                    p.clear();
                }
                for _ in 0..dice(6) {
                    let a = area(dice(w) - 5, dice(h) - 5, dice(60), dice(30));
                    let ink = [Ink::Dark, Ink::Light, Ink::Flip, Ink::Mist, Ink::Grey][dice(5) as usize];
                    match dice(5) {
                        0 => p.fill(a, ink),
                        1 => p.pill(a, ink),
                        2 => p.disc(a.x0, a.y0, dice(20), ink),
                        3 => p.line((a.x0, a.y0), (a.x1, a.y1), ink),
                        _ => drop(p.text(a.x0, a.y0, [Face::Small, Face::Bold, Face::Big][dice(3) as usize], ink, "Night bus ▶ A1")),
                    }
                }
                if round % 17 == 3 {
                    shown.spoil(&p);
                }
                p.changes(&mut shown, |a, dark| glass.fill(a, if dark { Ink::Dark } else { Ink::Light }));
                assert!(glass == p && shown == p, "round {round}");
            }
        }
    }

    #[test]
    fn every_letter_is_there() {
        for c in ' '..='~' {
            assert!(c == ' ' || glyph(c).1.iter().any(|r| *r != 0), "{c}");
        }
        for c in "↑↓←→▶■♪●○·".chars() {
            assert!(!core::ptr::eq(glyph(c), glyph('?')), "{c}");
        }
    }
}
