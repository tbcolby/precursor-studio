//! A song played live: what was done on stage, and when, to within two
//! milliseconds. Played again it gives the same samples.

use alloc::vec::Vec;

use crate::song::*;

/// Moves one take can hold. Six thousand bytes at most.
pub const MOVES: usize = 700;

/// One thing done on stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Who is silent, a bit for each.
    Mutes(u8),
    /// One of the tricks, on or off.
    Trick(u8),
    Sweep(i8),
    /// To this part of the song, at the next bar.
    Go(u8),
    /// Go round the section that plays, or go on.
    Stay(bool),
    /// A note played by hand.
    Note { track: u8, note: u8, loud: u8, chord: u8 },
}

/// A moment: steps since the start, and blocks since that step began.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Moment {
    pub step: u16,
    pub into: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub at: Moment,
    pub act: Act,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Show {
    /// The part it began with, and who was silent then.
    pub row: u8,
    pub mutes: u8,
    pub end: Moment,
    pub moves: Vec<Move>,
}

/// How many tricks there are.
pub const TRICKS: usize = 4;

impl Show {
    /// How long it is, at this tempo.
    pub fn seconds(&self, tempo: u8) -> u32 { self.end.step as u32 * 15 / tempo.max(1) as u32 }

    pub fn to_bytes(&self, out: &mut Vec<u8>) {
        let moment = |out: &mut Vec<u8>, m: Moment| {
            out.extend(m.step.to_le_bytes());
            out.push(m.into);
        };
        out.extend([self.row, self.mutes]);
        moment(out, self.end);
        out.extend((self.moves.len() as u16).to_le_bytes());
        for m in &self.moves {
            moment(out, m.at);
            match m.act {
                Act::Mutes(m) => out.extend([0, m]),
                Act::Trick(t) => out.extend([1, t]),
                Act::Sweep(s) => out.extend([2, s as u8]),
                Act::Go(r) => out.extend([3, r]),
                Act::Stay(on) => out.extend([4, on as u8]),
                Act::Note { track, note, loud, chord } => out.extend([5, track, note, loud, chord]),
            }
        }
    }

    /// Every number is checked: what comes back can be played.
    pub fn read(r: &mut Reader) -> Result<Show, Trouble> {
        let row = r.byte(0, ROWS as u8 - 1)?;
        let mutes = r.byte(0, 255)?;
        let moment = |r: &mut Reader| Ok(Moment { step: u16::from_le_bytes([r.byte(0, 255)?, r.byte(0, 255)?]), into: r.byte(0, 255)? });
        let end = moment(r)?;
        let n = u16::from_le_bytes([r.byte(0, 255)?, r.byte(0, 255)?]) as usize;
        if n > MOVES {
            return Err(Trouble::Damaged);
        }
        let mut show = Show { row, mutes, end, moves: Vec::with_capacity(n) };
        let mut last = Moment::default();
        for _ in 0..n {
            let at = moment(r)?;
            if at < last || at > end {
                return Err(Trouble::Damaged);
            }
            last = at;
            let act = match r.byte(0, 5)? {
                0 => Act::Mutes(r.byte(0, 255)?),
                1 => Act::Trick(r.byte(0, TRICKS as u8 - 1)?),
                2 => match r.byte(0, 255)? as i8 {
                    s @ -100..=100 => Act::Sweep(s),
                    _ => return Err(Trouble::Damaged),
                },
                3 => Act::Go(r.byte(0, ROWS as u8 - 1)?),
                4 => Act::Stay(r.byte(0, 1)? == 1),
                _ => Act::Note {
                    track: r.byte(0, TRACKS as u8 - 1)?,
                    note: r.byte(LOW, HIGH)?,
                    loud: r.byte(0, 100)?,
                    chord: r.byte(0, CHORD_NAMES.len() as u8 - 1)?,
                },
            };
            show.moves.push(Move { at, act });
        }
        Ok(show)
    }
}
