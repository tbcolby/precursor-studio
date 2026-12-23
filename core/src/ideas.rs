//! Help with the tune: which chords fit, how to spread a rhythm evenly, how notes
//! follow the chords, and surprises. Works on a song and nothing else, and the same
//! dice always give the same tune.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::math::Noise;
use crate::song::*;

/// Bars that belong together: A1 to A4.
pub const BARS: usize = 4;
/// Places for chords in them, two a bar.
pub const SLOTS: usize = 2 * BARS;
const HALF: usize = STEPS / 2;

// ---- Rhythm ----

/// Is there a hit on this step, if `hits` are spread as evenly as they go over `out_of`
/// steps, again and again, and all of it starts `turn` steps late?
pub fn spread(hits: usize, out_of: usize, turn: usize, step: usize) -> bool {
    let n = out_of.max(1);
    (step + n - turn % n) % n * hits.min(n) % n < hits.min(n)
}

// ---- Chords ----

/// The seven notes a key builds its chords from, as semitones above its first.
/// Scales with fewer notes borrow from the one they are part of.
pub fn seven(scale: u8) -> [u8; 7] {
    let from = match scale {
        0 | 6 => 1,
        7 => 2,
        s => s as usize % SCALES.len(),
    };
    let mut all = [0; 7];
    for (to, n) in all.iter_mut().zip((0..12).filter(|n| SCALES[from].1 >> n & 1 == 1)) {
        *to = n;
    }
    all
}

/// Which of [`CHORDS_ABOVE`] stands on this degree of the scale, with or without a fourth note.
pub fn shape(scale: u8, degree: usize, rich: bool) -> u8 {
    let s = seven(scale);
    let above = |by: usize| s[(degree + by) % 7] + (degree + by) as u8 / 7 * 12 - s[degree];
    let find = |notes: &[u8]| CHORDS_ABOVE.iter().position(|c| *c == notes).map(|i| i as u8);
    let (third, fifth, last, ninth) = (above(2), above(4), above(6), above(8));
    let four = if rich { find(&[0, third, fifth, last]).or_else(|| find(&[0, third, fifth, ninth])) } else { None };
    four.or_else(|| find(&[0, third, fifth])).unwrap_or(1)
}

/// The note a chord is named after: some have it above the lowest.
pub fn root(note: u8, chord: u8) -> u8 {
    note + match CHORDS_ABOVE[chord as usize % CHORDS_ABOVE.len()] {
        [0, 3, 8] => 8,
        [0, 5, 9] | [0, 5, 8] => 5,
        _ => 0,
    }
}

/// "F#m7".
pub fn chord_name(note: u8, chord: u8) -> String {
    const ENDS: [&str; 18] = ["", "", "m", "maj7", "m7", "7", "9", "m9", "sus4", "5", "m7b5", "", "", "m", "dim", "aug", "dim7", "sus2"];
    note_name(root(note, chord)).to_string() + ENDS[chord as usize % ENDS.len()]
}

/// The degree of the key a chord stands on, if it does.
pub fn degree_of(h: &Head, note: u8, chord: u8) -> Option<usize> {
    let above = (root(note, chord) + 12 - h.root) % 12;
    seven(h.scale).iter().position(|n| *n == above)
}

/// Where each chord likes to go, the best first.
pub fn leads(scale: u8, from: usize) -> &'static [usize] {
    const MAJOR: [&[usize]; 7] = [&[3, 4, 5, 1], &[4, 3], &[5, 3], &[0, 4, 1], &[0, 5], &[3, 1, 4], &[0]];
    const MINOR: [&[usize]; 7] = [&[5, 3, 6, 2], &[4], &[5, 6, 3], &[4, 0, 6], &[0, 5], &[6, 2, 3], &[0, 2]];
    const DORIAN: [&[usize]; 7] = [&[3, 6, 2], &[0, 3], &[3, 6], &[0, 6], &[0, 2], &[0], &[0, 3]];
    const MIXED: [&[usize]; 7] = [&[6, 3, 1], &[3, 6], &[3, 5], &[0, 6], &[0, 3], &[3, 6], &[3, 0]];
    /// The seventh is raised: it pulls home, and there is no chord on it to rest on.
    const HARMONIC: [&[usize]; 7] = [&[3, 5, 4], &[4], &[5, 3], &[4, 0], &[0, 5], &[3, 4], &[0]];
    let table = match scale {
        2 | 7 => MINOR,
        3 => DORIAN,
        4 => MIXED,
        5 => HARMONIC,
        _ => MAJOR,
    };
    table[from % 7]
}

/// The first of the four bars this pattern is one of.
pub fn first_bar(pattern: u8) -> usize { pattern as usize % PATTERNS / BARS * BARS }

/// The chord that is heard at a step: its lowest note and its shape. The key's own,
/// if none is written.
pub fn chord_at(song: &Song, pattern: usize, step: usize) -> (u8, u8) {
    let line = |p: usize| &song.patterns[p % PATTERNS].tracks[CHORDS];
    let h = &song.head;
    let found = line(pattern)[..=step % STEPS]
        .iter()
        .rfind(|s| s.on())
        .or_else(|| (first_bar(pattern as u8)..pattern).rev().find_map(|p| line(p).iter().rfind(|s| s.on())))
        .or_else(|| line(pattern).iter().find(|s| s.on()));
    match found {
        // One note stands for the chord the key has on it.
        Some(s) if s.chord == 0 => (s.note, degree_of(h, s.note, 0).map_or(1, |d| shape(h.scale, d, false))),
        Some(s) => (s.note, s.chord),
        None => (60 + h.root, shape(h.scale, 0, false)),
    }
}

/// The chord in each of the eight places.
pub fn slots(song: &Song, pattern: u8) -> [Option<(u8, u8)>; SLOTS] {
    core::array::from_fn(|i| {
        let line = &song.patterns[first_bar(pattern) + i / 2].tracks[CHORDS];
        line[i % 2 * HALF..][..HALF].iter().find(|s| s.on()).map(|s| (s.note, s.chord))
    })
}

/// The two chords of a bar as [`write_bar`] wants them: the same one again was only the
/// first going on.
pub fn pair(all: &[Option<(u8, u8)>; SLOTS], bar: usize) -> [Option<(u8, u8)>; 2] {
    let (a, b) = (all[bar * 2], all[bar * 2 + 1]);
    [a, b.filter(|_| a != b)]
}

/// How chords can be played.
pub const HOWS: [&str; 5] = ["held", "on the beat", "off the beat", "three three two", "running"];
const HITS: [&[usize]; 5] = [&[0], &[0, 4], &[2, 6], &[0, 3, 6], &[0, 2, 4, 6]];

/// Write the two chords of a bar. The first lasts if there is no second.
pub fn write_bar(line: &mut Line, two: [Option<(u8, u8)>; 2], how: usize, like: Step) {
    *line = [Step::EMPTY; STEPS];
    let hits = HITS[how % HITS.len()];
    for half in 0..2 {
        let Some((note, chord)) = two[half].or(if how > 0 { two[0] } else { None }) else { continue };
        for (i, at) in hits.iter().enumerate() {
            let next = hits.get(i + 1).copied().unwrap_or(HALF);
            let long = match how {
                0 if two[1].is_none() => 2 * STEPS,
                0 => 2 * HALF,
                2 => 2,
                _ => (2 * (next - at)).saturating_sub(1),
            };
            let loud = if *at == 0 || how == 2 { like.loud } else { like.loud.saturating_sub(10).max(5) };
            line[half * HALF + at] = Step { note, chord, loud, long: long as u8, ..Step::EMPTY };
        }
    }
}

/// A chord of the key as near as can be to where the hands are.
pub fn near(h: &Head, degree: usize, rich: bool, hands: i32) -> (u8, u8) {
    let (class, chord) = ((h.root + seven(h.scale)[degree % 7]) as i32, shape(h.scale, degree % 7, rich));
    // Triads can be turned round.
    let turns: &[(i32, u8)] = match chord {
        1 => &[(0, 1), (-8, 11), (-5, 12)],
        2 => &[(0, 2), (-5, 13)],
        _ => &[(0, chord)],
    };
    let middle = |note: i32, chord: u8| {
        let c = CHORDS_ABOVE[chord as usize];
        note + c.iter().map(|n| *n as i32).sum::<i32>() / c.len() as i32
    };
    let all = turns.iter().flat_map(|(by, c)| (2..8).map(move |o| (class + by + o * 12, *c)));
    let best = all.filter(|(n, _)| (LOW as i32 + 12..=HIGH as i32 - 14).contains(n)).min_by_key(|(n, c)| (middle(*n, *c) - hands).abs());
    best.map_or((60 + h.root, chord), |(n, c)| (n as u8, c))
}

/// The middle of a chord, for [`near`].
pub fn hands(chord: (u8, u8)) -> i32 {
    let c = CHORDS_ABOVE[chord.1 as usize % CHORDS_ABOVE.len()];
    chord.0 as i32 + c.iter().map(|n| *n as i32).sum::<i32>() / c.len() as i32
}

// ---- Notes that follow the chords ----

/// Ways to follow.
pub const FOLLOWS: [&str; 7] = ["as they are", "root", "root and fifth", "up", "down", "up and down", "skipping"];

/// The notes of a chord from `low` upwards, over some octaves.
fn ladder(chord: (u8, u8), low: u8, octaves: u8) -> Vec<u8> {
    let c = CHORDS_ABOVE[chord.1 as usize % CHORDS_ABOVE.len()];
    let has = |n: u8| c.iter().any(|a| (chord.0 + a) % 12 == n % 12);
    let mut all: Vec<u8> = (low..=HIGH.min(low + 12 * octaves)).filter(|n| has(*n)).collect();
    // It turns before it says the same note again.
    if all.len() > 2 && all[all.len() - 1] - all[0] == 12 * octaves {
        all.pop();
    }
    all
}

/// The `i`th note of a way to follow this chord.
fn follow(way: usize, chord: (u8, u8), low: u8, octaves: u8, i: usize) -> u8 {
    let class = root(chord.0, chord.1) % 12;
    let base = (low..low + 12).find(|n| n % 12 == class).unwrap_or(low);
    let l = ladder(chord, low, octaves);
    let n = l.len().max(1);
    let at = |i: usize| l.get(i).copied().unwrap_or(base);
    let note = match way {
        1 => base + 12 * (i / 2 % octaves.max(1) as usize) as u8,
        2 => {
            let fifth = CHORDS_ABOVE[chord.1 as usize % CHORDS_ABOVE.len()].iter().map(|a| (chord.0 + a + 12 - class) % 12).find(|a| (6..=8).contains(a));
            base + [0, fifth.unwrap_or(12), 12, fifth.unwrap_or(0)][i % if octaves > 1 { 4 } else { 2 }]
        }
        3 => at(i % n),
        4 => at(n - 1 - i % n),
        5 => {
            let round = (2 * n - 2).max(1);
            at((i % round).min(round - i % round))
        }
        _ => at([0, 2, 1, 3, 2, 4, 3, 5][i % 8] % n),
    };
    // As high as notes go, the same one lower.
    if note > HIGH { note - (note - HIGH).div_ceil(12) * 12 } else { note }
}

pub const PUSHES: [&str; 4] = ["as it is", "even", "on the beat", "off the beat"];
pub const LONGS: [&str; 4] = ["as it is", "short", "half", "full"];

/// What is asked of one track.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Idea {
    pub hits: u8,
    pub out_of: u8,
    pub turn: u8,
    pub push: u8,
    pub follow: u8,
    pub octaves: u8,
    pub long: u8,
}

impl Idea {
    /// What a track does already.
    pub fn of(line: &Line) -> Self {
        let hits = line.iter().filter(|s| s.on()).count() as u8;
        Idea { hits, out_of: STEPS as u8, turn: 0, push: 0, follow: 0, octaves: 1, long: 0 }
    }

    /// Put it in these bars. `from` is what they were, `low` where the track plays.
    pub fn write(&self, song: &mut Song, track: usize, bars: core::ops::Range<usize>, from: &[Line; BARS], like: Step, low: u8) {
        let first = bars.start;
        let steps = bars.len() * STEPS;
        let on = |i: usize| spread(self.hits as usize, self.out_of as usize, self.turn as usize, i);
        let old: Vec<Step> = bars.clone().flat_map(|b| from[b % BARS]).filter(|s| s.on()).collect();
        let (mut count, mut since, mut chord) = (0, 0, (0, 0));
        for b in bars.clone() {
            song.patterns[b].tracks[track] = [Step::EMPTY; STEPS];
        }
        for i in (0..steps).filter(|i| on(*i)) {
            let gap = (i + 1..steps).find(|n| on(*n)).unwrap_or(steps) - i;
            let was = old.get(count % old.len().max(1)).copied().unwrap_or(like);
            let loud = match (self.push, i % 4) {
                (0, _) => was.loud,
                (1, _) | (2, 2) | (3, 0) => 78,
                (2, 0) | (3, 2) => 95,
                _ => 60,
            };
            let mut s = Step { loud, ..was };
            if self.follow > 0 && track >= DRUMS {
                let now = chord_at(song, first + i / STEPS, i % STEPS);
                if now != chord {
                    (chord, since) = (now, 0);
                }
                s.note = follow(self.follow as usize, chord, low, self.octaves, since);
                (s.slide, s.chord) = (false, 0);
            }
            let full = (2 * gap).min(2 * STEPS) as u8;
            s.long = match self.long {
                0 if self.follow == 0 => was.long,
                1 => 1,
                2 => (full / 2).max(1),
                _ => full,
            };
            song.patterns[first + i / STEPS].tracks[track][i % STEPS] = s;
            (count, since) = (count + 1, since + 1);
        }
    }
}

// ---- Surprises ----

/// Kinds of beat, so that the drums of a band agree.
pub const FEELS: usize = 5;
/// Kick, snare and hat; capitals are loud, letters loud enough, `g` a ghost.
const BEATS: [[&[u8; STEPS]; 3]; FEELS] = [
    // Four on the floor.
    [b"X...X...X...X...", b"....X.......X...", b"..X...X...X...X."],
    [b"X......x..X.....", b"....X.......X..g", b"X.x.X.x.X.x.X.x."],
    // Broken.
    [b"X..x......X..x..", b"....X..g.g..X...", b"XgxgXgxgXgxgXgxg"],
    // Half as fast.
    [b"X.....x.........", b"........X.......", b"X.xgX.x.X.xgX.xx"],
    // Rolling.
    [b"X..x..x...x...x.", b"....X..x....X...", b"x.gXx.gXx.gXx.gX"],
];

struct Dice(Noise);

impl Dice {
    fn up_to(&mut self, n: usize) -> usize { (self.0.word() >> 8) as usize % n.max(1) }
    /// True this many times in a hundred.
    fn odds(&mut self, of: usize) -> bool { self.up_to(100) < of }
    /// The first ones more often than the last.
    fn early<T: Copy>(&mut self, from: &[T]) -> T {
        let n = self.up_to(from.len()).min(self.up_to(from.len()));
        from[n]
    }
}

/// Where a track is allowed to write, and with what.
#[derive(Clone, Copy)]
pub struct Place {
    pub track: usize,
    pub first: usize,
    pub bars: usize,
    /// The lowest note the track plays, for tracks with notes.
    pub low: u8,
    pub like: Step,
}

/// Write something new for one track. It fits the key, and what the others play.
pub fn surprise(song: &mut Song, at: Place, seed: u32, feel: Option<usize>) {
    let mut d = Dice(Noise::new(seed ^ (at.track as u32) << 20));
    // The first numbers of near seeds are alike.
    for _ in 0..8 {
        d.0.word();
    }
    let feel = feel.unwrap_or_else(|| d.up_to(FEELS));
    match at.track {
        0..DRUMS => drums(song, at, &mut d, feel),
        DRUMS => bass(song, at, &mut d),
        CHORDS => chords(song, at, &mut d),
        // Half the time it plays the chords one note after another.
        6 if d.odds(50) => {
            let idea = Idea {
                hits: d.early(&[8, 6, 5, 10]),
                out_of: STEPS as u8,
                turn: d.early(&[0, 2]),
                push: 2,
                follow: d.early(&[3, 5, 6, 4]),
                octaves: 1 + d.odds(40) as u8,
                long: 2,
            };
            idea.write(song, at.track, at.first..at.first + at.bars, &[[Step::EMPTY; STEPS]; BARS], at.like, at.low);
        }
        _ => tune(song, at, &mut d),
    }
}

fn drums(song: &mut Song, at: Place, d: &mut Dice, feel: usize) {
    let like = Step { note: at.like.note, ..Step::EMPTY };
    let (hits, out_of) = d.early(&[(3, 8), (5, 16), (7, 16), (3, 16), (5, 8)]);
    let turn = d.up_to(4);
    // Some of the beat is moved, the same way in every bar.
    let (mut extra, more) = (2 * d.up_to(8) + 1, d.odds(50));
    if at.track == 1 && matches!(extra, 3 | 5 | 11 | 13) {
        extra = 7;
    }
    for bar in 0..at.bars {
        let last = bar + 1 == at.bars && at.bars > 1;
        let mut line = [Step::EMPTY; STEPS];
        for (i, s) in line.iter_mut().enumerate() {
            let mut loud = match at.track {
                3 if spread(hits, out_of, turn, i) => if i % 4 == turn % 4 { 78 } else { 60 },
                3 => 0,
                t => match BEATS[feel % FEELS][t][i] {
                    b'X' => 92,
                    b'x' => 72,
                    b'g' => 38,
                    _ => 0,
                },
            };
            if more && i == extra && loud == 0 && at.track < 3 {
                loud = [64, 34, 50][at.track];
            }
            // The end of the fourth bar leads back.
            if last && i >= 12 {
                loud = match at.track {
                    0 if i == 14 => 80,
                    1 => [80, 48, 66, 92][i - 12],
                    _ => loud,
                };
            }
            if loud > 0 {
                *s = Step { loud, ..like };
            }
        }
        if at.track == 2 && last {
            line[14].roll = 3;
            line[14].loud = 80;
        }
        song.patterns[at.first + bar].tracks[at.track] = line;
    }
}

fn bass(song: &mut Song, at: Place, d: &mut Dice) {
    let kind = d.up_to(4);
    let (hits, turn) = (d.early(&[5, 6, 7, 3]), d.early(&[0, 0, 2]));
    let h = song.head;
    let scale = if h.scale == 0 { 1 } else { h.scale };
    for bar in 0..at.bars {
        let p = at.first + bar;
        let kick = song.patterns[p].tracks[0];
        let with_kick = kick.iter().filter(|s| s.on()).count() >= 2;
        let on = |i: usize| match kind {
            // With the kick, or on every other step, or spread.
            0 | 1 if with_kick => kick[i].on() || kind == 1 && i % 8 == 6,
            2 => i % 2 == 0,
            _ => i == 0 || spread(hits, STEPS, turn, i),
        };
        let mut line = [Step::EMPTY; STEPS];
        for i in (0..STEPS).filter(|i| on(*i)) {
            let now = chord_at(song, p, i);
            let class = root(now.0, now.1) % 12;
            let base = (at.low..at.low + 12).find(|n| n % 12 == class).unwrap_or(at.low);
            let gap = (i + 1..STEPS).find(|n| on(*n)).unwrap_or(STEPS) - i;
            let mut note = match (i, d.up_to(10)) {
                (0 | HALF, _) => base,
                (_, 0..=1) => follow(2, now, at.low, 1, 1),
                (_, 2..=4) => base + 12,
                _ => base,
            };
            // The last note before a new chord steps towards it.
            let then = chord_at(song, if bar + 1 < at.bars { p + 1 } else { at.first }, 0);
            if i + gap >= STEPS && i > HALF {
                let to = root(then.0, then.1) % 12;
                if to != class {
                    let to = (at.low..at.low + 12).find(|n| n % 12 == to).unwrap_or(at.low);
                    note = next_note(to, if to > base && to > at.low + 1 { -1 } else { 1 }, h.root, scale);
                }
            }
            let long = (2 * gap).min(12) as u8;
            line[i] = Step { note, loud: if i % 4 == 0 { 86 } else { 74 }, long: if kind == 2 { 1 + (i % 4 == 0) as u8 } else { long.saturating_sub(1).max(1) }, ..Step::EMPTY };
        }
        song.patterns[p].tracks[at.track] = line;
    }
}

fn chords(song: &mut Song, at: Place, d: &mut Dice) {
    let h = song.head;
    let good = |c: &usize| !matches!(shape(h.scale, *c, false), 14 | 15);
    let mut way = [0; BARS];
    for _ in 0..60 {
        way[0] = d.early(&[0, 0, 5, 3]);
        for i in 1..BARS {
            way[i] = d.early(leads(h.scale, way[i - 1]));
        }
        let mut kinds = way;
        kinds.sort_unstable();
        let many = 1 + kinds.windows(2).filter(|w| w[0] != w[1]).count();
        // The end leads back to the start, home is in it, and it goes places.
        if way.iter().all(good) && many >= 3 && way.contains(&0) && way[3] != way[0] && leads(h.scale, way[3]).contains(&way[0]) {
            break;
        }
        way = [0, 3, 0, 4];
    }
    let (rich, how) = (d.odds(45), d.early(&[0, 0, 3, 2, 1]));
    let mut at_hand = at.low as i32 + 7;
    // Sometimes the last bar takes two steps.
    let between = leads(h.scale, way[3]).iter().copied().find(|c| good(c) && *c != way[0] && leads(h.scale, *c).contains(&way[0]));
    let two = between.filter(|_| d.odds(40));
    for (bar, degree) in way.into_iter().enumerate().take(at.bars) {
        let mut one = |c: usize| {
            let chord = near(&h, c, rich, at_hand);
            // Stay about here, whatever the way there.
            at_hand = (hands(chord) + at.low as i32 + 7) / 2;
            Some(chord)
        };
        let pair = [one(degree), if bar == 3 { two.and_then(&mut one) } else { None }];
        write_bar(&mut song.patterns[at.first + bar].tracks[CHORDS], pair, how, at.like);
    }
}

/// Rhythms of a bar that a tune can have: where notes begin.
const TUNES: [&[usize]; 9] =
    [&[0, 4, 8, 12], &[0, 6, 8, 14], &[0, 3, 6, 8, 12], &[0, 2, 4, 8], &[4, 6, 8, 12], &[0, 6, 12], &[0, 3, 6, 10, 12], &[2, 4, 6, 8, 11, 12], &[0, 8, 10, 12, 14]];

fn tune(song: &mut Song, at: Place, d: &mut Dice) {
    let h = song.head;
    let scale = if h.scale == 0 { 1 } else { h.scale };
    // The other tune leaves room: it is told to begin elsewhere and say less.
    let second = at.track == DRUMS + 2;
    let steps: Vec<u8> = (at.low..=(at.low + 17).min(HIGH)).filter(|n| in_scale(*n, h.root, scale)).collect();
    if steps.is_empty() {
        return;
    }
    let top = steps.len() as i32 - 1;
    // A question and an answer, said twice, the second time with an ending.
    let ask = d.early(&TUNES);
    let answer = if second { TUNES[5] } else { d.early(&TUNES) };
    let mut moves = [[0i32; 8]; 2];
    let mut leap = 0i32;
    for m in moves.iter_mut().flatten() {
        // After a leap, a step back.
        *m = if leap != 0 { -leap.signum() } else { d.early(&[1, -1, 2, -1, 1, -2, 0, 3, -3, 4]) };
        leap = if m.abs() > 2 { *m } else { 0 };
    }
    let start = d.up_to(3) as i32 + top / 3;
    let mut now = start;
    for bar in 0..at.bars {
        let p = at.first + bar;
        let half = bar % 2;
        let last = bar + 1 == at.bars && at.bars > 1;
        let hits: &[usize] = if last { &[0, 4, 8] } else { [ask, answer][half] };
        let mut line = [Step::EMPTY; STEPS];
        for (k, i) in hits.iter().enumerate() {
            now = if k == 0 && half == 0 { start } else { now + moves[half][k % 8] };
            // Turn round at the ends.
            if !(0..=top).contains(&now) {
                now = (now - 2 * moves[half][k % 8]).clamp(0, top);
            }
            let gap = hits.get(k + 1).copied().unwrap_or(STEPS) - i;
            let chord = chord_at(song, p, *i);
            let c = CHORDS_ABOVE[chord.1 as usize % CHORDS_ABOVE.len()];
            let fits = |n: i32| (0..=top).contains(&n) && c.iter().any(|a| (chord.0 + a) % 12 == steps[n as usize] % 12);
            // What is heavy or long belongs to the chord.
            if (i % 8 == 0 || gap >= 4) && !fits(now) {
                now = (1..=top).flat_map(|by| [now + by, now - by]).find(|n| fits(*n)).unwrap_or(now);
            }
            let long = (2 * gap).min(16) as u8;
            line[*i] = Step { note: steps[now as usize], loud: if i % 4 == 0 { 84 } else { 72 }, long: long - (long > 2) as u8, ..Step::EMPTY };
        }
        song.patterns[p].tracks[at.track] = line;
    }
}
