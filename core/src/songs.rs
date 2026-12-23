//! The songs that come with it, and how they are written down.
//!
//! Drums are sixteen signs: `X` loud, `x` normal, `o` soft, `2` `3` `4` that many
//! hits, `.` nothing. Notes are sixteen words: `A2` a note, `-` hold it one step
//! longer, `.` rest. Before a note `~` slides into it. After it: `:m7` a chord,
//! `'` short, `!` loud, `,` soft, `/c60` the Cut knob at 60 for this step only
//! (also `s` for the first knob, `d` for Decay, `e` for Echo).

use crate::kit::*;
use crate::song::*;

pub struct Score {
    pub name: &'static str,
    pub about: &'static str,
    tempo: u8,
    swing: u8,
    root: u8,
    scale: u8,
    duck: u8,
    echo: u8,
    again: u8,
    room: u8,
    tape: u8,
    patches: [Patch; TRACKS],
    /// Patterns (as in the song screen: A1 to D4), track, notes.
    lines: &'static [(&'static str, usize, &'static str)],
    /// Pattern, times, the tracks that play, semitones.
    rows: &'static [(&'static str, u8, &'static str, i8)],
    /// Where each section begins, and its name.
    sections: &'static [(usize, &'static str)],
}

/// A1 to D4.
pub fn pattern_name(p: u8) -> [u8; 2] { [b'A' + p / 4 % 4, b'1' + p % 4] }

fn pattern_at(name: &str) -> Option<usize> {
    let b = name.as_bytes();
    let (bank, n) = (b.first()?.checked_sub(b'A')?, b.get(1)?.checked_sub(b'1')?);
    (b.len() == 2 && bank < 4 && n < 4).then_some(bank as usize * 4 + n as usize)
}

fn drums(text: &str) -> Option<Line> {
    let mut line = [Step::EMPTY; STEPS];
    let mut n = 0;
    for c in text.chars() {
        let (loud, roll) = match c {
            'X' => (100, 1),
            'x' => (78, 1),
            'o' => (48, 1),
            '2'..='4' => (74, c as u8 - b'0'),
            '.' => (0, 1),
            _ => return None,
        };
        *line.get_mut(n)? = Step { loud, roll, ..Step::EMPTY };
        n += 1;
    }
    (n == STEPS).then_some(line)
}

fn note(word: &str) -> Option<Step> {
    let mut s = Step { loud: 78, ..Step::EMPTY };
    let word = word.strip_prefix('~').inspect(|_| s.slide = true).unwrap_or(word);
    let mut c = word.char_indices().peekable();
    let base = [9, 11, 0, 2, 4, 5, 7][(c.next()?.1 as usize).checked_sub('A' as usize).filter(|i| *i < 7)?];
    let sharp = c.next_if(|x| x.1 == '#').is_some() as i32 - c.next_if(|x| x.1 == 'b').is_some() as i32;
    let octave = c.next()?.1.to_digit(10)? as i32;
    s.note = u8::try_from(octave * 12 + 12 + base + sharp).ok().filter(|n| (LOW..=HIGH).contains(n))?;
    while let Some((i, x)) = c.next() {
        match x {
            '\'' => s.long = 1,
            '!' => s.loud = 100,
            ',' => s.loud = 52,
            ':' | '/' => {
                let mut end = word.len();
                while let Some((j, y)) = c.peek() {
                    if matches!(y, '\'' | '!' | ',' | '/') {
                        end = *j;
                        break;
                    }
                    c.next();
                }
                let rest = &word[i + 1..end];
                if x == ':' {
                    const SHORT: [&str; 14] = ["1", "M", "m", "M7", "m7", "7", "M9", "m9", "sus", "5", "hd", "M3", "M5", "m5"];
                    s.chord = SHORT.iter().position(|n| *n == rest)? as u8;
                } else {
                    let k = match rest.as_bytes().first()? {
                        b'c' => knob::CUT,
                        b's' => 0,
                        b'd' => knob::DECAY,
                        b'e' => knob::ECHO,
                        _ => return None,
                    };
                    s.hold(k, rest[1..].parse().ok().filter(|v| *v <= 100)?).then_some(())?;
                }
            }
            _ => return None,
        }
    }
    Some(s)
}

fn notes(text: &str) -> Option<Line> {
    let mut line = [Step::EMPTY; STEPS];
    let mut n = 0;
    let mut last = None;
    for word in text.split_whitespace() {
        let to = line.get_mut(n)?;
        match word {
            "." => last = None,
            "-" => {
                let s: &mut Step = &mut line[last?];
                s.long = s.long / 2 * 2 + 2;
            }
            w => {
                *to = note(w)?;
                last = Some(n);
            }
        }
        n += 1;
    }
    (n == STEPS).then_some(line)
}

impl Score {
    /// `None` only if the text above is wrong, which the tests would show.
    fn read(&self) -> Option<Song> {
        let mut song = Song::blank(self.name);
        let h = &mut song.head;
        (h.tempo, h.swing, h.root, h.scale) = (self.tempo, self.swing, self.root, self.scale);
        (h.duck, h.echo, h.again, h.patches) = (self.duck, self.echo, self.again, self.patches);
        (h.room, h.tape) = (self.room, self.tape);
        h.row_count = self.rows.len() as u8;
        for (to, (p, times, play, shift)) in h.rows.iter_mut().zip(self.rows) {
            let mutes = play.chars().enumerate().filter(|(_, c)| *c == '.').fold(0, |m, (i, _)| m | 1 << i);
            *to = Row { pattern: pattern_at(p)? as u8, times: *times, mutes, shift: *shift, section: 0 };
        }
        for (at, name) in self.sections {
            h.rows[*at].section = SECTIONS.iter().position(|s| s == name)? as u8;
        }
        for (names, track, text) in self.lines {
            let line = if *track < DRUMS { drums(text)? } else { notes(text)? };
            for name in names.split(' ') {
                song.patterns[pattern_at(name)?].tracks[*track] = line;
            }
        }
        Some(song)
    }

    pub fn song(&self) -> Song { self.read().unwrap_or_else(|| Song::blank(self.name)) }
}

const ALL: &str = "11111111";

pub const SONGS: [Score; 7] = [NIGHT_BUS, GLASS_STAIRS, TIN_ROBOTS, LOW_TIDE, MARKET_DAY, LAST_TRAIN, PAPER_BOATS];

/// Slow, late and warm. The chords leave their lowest note to the bass.
const NIGHT_BUS: Score = Score {
    name: "Night bus",
    about: "Rain on the window, 88 beats a minute",
    tempo: 88,
    swing: 42,
    root: 2,
    scale: 2,
    duck: 45,
    echo: 2,
    again: 42,
    room: 0,
    tape: 0,
    patches: [KICK, SNARE, HAT, RIM, ROUND_BASS, PLUCK, SOFT_LEAD, KEYS],
    lines: &[
        ("A1 A3 B1 B3 C1 C3", 0, "X......x..x....."),
        ("A2 B2 C2", 0, "X......x..x...o."),
        ("A4 B4 C4", 0, "X......x..x..x.."),
        ("A1 A2 A3 B1 B2 B3 C1 C2 C3", 1, "....X..o....X..."),
        ("A4 B4 C4", 1, "....X..o....X.o2"),
        ("A1 A3 B1 B3 C1 C3", 2, "x.o.x.oox.o.x.o."),
        ("A2 A4 B2 B4 C2 C4", 2, "x.o.x.o.x.oox.2."),
        ("A1 A2 A3 A4 B1 B2 B3 B4", 3, "...o......o..o.."),
        // Gm9, C9, Fmaj9, Dm9
        ("A1 C1", 4, "G2! - - . . . . G2 - . D3' . F3' . G3 ."),
        ("A2 C2", 4, "C3! - - . . . . C3 - . G2' . Bb2' . C3 ."),
        ("A3 C3", 4, "F2! - - . . . . F2 - . C3' . E3' . F3 ."),
        ("A4 C4", 4, "D3! - - . . . . D3 - . A2' . C3' . ~D3 -"),
        ("A1 C1", 7, "Bb3:M7 - - - . . Bb3:M7,' . . . Bb3:M7 - - . . ."),
        ("A2 C2", 7, "E3:hd - - - . . E3:hd,' . . . E3:hd - - . . ."),
        ("A3 C3", 7, "A3:m7 - - - . . A3:m7,' . . . A3:m7 - - . . ."),
        ("A4 C4", 7, "F3:M7 - - - . . F3:M7,' . . . F3:M7 - - - - ."),
        ("A1", 5, "D5! - - C5 - . A4 - . . G4 - A4 - . ."),
        ("A2", 5, "Bb4! - - A4 - . G4 - . . E4 - G4 - . ."),
        ("A3", 5, "A4! - - G4 - . C5 - . . E5! - D5 - C5 -"),
        ("A4", 5, "A4! - - - - - . . F4, . G4, . A4 . C5 ."),
        // The answer, an octave above, for the last time round.
        ("C1", 5, "D5! - - C5 - . A4 - . F5, D5, . A4 - . ."),
        ("C2", 5, "Bb4! - - A4 - . G4 - . D5, Bb4, . G4 - . ."),
        ("C3", 5, "A4! - - G4 - . C5 - . . E5! - G5 - E5 -"),
        ("C4", 5, "F5! - - E5 - - D5 - - - A4, . C5, . D5 ."),
        ("C1", 6, "F5, - - - - - - - . . . . . . . ."),
        ("C2", 6, "E5, - - - - - - - . . . . . . . ."),
        ("C3", 6, "C5, - - - - - - - . . . . . . . ."),
        ("C4", 6, "A4, - - - - - - - . . . . . . . ."),
        // Bbmaj9, A7, Dm9, D9, which leans back to the Gm9.
        ("B1", 4, "Bb2! - - . . . Bb2 - . . F2' . A2' . Bb2 ."),
        ("B2", 4, "A2! - - . . . A2 - . . E2' . G2' . A2 ."),
        ("B3", 4, "D3! - - . . . D3 - . . A2' . C3' . D3 ."),
        ("B4", 4, "D3! - - . . . D3 - . . F#2' . A2' . D3 ."),
        ("B1", 7, "D3:m7 - - - - - - - . . D3:m7,' . . D3:m7,' . ."),
        ("B2", 7, "A3:7 - - - - - - - . . A3:7,' . . A3:7,' . ."),
        ("B3", 7, "F3:M7 - - - - - - - . . F3:M7,' . . F3:M7,' . ."),
        ("B4", 7, "F#3:hd - - - - - - - . . F#3:hd,' . . F#3:hd,' . ."),
        ("B1", 6, "F5 - - - - - E5 - D5 - - - C5 - D5 -"),
        ("B2", 6, "C#5 - - - - - E5 - G5! - - - F5 - E5 -"),
        ("B3", 6, "F5 - - E5 - - D5 - - - A4 - - - - -"),
        ("B4", 6, "F#5 - - - E5 - D5 - C5 - - - A4 - - ."),
        ("B1 B3", 5, ". . . . A4, . . D5, . . . . F5, . . ."),
        ("B2 B4", 5, ". . . . G4, . . C#5, . . . . E5, . . ."),
        ("B4", 5, ". . . . A4, . . C5, . . . . E5, . . ."),
    ],
    rows: &[
        ("A1", 1, ".......1", 0),
        ("A2", 1, ".......1", 0),
        ("A3", 1, "..11...1", 0),
        ("A4", 1, "..11...1", 0),
        ("A1", 1, "111111.1", 0),
        ("A2", 1, "111111.1", 0),
        ("A3", 1, "111111.1", 0),
        ("A4", 1, "111111.1", 0),
        ("B1", 1, "11111.11", 0),
        ("B2", 1, "11111.11", 0),
        ("B3", 1, "11111.11", 0),
        ("B4", 1, "11111.11", 0),
        ("A1", 1, "..1111.1", 0),
        ("A2", 1, "..1111.1", 0),
        ("A3", 1, "111111.1", 0),
        ("A4", 1, "111111.1", 0),
        ("B1", 1, ALL, 0),
        ("B2", 1, ALL, 0),
        ("B3", 1, ALL, 0),
        ("B4", 1, ALL, 0),
        ("C1", 1, ALL, 0),
        ("C2", 1, ALL, 0),
        ("C3", 1, ALL, 0),
        ("C4", 1, ALL, 0),
        ("A1", 1, "....1..1", 0),
        ("A2", 1, "....1..1", 0),
        ("A3", 1, ".......1", 0),
        ("A4", 1, ".......1", 0),
    ],
    sections: &[(0, "Intro"), (4, "Verse"), (8, "Chorus"), (12, "Verse"), (16, "Chorus"), (20, "Solo"), (24, "End")],
};

/// Four on the floor. Everything breathes with the kick.
const GLASS_STAIRS: Score = Score {
    name: "Glass stairs",
    about: "A dance floor made of bells, 122",
    tempo: 122,
    swing: 10,
    root: 9,
    scale: 2,
    duck: 82,
    echo: 2,
    again: 52,
    room: 0,
    tape: 0,
    patches: [DEEP, CLAP, HAT, SHAKER, BASS, BELL, REED, STAB],
    lines: &[
        ("A1 A2 A3 A4 B1 B2 B3 B4 C1 C2 C3", 0, "X...X...X...X..."),
        ("C4", 0, "X...X...X...X.xx"),
        ("A1 A2 A3 A4 B1 B2 B3 B4 C1 C2 C3", 1, "....X.......X..."),
        ("C4", 1, "....X.......X.23"),
        ("A1 A2 A3 A4 B1 B2 B3 B4 C1 C2 C3 C4", 2, "..X...X...X...Xo"),
        ("A1 A2 A3 A4 B1 B2 B3 B4 C1 C2 C3 C4", 3, "x.ox.oxox.ox.oxo"),
        // Am9, Fmaj9, Cmaj9, G
        ("A1 C1", 4, ". . A2! . . . A2 . . A2' A3! . . . G2 A2"),
        ("A2 C2", 4, ". . F2! . . . F2 . . F2' F3! . . . E2 F2"),
        ("A3 C3", 4, ". . C3! . . . C3 . . C3' C3! . . . B2 C3"),
        ("A4 C4", 4, ". . G2! . . . G2 . . G2' G3! . . . F#2 G2"),
        ("A1 C1", 7, "A3:m9 . . A3:m9 . . A3:m9 . . . A3:m9 . . A3:m9, . ."),
        ("A2 C2", 7, "F3:M9 . . F3:M9 . . F3:M9 . . . F3:M9 . . F3:M9, . ."),
        ("A3 C3", 7, "E3:m7 . . E3:m7 . . E3:m7 . . . E3:m7 . . E3:m7, . ."),
        ("A4 C4", 7, "G3:sus . . G3:sus . . G3:sus . . . G3:M . . G3:M, . ."),
        ("A1 C1", 5, "E5 . C5, . B4 . E5, . A5! . E5, . B4 . C5, ."),
        ("A2 C2", 5, "E5 . C5, . A4 . E5, . G5! . E5, . A4 . C5, ."),
        ("A3 C3", 5, "D5 . B4, . G4 . D5, . G5! . D5, . G4 . B4, ."),
        ("A4 C4", 5, "D5 . C5, . G4 . D5, . B5! . D5, . B4 . D5, ."),
        // Dm9, Em7, Fmaj7, G: up the stairs.
        ("B1", 4, ". . D3! . . . D3 . . D3' D3! . . . C3 D3"),
        ("B2", 4, ". . E3! . . . E3 . . E3' E3! . . . D3 E3"),
        ("B3", 4, ". . F2! . . . F2 . . F2' F3! . . . E2 F2"),
        ("B4", 4, ". . G2! . . . G2 . . G2' G3! . . G2 G#2 G#2"),
        ("B1 D1", 7, "D3:m9 - - - - - D3:m9 - . . D3:m9 . . D3:m9, . ."),
        ("B2 D2", 7, "E3:m7 - - - - - E3:m7 - . . E3:m7 . . E3:m7, . ."),
        ("B3 D3", 7, "F3:M7 - - - - - F3:M7 - . . F3:M7 . . F3:M7, . ."),
        ("B4 D4", 7, "G3:M - - - - - G3:M - . . G3:M . . G#3:hd - -"),
        ("B1 D1", 6, "A4 - - - - - F4 - A4 - - - D5 - C5 -"),
        ("B2 D2", 6, "B4 - - - - - G4 - B4 - - - E5 - D5 -"),
        ("B3 D3", 6, "C5 - - - - - A4 - C5 - - - F5! - E5 -"),
        ("B4 D4", 6, "D5! - - - - - B4 - D5 - G5 - - - G#5 -"),
        ("C1", 6, "A5! - - - G5 - E5 - - - C5 - D5 - E5 -"),
        ("C2", 6, "A5! - - - G5 - E5 - - - D5 - C5 - A4 -"),
        ("C3", 6, "G5! - - - E5 - D5 - - - B4 - D5 - E5 -"),
        ("C4", 6, "D5! - - - G5 - - - F#5 - D5 - B4 - G4 -"),
        ("D1 D2 D3", 2, "..o...o...o...o."),
        ("D4", 1, "x.x.x.x.xxxx2233"),
        ("D1 D2 D3 D4", 3, "x.o.x.o.x.o.x.o."),
    ],
    rows: &[
        ("A1", 1, "1..1....", 0),
        ("A2", 1, "1..1....", 0),
        ("A1", 1, "1.11...1", 0),
        ("A2", 1, "1.11...1", 0),
        ("A3", 1, "1.11...1", 0),
        ("A4", 1, "1111...1", 0),
        ("A1", 1, "11111..1", 0),
        ("A2", 1, "11111..1", 0),
        ("A3", 1, "11111..1", 0),
        ("A4", 1, "11111..1", 0),
        ("A1", 1, "111111.1", 0),
        ("A2", 1, "111111.1", 0),
        ("A3", 1, "111111.1", 0),
        ("A4", 1, "111111.1", 0),
        ("B1", 1, ALL, 0),
        ("B2", 1, ALL, 0),
        ("B3", 1, ALL, 0),
        ("B4", 1, ALL, 0),
        ("D1", 1, "..11..11", 0),
        ("D2", 1, "..11..11", 0),
        ("D3", 1, "..11..11", 0),
        ("D4", 1, ".111..11", 0),
        ("C1", 1, ALL, 0),
        ("C2", 1, ALL, 0),
        ("C3", 1, ALL, 0),
        ("C4", 1, ALL, 0),
        ("C1", 1, ALL, 0),
        ("C2", 1, ALL, 0),
        ("C3", 1, ALL, 0),
        ("C4", 1, ALL, 0),
        ("A1", 1, "1.11.1..", 0),
        ("A2", 1, "1..1.1..", 0),
    ],
    sections: &[(0, "Intro"), (2, "Build"), (6, "Verse"), (14, "Chorus"), (18, "Break"), (22, "Drop"), (30, "End")],
};

/// Machines at work. The bass has a knob of its own on many steps.
const TIN_ROBOTS: Score = Score {
    name: "Tin robots",
    about: "Clockwork and a rubbery bass, 128",
    tempo: 128,
    swing: 0,
    root: 4,
    scale: 2,
    duck: 40,
    echo: 1,
    again: 38,
    room: 0,
    tape: 0,
    patches: [KICK, CLAP, HAT, TOM, ACID, REED, BLOCK, STAB],
    lines: &[
        ("A1 A3 B1 B3 C1 C3", 0, "X.....x...X....."),
        ("A2 B2 C2", 0, "X.....x...X..x.."),
        ("A4 B4 C4", 0, "X.....x...X.X.xx"),
        ("A1 A2 A3 B1 B2 B3 C1 C2 C3", 1, "....X.......X..."),
        ("A4 B4 C4", 1, "....X.......X.x."),
        ("A1 A2 A3 A4", 2, "x.oxx.oxx.oxx.2o"),
        ("B1 B2 B3 B4 C1 C2 C3 C4", 2, "xoxoXoxoxoxoXo2o"),
        ("A4 C4", 3, ".........x.x..x."),
        ("B2 B4", 3, "..x..x....x..x.."),
        ("A1 A3", 4, "E2! E2' . E3'/c55 . E2' G2 ~A2 . E2' . D3'/c62 . B2' ~E3/c70 ."),
        ("A2", 4, "E2! E2' . E3'/c55 . E2' G2 ~A2 . B2' . A2'/c50 . G2' ~D2 -"),
        ("A4", 4, "E2! E2' . E3'/c60 . E2' Bb2/c70 ~B2 . E2' . D3'/c74 E3'/c78 . ~G3/c84 -"),
        ("B1", 4, "C2! C2' . C3'/c55 . C2' E2 ~G2 . C2' . C3'/c62 . G2' ~C3/c70 ."),
        ("B2", 4, "D2! D2' . D3'/c55 . D2' F#2 ~A2 . D2' . D3'/c62 . A2' ~D3/c70 ."),
        ("B3", 4, "E2! E2' . E3'/c55 . E2' G2 ~B2 . E2' . E3'/c62 . B2' ~E3/c70 ."),
        ("B4", 4, "E2! . E2' . G2' . A2/c60 ~Bb2 - . B2'/c70 . D3'/c76 . ~E3/c88 -"),
        // Question on four bars, answer on two.
        ("A1", 5, "E4' . . B4' . . G4 - . . . . . . . ."),
        ("A2", 5, "E4' . . B4' . . A4 - . . . . D4' E4' . ."),
        ("A3", 5, "E4' . . B4' . . G4 - . . D5 - B4 - . ."),
        ("A4", 5, "A4' . . G4' . . E4 - . . . . . . . ."),
        ("B1", 5, "E5 - - . G4' . C5 - - . G4' . E5 . D5 ."),
        ("B2", 5, "D5 - - . A4' . F#4 - - . A4' . D5 . E5 ."),
        ("B3", 5, "B4 - - - - - . . G4' . B4' . E5 - - -"),
        ("B4", 5, "E5' . D5' . B4' . A4 - Bb4 - B4 - . . . ."),
        ("A1 A2 A3 A4 C1 C2 C3 C4", 6, "E5 . . B5, . . E5 . . G5, . . E5 . B4, ."),
        ("B1", 6, "C5 . . G5, . . C5 . . E5, . . C5 . G4, ."),
        ("B2", 6, "D5 . . A5, . . D5 . . F#5, . . D5 . A4, ."),
        ("B3 B4", 6, "E5 . . B5, . . E5 . . G5, . . E5 . B4, ."),
        ("B1", 7, "C4:M9 . . . . . C4:M9, . . . . . . . . ."),
        ("B2", 7, "D4:M9 . . . . . D4:M9, . . . . . . . . ."),
        ("B3", 7, "E4:m9 . . . . . E4:m9, . . . . . . . . ."),
        ("B4", 7, "E4:m7 . . . . . E4:m7, . . . B3:7 . . B3:7 . ."),
        ("C1 C2", 7, "E3:m7 - - - - - - - - - - - - - . ."),
        ("C3", 7, "C3:M7 - - - - - - - - - - - - - . ."),
        ("C4", 7, "B3:7 - - - - - - - B3:7 . B3:7 . B3:7 . B3:7 ."),
        ("C1", 4, "E2/c20 - - - - - - - . . . . E2'/c30 . E2'/c36 ."),
        ("C2", 4, "E2/c30 - - - - - - - . . . . G2'/c40 . A2'/c46 ."),
        ("C3", 4, "C2/c40 - - - - - - - . . . . C3'/c50 . B2'/c56 ."),
        ("C4", 4, "B1/c50 . B2'/c56 . B1/c62 . B2'/c68 . B1'/c74 B2'/c78 B1'/c82 B2'/c86 B1'/c90 B2'/c94 B1'/c98 B2'/c98"),
    ],
    rows: &[
        ("A1", 2, "1.1...1.", 0),
        ("A1", 1, "1.1.1.1.", 0),
        ("A2", 1, "1.1.1.1.", 0),
        ("A3", 1, "111.1.1.", 0),
        ("A4", 1, "11111.1.", 0),
        ("A1", 1, ALL, 0),
        ("A2", 1, ALL, 0),
        ("A3", 1, ALL, 0),
        ("A4", 1, ALL, 0),
        ("B1", 1, ALL, 0),
        ("B2", 1, ALL, 0),
        ("B3", 1, ALL, 0),
        ("B4", 1, ALL, 0),
        ("A1", 1, "11111.1.", 0),
        ("A2", 1, ALL, 0),
        ("A3", 1, "11111.1.", 0),
        ("A4", 1, ALL, 0),
        ("C1", 1, "..1.1.11", 0),
        ("C2", 1, "..1.1.11", 0),
        ("C3", 1, "..1.1.11", 0),
        ("C4", 1, ".1111..1", 0),
        ("B1", 1, ALL, 0),
        ("B2", 1, ALL, 0),
        ("B3", 1, ALL, 0),
        ("B4", 1, ALL, 0),
        ("B1", 1, ALL, 0),
        ("B2", 1, ALL, 0),
        ("B3", 1, ALL, 0),
        ("B4", 1, ALL, 0),
        ("A1", 2, "1.1.1...", 0),
    ],
    sections: &[(0, "Intro"), (5, "Verse"), (9, "Chorus"), (13, "Verse"), (17, "Break"), (21, "Chorus")],
};

/// Nearly nothing, slowly.
const LOW_TIDE: Score = Score {
    name: "Low tide",
    about: "Voices, bells and a lot of air, 66",
    tempo: 66,
    swing: 0,
    root: 0,
    scale: 1,
    duck: 20,
    echo: 4,
    again: 62,
    room: 0,
    tape: 0,
    patches: [SOFT_KICK, BRUSH, SHAKER, RIDE, UPRIGHT, BELL, PLUCK, CHOIR],
    lines: &[
        ("A1 A2 A3 A4 B1 B2 B3 B4", 0, "x.........o....."),
        ("A1 A2 A3 B1 B2 B3", 1, "........o......."),
        ("A4 B4", 1, "........o.....o."),
        ("A1 A2 A3 A4 B1 B2 B3 B4", 2, "o...o...o...o.o."),
        ("A1 A3 B1 B3", 3, "x..............."),
        // Fmaj7, Em7, Dm9, Cmaj7 with the fifth on top
        ("A1 C1", 7, "F3:M7 - - - - - - - - - - - - - - -"),
        ("A2 C2", 7, "E3:m7 - - - - - - - - - - - - - - -"),
        ("A3 C3", 7, "D3:m9 - - - - - - - - - - - - - - -"),
        ("A4 C4", 7, "E3:M3 - - - - - - - C3:M7 - - - - - - -"),
        ("A1 C1", 4, "F2 - - - - - . . . . C3, - - - - -"),
        ("A2 C2", 4, "E2 - - - - - . . . . B2, - - - - -"),
        ("A3 C3", 4, "D2 - - - - - . . . . A2, - - - - -"),
        ("A4 C4", 4, "C2 - - - - - . . . . G2, - - - - -"),
        ("A1 C1", 6, "F4, . C5, . A4 . E5, . C5 . . . A4, . . ."),
        ("A2 C2", 6, "E4, . B4, . G4 . D5, . B4 . . . G4, . . ."),
        ("A3 C3", 6, "D4, . A4, . F4 . E5, . A4 . . . F4, . . ."),
        ("A4 C4", 6, "C4, . G4, . E4 . C5, . B4 . . . G4, . . ."),
        ("C1", 5, "A5 - - - - - G5 - E5 - - - - - . ."),
        ("C2", 5, "G5 - - - - - . . D5 - - - - - . ."),
        ("C3", 5, "F5 - - - - - E5 - C5 - - - A4 - . ."),
        ("C4", 5, "G5 - - - . . E5, - - - . . . . C6, -"),
        // Bbmaj7, C, Am7, Dm: further out.
        ("B1", 7, "Bb3:M7 - - - - - - - - - - - - - - -"),
        ("B2", 7, "C4:M - - - - - - - - - - - - - - -"),
        ("B3", 7, "A3:m7 - - - - - - - - - - - - - - -"),
        ("B4", 7, "A3:m5 - - - - - - - G3:sus - - - G3:M - - -"),
        ("B1", 4, "Bb2 - - - - - . . . . F2, - - - - -"),
        ("B2", 4, "C3 - - - - - . . . . G2, - - - - -"),
        ("B3", 4, "A2 - - - - - . . . . E2, - - - - -"),
        ("B4", 4, "D3 - - - - - . . G2 - - - - - - -"),
        ("B1", 5, "D5 - - - F5 - - - A5 - - - - - - -"),
        ("B2", 5, "G5 - - - E5 - - - C5 - - - - - - -"),
        ("B3", 5, "C5 - - - E5 - - - G5 - - - - - A5 -"),
        ("B4", 5, "F5 - - - - - - - C5 - - - B4 - - -"),
        ("B1", 6, "Bb3, . F4, . D4 . A4, . F4 . . . D5, . . ."),
        ("B2", 6, "C4, . G4, . E4 . C5, . G4 . . . E5, . . ."),
        ("B3", 6, "A3, . E4, . C4 . G4, . E4 . . . C5, . . ."),
        ("B4", 6, "D4, . A4, . F4 . D5, . G4 . . . B4, . . ."),
    ],
    rows: &[
        ("A1", 1, ".......1", 0),
        ("A2", 1, ".......1", 0),
        ("A3", 1, "......11", 0),
        ("A4", 1, "......11", 0),
        ("C1", 1, "....1111", 0),
        ("C2", 1, "....1111", 0),
        ("C3", 1, "....1111", 0),
        ("C4", 1, "....1111", 0),
        ("B1", 1, ALL, 0),
        ("B2", 1, ALL, 0),
        ("B3", 1, ALL, 0),
        ("B4", 1, ALL, 0),
        ("A1", 1, "1111..11", 0),
        ("A2", 1, "11111.11", 0),
        ("B3", 1, ALL, 0),
        ("B4", 1, ALL, 0),
        ("C1", 1, "....1111", 0),
        ("C2", 1, "......11", 0),
        ("C3", 1, "......11", 0),
        ("C4", 1, ".....1.1", 0),
    ],
    sections: &[(0, "Intro"), (4, "Verse"), (8, "Chorus"), (12, "Bridge"), (16, "End")],
};

/// Two guitars that fit into each other's gaps.
const MARKET_DAY: Score = Score {
    name: "Market day",
    about: "Strings in the sun, 112",
    tempo: 112,
    swing: 16,
    root: 7,
    scale: 1,
    duck: 15,
    echo: 1,
    again: 22,
    room: 0,
    tape: 0,
    patches: [SOFT_KICK, RIM, SHAKER, BLOCK, UPRIGHT, PLUCK, FLUTE, PLUCK],
    lines: &[
        ("A1 A2 A3 B1 B2 B3 C1 C2 C3", 0, "X..x....X..x...."),
        ("A4 B4 C4", 0, "X..x....X..x..x."),
        ("A1 A2 A3 B1 B2 B3 C1 C2 C3", 1, "....x..o....x..."),
        ("A4 B4 C4", 1, "....x..o....x.xx"),
        ("A1 A2 A3 A4 B1 B2 B3 B4 C1 C2 C3 C4", 2, "xoXoxoXoxoXoxoXo"),
        ("A1 A2 A3 A4 B1 B2 B3 B4 C1 C2 C3 C4", 3, "x..x..x...x.x..."),
        // G, C, D, C and G
        ("A1 C1", 4, "G2! . . B2 . . D3 . . . D3 . E3 . D3 ."),
        ("A2 C2", 4, "C3! . . E3 . . G3 . . . G3 . E3 . D3 ."),
        ("A3 C3", 4, "D3! . . F#3 . . A3 . . . A3 . F#3 . D3 ."),
        ("A4 C4", 4, "C3! . . E3 . . G2 . . . B2 . D3 . F#2 ."),
        ("A1", 5, "B4! . D5 . . G5 . D5 . B4 . D5 . . A4 B4"),
        ("A2", 5, "C5! . E5 . . G5 . E5 . C5 . E5 . . D5 C5"),
        ("A3", 5, "A4! . D5 . . F#5 . D5 . A4 . D5 . . E5 F#5"),
        ("A4", 5, "G5! . E5 . . C5 . D5 . B4 . G4 . . . ."),
        ("A1 B3 C1", 7, "G3:M . . . G3:M,' . . G3:M . . G3:M,' . . G3:M . ."),
        ("A2 B2 C2", 7, "G3:M5/s70 . . . G3:M5,' . . G3:M5 . . G3:M5,' . . G3:M5 . ."),
        ("A3 B4 C3", 7, "F#3:M3 . . . F#3:M3,' . . F#3:M3 . . F#3:M3,' . . F#3:M3 . ."),
        ("A4 C4", 7, "G3:M5 . . . G3:M5,' . . G3:M . . G3:M,' . . G3:M . ."),
        // Em, C, G, D
        ("B1", 7, "G3:M/s60 . . . E3:m,' . . E3:m . . E3:m,' . . E3:m . ."),
        ("B1", 4, "E3! . . G3 . . B2 . . . B2 . D3 . E3 ."),
        ("B2", 4, "C3! . . E3 . . G2 . . . G2 . A2 . B2 ."),
        ("B3", 4, "G2! . . B2 . . D3 . . . D3 . G3 . F#3 ."),
        ("B4", 4, "D3! . . F#3 . . A2 . . . A2 . C3 . D3 ."),
        ("B1", 6, "B4 - - - - - G4 - B4 - - D5 - - - -"),
        ("B2", 6, "E5 - - - - - D5 - C5 - - G4 - - - -"),
        ("B3", 6, "B4 - - - - - D5 - G5 - - F#5 - - D5 -"),
        ("B4", 6, "A4 - - - - - B4 - A4 - - F#4 - - - -"),
        ("B1 B3", 5, ". . G4, . B4 . . D5 . . B4, . G4 . . ."),
        ("B2", 5, ". . G4, . C5 . . E5 . . C5, . G4 . . ."),
        ("B4", 5, ". . A4, . D5 . . F#5 . . D5, . A4 . C5 ."),
        // Both together, with the flute a third above.
        ("C1", 5, "B4! . D5 . B4 G5 . D5 . B4 D5 . G5 . A5 B5"),
        ("C2", 5, "C6! . G5 . E5 G5 . E5 . C5 E5 . G5 . E5 C5"),
        ("C3", 5, "A5! . F#5 . D5 F#5 . D5 . A4 D5 . F#5 . G5 A5"),
        ("C4", 5, "G5! . E5 . C5 E5 . D5 . B4 G4 . G5! . . ."),
        ("C1", 6, "D5 - - - - - - - B4 - - - D5 - - -"),
        ("C2", 6, "E5 - - - - - - - G5 - - - E5 - - -"),
        ("C3", 6, "F#5 - - - - - - - A5 - - - F#5 - - -"),
        ("C4", 6, "E5 - - - - - D5 - - - - - . . . ."),
    ],
    rows: &[
        ("A1", 1, ".....1..", 0),
        ("A2", 1, "..1..1..", 0),
        ("A3", 1, "..11.1.1", 0),
        ("A4", 1, "..11.1.1", 0),
        ("A1", 1, "111111.1", 0),
        ("A2", 1, "111111.1", 0),
        ("A3", 1, "111111.1", 0),
        ("A4", 1, "111111.1", 0),
        ("B1", 1, ALL, 0),
        ("B2", 1, ALL, 0),
        ("B3", 1, ALL, 0),
        ("B4", 1, ALL, 0),
        ("A1", 1, "111111.1", 0),
        ("A2", 1, "111111.1", 0),
        ("A3", 1, "111111.1", 0),
        ("A4", 1, "111111.1", 0),
        ("B1", 1, "..11.1.1", 0),
        ("B2", 1, "..11.1.1", 0),
        ("B3", 1, "..1111.1", 0),
        ("B4", 1, "111111.1", 0),
        ("C1", 1, ALL, 0),
        ("C2", 1, ALL, 0),
        ("C3", 1, ALL, 0),
        ("C4", 1, ALL, 0),
        // Once more, two notes higher.
        ("C1", 1, ALL, 2),
        ("C2", 1, ALL, 2),
        ("C3", 1, ALL, 2),
        ("C4", 1, ALL, 2),
    ],
    sections: &[(0, "Intro"), (4, "Verse"), (8, "Chorus"), (12, "Verse"), (16, "Break"), (20, "Solo"), (24, "End")],
};

/// Fast drums under slow chords.
const LAST_TRAIN: Score = Score {
    name: "Last train",
    about: "Running, and somebody singing, 170",
    tempo: 170,
    swing: 0,
    root: 0,
    scale: 2,
    duck: 50,
    echo: 4,
    again: 48,
    room: 0,
    tape: 0,
    patches: [KICK, SNARE, HAT, RIDE, BASS, BELL, REED, CHOIR],
    lines: &[
        ("A1 A3 B1 B3 C1 C3", 0, "X.........X....."),
        ("A2 B2 C2", 0, "X..x......X....."),
        ("A4 B4 C4", 0, "X.........X..x.."),
        ("A1 A3 B1 B3 C1 C3", 1, "....X..o.o..X..."),
        ("A2 B2 C2", 1, "....X..o.o..X..o"),
        ("A4 B4 C4", 1, "....X..o.o..X.2x"),
        ("D1 D2 D3", 1, "........X......."),
        ("D4", 1, "........X...2233"),
        ("A1 A2 A3 A4 B1 B2 B3 B4 C1 C2 C3 C4", 2, "x.x.x.xox.x.x.xo"),
        ("D1 D2 D3 D4", 2, "x...o...x...o..."),
        ("A1 A3 B1 B3 C1 C3", 3, "x...x...x...x..."),
        ("D1 D3", 3, "x..............."),
        // Cm9, Abmaj7, Ebmaj7, Bb
        ("A1 C1 D1", 7, "Eb3:M7 - - - - - - - - - - - - - - -"),
        ("A2 C2 D2", 7, "C3:m7 - - - - - - - - - - - - - - -"),
        ("A3 C3 D3", 7, "G3:m7 - - - - - - - - - - - - - - -"),
        ("A4 C4 D4", 7, "F3:M5 - - - - - - - - - - - - - - -"),
        ("A1 C1", 4, "C3! - - - - - . C3' . . G2 - - - Bb2 -"),
        ("A2 C2", 4, "Ab2! - - - - - . Ab2' . . Eb2 - - - G2 -"),
        ("A3 C3", 4, "Eb3! - - - - - . Eb3' . . Bb2 - - - D3 -"),
        ("A4 C4", 4, "Bb2! - - - - - . Bb2' . . F2 - - - ~B2 -"),
        ("D1", 4, "C3 - - - - - - - - - - - . . . ."),
        ("D2", 4, "Ab2 - - - - - - - - - - - . . . ."),
        ("D3", 4, "Eb3 - - - - - - - - - - - . . . ."),
        ("D4", 4, "Bb2 - - - - - - - - - - - ~B2 - - -"),
        ("A1 D1", 5, "G5 . . D5, . . Eb5 . . . G4, . Bb4 . . ."),
        ("A2 D2", 5, "G5 . . C5, . . Eb5 . . . G4, . Ab4 . . ."),
        ("A3 D3", 5, "G5 . . D5, . . F5 . . . Bb4, . D5 . . ."),
        ("A4 D4", 5, "F5 . . D5, . . Bb4 . . . F4, . D5 . . ."),
        ("C1", 5, "G5 . D5, . Eb5 . C5, . G5 . D5, . C6! . Bb5, ."),
        ("C2", 5, "G5 . Eb5, . C5 . Ab4, . G5 . Eb5, . C6! . G5, ."),
        ("C3", 5, "Bb5 . G5, . D5 . Bb4, . F5 . D5, . Bb5! . G5, ."),
        ("C4", 5, "F5 . D5, . Bb4 . F4, . D5 . F5, . Bb5! . D6, ."),
        // Fm9, G7, Cm, and round again
        ("B1", 7, "Ab3:M7 - - - - - - - - - - - - - - -"),
        ("B2", 7, "G3:7 - - - - - - - - - - - - - - -"),
        ("B3", 7, "Eb3:M7 - - - - - - - - - - - - - - -"),
        ("B4", 7, "C4:sus - - - - - - - G3:7 - - - - - - -"),
        ("B1", 4, "F2! - - - - - . F2' . . C3 - - - Eb3 -"),
        ("B2", 4, "G2! - - - - - . G2' . . D3 - - - F3 -"),
        ("B3", 4, "C3! - - - - - . C3' . . G2 - - - Bb2 -"),
        ("B4", 4, "F2! - - - - - . F2' G2! - - - - - B2 -"),
        ("B1", 6, "C5 - - - - - - - Ab4 - - - - - Bb4 -"),
        ("B2", 6, "B4 - - - - - - - D5 - - - - - F5 -"),
        ("B3", 6, "Eb5! - - - - - - - D5 - - - C5 - - -"),
        ("B4", 6, "C5 - - - - - - - B4 - - - G4 - - -"),
        ("D1", 6, "Eb5 - - - - - - - D5 - - - - - C5 -"),
        ("D2", 6, "C5 - - - - - - - Eb5 - - - - - F5 -"),
        ("D3", 6, "G5 - - - - - - - - - - - F5 - - -"),
        ("D4", 6, "D5 - - - - - - - - - - - B4 - - -"),
        ("C1", 6, "Eb5! - - - - - D5 - - - C5 - - - G4 -"),
        ("C2", 6, "C5! - - - - - Eb5 - - - G5 - - - - -"),
        ("C3", 6, "G5! - - - - - F5 - - - D5 - - - C5 -"),
        ("C4", 6, "D5! - - - - - F5 - - - Bb4 - - - B4 -"),
    ],
    rows: &[
        ("D1", 1, ".....1.1", 0),
        ("D2", 1, ".....1.1", 0),
        ("D3", 1, "..11.1.1", 0),
        ("D4", 1, "..11.1.1", 0),
        ("D1", 1, "111111.1", 0),
        ("D2", 1, "111111.1", 0),
        ("D3", 1, "111111.1", 0),
        ("D4", 1, "111111.1", 0),
        ("A1", 1, "111111.1", 0),
        ("A2", 1, "111111.1", 0),
        ("A3", 1, "111111.1", 0),
        ("A4", 1, "111111.1", 0),
        ("B1", 1, "11111.11", 0),
        ("B2", 1, "11111.11", 0),
        ("B3", 1, "11111.11", 0),
        ("B4", 1, "11111.11", 0),
        ("C1", 1, ALL, 0),
        ("C2", 1, ALL, 0),
        ("C3", 1, ALL, 0),
        ("C4", 1, ALL, 0),
        // The station: the drums stay outside.
        ("D1", 1, "..11.111", 0),
        ("D2", 1, "..11.111", 0),
        ("D3", 1, "..1111.1", 0),
        ("D4", 1, ".11111.1", 0),
        ("B1", 1, ALL, 0),
        ("B2", 1, ALL, 0),
        ("B3", 1, ALL, 0),
        ("B4", 1, ALL, 0),
        ("C1", 1, ALL, 0),
        ("C2", 1, ALL, 0),
        ("C3", 1, ALL, 0),
        ("C4", 1, ALL, 0),
        ("C1", 1, ALL, 2),
        ("C2", 1, ALL, 2),
        ("C3", 1, ALL, 2),
        ("C4", 1, ALL, 2),
        ("D1", 1, ".....1.1", 0),
        ("D2", 1, ".....1.1", 0),
        ("D3", 1, ".......1", 0),
        ("D4", 1, ".......1", 0),
    ],
    sections: &[(0, "Intro"), (4, "Build"), (8, "Verse"), (12, "Chorus"), (16, "Drop"), (20, "Break"), (24, "Chorus")],
};

/// Everything here is new in 0.5: an organ, a guitar, skins, a room, an old tape,
/// and somebody who sings. The number after `/s` is the vowel.
const PAPER_BOATS: Score = Score {
    name: "Paper boats",
    about: "Somebody sings in a chapel, 76",
    tempo: 76,
    swing: 20,
    root: 0,
    scale: 1,
    duck: 10,
    echo: 3,
    again: 24,
    room: 62,
    tape: 30,
    patches: [BIG_DRUM, WIRES, SHAKER, CONGA, UPRIGHT, SINGER, NYLON, CHAPEL],
    lines: &[
        ("A1 A2 A3 B1 B2 B3", 0, "X.......x.x....."),
        ("A4 B4", 0, "X.......x.x..x.."),
        ("A1 A2 A3 B1 B2 B3", 1, "....X.......X..o"),
        ("A4 B4", 1, "....X.......X.oo"),
        ("A1 A2 A3 A4 B1 B2 B3 B4", 2, "x.o.x.o.x.o.x.oo"),
        ("A1 A3 B1 B3", 3, "..o..xo...o..x.."),
        ("A2 A4 B2 B4", 3, "..o..xo..x.x..xx"),
        // C, Am, F, G
        ("A1 B2", 4, "C2! - - - - - . . G2 - - - C2 - . ."),
        ("A2", 4, "A1! - - - - - . . E2 - - - A1 - . ."),
        ("A3 B1", 4, "F2! - - - - - . . C2 - - - F2 - . ."),
        ("A4 B4", 4, "G2! - - - - - . . D2 - - - B1 - . ."),
        ("B3", 4, "D2! - - - - - . . A2 - - - D2 - . ."),
        ("A1 B2", 7, "C4:M - - - - - - - - - - - - - - -"),
        ("A2", 7, "A3:m - - - - - - - - - - - - - - -"),
        ("A3 B1", 7, "C4:M5 - - - - - - - - - - - - - - -"),
        ("A4 B4", 7, "B3:M3 - - - - - - - - - - - - - - -"),
        ("B3", 7, "D4:m - - - - - - - - - - - - - - -"),
        ("A1 B2", 6, "C4 . G4 . E4 . G4 . C5 . G4 . E4 . G4 ."),
        ("A2", 6, "A3 . E4 . C4 . E4 . A4 . E4 . C4 . E4 ."),
        ("A3 B1", 6, "F3 . C4 . A3 . C4 . F4 . C4 . A3 . C4 ."),
        ("A4 B4", 6, "G3 . D4 . B3 . D4 . G4 . D4 . B3 . D4 ."),
        ("B3", 6, "D4 . A4 . F4 . A4 . D5 . A4 . F4 . A4 ."),
        ("A1", 5, "E4 - - - G4/s25 - - - C5 - - - B4/s75 - A4 -"),
        ("A2", 5, "A4 - - - - - C5/s25 - A4 - - - G4/s75 - - -"),
        ("A3", 5, "F4/s25 - - - A4 - - - C5/s100 - - - A4 - - -"),
        ("A4", 5, "B4 - - - - - D5/s75 - G4/s25 - - - - - . ."),
        ("B1", 5, "C5!/s100 - - - A4/s75 - - - F4 - A4 - C5/s25 - - -"),
        ("B2", 5, "E5! - - - - - D5/s75 - C5/s25 - - - G4/s0 - - -"),
        ("B3", 5, "D5! - - - F5/s100 - - - E5/s75 - D5 - A4/s25 - - -"),
        ("B4", 5, "B4/s75 - - - - - - - D5 - - - G4/s0 - - -"),
    ],
    rows: &[
        ("A1", 1, ".......1", 0),
        ("A2", 1, "......11", 0),
        ("A3", 1, "..1...11", 0),
        ("A4", 1, "..1...11", 0),
        ("A1", 1, "..1.1111", 0),
        ("A2", 1, "..1.1111", 0),
        ("A3", 1, "..111111", 0),
        ("A4", 1, "..111111", 0),
        ("B1", 1, ALL, 0),
        ("B2", 1, ALL, 0),
        ("B3", 1, ALL, 0),
        ("B4", 1, ALL, 0),
        ("A1", 1, "1.111111", 0),
        ("A2", 1, "1.111111", 0),
        ("A3", 1, "1.111111", 0),
        ("A4", 1, ALL, 0),
        ("B1", 1, ALL, 0),
        ("B2", 1, ALL, 0),
        ("B3", 1, ALL, 0),
        ("B4", 1, ALL, 0),
        // Only the voice and the organ.
        ("A1", 1, ".....1.1", 0),
        ("A2", 1, ".....1.1", 0),
        ("A3", 1, ".....111", 0),
        ("A4", 1, ".1...111", 0),
        ("B1", 1, ALL, 2),
        ("B2", 1, ALL, 2),
        ("B3", 1, ALL, 2),
        ("B4", 1, ALL, 2),
        ("A1", 1, ".....111", 2),
    ],
    sections: &[(0, "Intro"), (4, "Verse"), (8, "Chorus"), (12, "Verse"), (16, "Chorus"), (20, "Break"), (24, "Chorus"), (28, "End")],
};
