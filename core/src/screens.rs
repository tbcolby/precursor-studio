//! Every screen, drawn into a [`Picture`].
// A track or a step is its number here: it picks the place on the screen too.
#![allow(clippy::needless_range_loop)]

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::engine::METER;
use crate::ideas::*;
use crate::math::{sin30, step_of, SEMITONE, SHAPES};
use crate::picture::{area, Area, Face, Ink, Picture};
use crate::song::*;
use crate::songs::SONGS;
use crate::qr::Qr;
use crate::studio::*;
use crate::voice::{kind, ratio, Kind, VOWEL_NAMES};

use Face::{Big, Bold, Huge, Small};
use Ink::{Dark, Flip, Grey, Light, Mist};

/// The canvas these screens were laid out for: four columns of 80 between two
/// margins of 8. For tests and pictures only; the app asks the device.
pub const DESIGNED_FOR: (i32, i32) = (8 + 4 * 80 + 8, 503);

const HEAD: i32 = 28;
const FOOT: i32 = 26;

pub fn draw(s: &Studio, p: &mut Picture) {
    p.clear();
    match s.page {
        Page::Beat => beat(s, p),
        Page::Ideas => ideas(s, p),
        Page::Sound => sound(s, p),
        Page::Tapes => tapes(s, p),
        Page::Song => song(s, p),
        Page::Songs => songs(s, p),
        Page::Mixer => mixer(s, p),
        Page::Stage => stage(s, p),
        Page::Check => check(s, p),
        Page::Away => away(s, p),
        Page::Metronome => metronome(s, p),
        Page::Tuner => tuner(s, p),
        Page::Help => return help(s, p),
    }
    header(s, p);
    footer(s, p);
    if let Some(at) = s.lesson.filter(|_| s.naming.is_none() && !s.asking) {
        card(s, p, LESSON[at], at, LESSON.len());
    }
    if let Some(at) = s.hello.filter(|_| s.naming.is_none()) {
        card(s, p, HELLO[at], at, HELLO.len());
    }
    if s.asking {
        let own = s.shelf.get(s.pick.wrapping_sub(SONGS.len() + 1)).map_or("this song", |n| n.as_str());
        question(p, &format!("Delete {own}?"), "A comma brings it back, if it comes next.", "Enter: delete   Any other key: keep it");
    }
    if let Some(name) = &s.naming {
        let a = question(p, "Name of the song", "", "Enter: keep it   F4: as it was");
        let line = area(a.x0 + 16, a.y0 + 36, a.x1 - a.x0 - 32, 26);
        p.frame(line, 1, Dark);
        let x = p.text(line.x0 + 8, line.y0 + 9, Bold, Dark, name);
        p.fill(area(x + 1, line.y0 + 6, 2, 14), Dark);
    }
}

/// A box in the middle, for a question.
fn question(p: &mut Picture, title: &str, more: &str, keys: &str) -> Area {
    let (w, h) = p.size();
    let a = area(22, h / 2 - 54, w - 44, 104);
    p.fade(HEAD, h - FOOT);
    p.pill(area(a.x0 - 4, a.y0 - 4, w - 36, 112), Light);
    p.pill(a, Dark);
    p.pill(a.inside(2), Light);
    p.text(a.x0 + 16, a.y0 + 16, Bold, Dark, title);
    p.text(a.x0 + 16, a.y0 + 38, Small, Dark, more);
    p.text(a.x0 + 16, a.y1 - 24, Small, Dark, keys);
    a
}

fn header(s: &Studio, p: &mut Picture) {
    let w = p.size().0;
    p.fill(area(0, 0, w, HEAD), Dark);
    let h = &s.song.head;
    p.text(10, 10, Bold, Light, h.name.as_str());
    let mut x = w - 10;
    let mut put = |face, t: &str| {
        x -= Picture::width(t, face);
        p.text(x, 10, face, Light, t);
        x -= 12;
    };
    put(Bold, if s.playing() { "▶" } else { "■" });
    put(Small, &format!("{} bpm", h.tempo));
    if s.playing() && s.look.song && !s.checking && s.other.is_none() {
        let name = h.section_name(s.look.row as usize);
        put(Small, &if name.is_empty() { format!("part {} of {}", s.look.row + 1, h.row_count) } else { name });
    } else if s.page == Page::Song {
        put(Small, &format!("{} parts, {}", h.row_count, time_text(s.song.seconds())));
    }
    if s.silent {
        put(Small, "no sound here");
    }
    if s.write {
        put(Bold, "● writing");
    }
}

fn footer(s: &Studio, p: &mut Picture) {
    let (w, h) = p.size();
    let y = h - FOOT;
    p.fill(area(0, y, w, 1), Dark);
    let back = if s.lesson.is_some() { "End" } else if s.page == Page::Beat { "Leave" } else { "Back" };
    let mut before = false;
    let second = if matches!(s.page, Page::Sound | Page::Tapes) { "Tapes" } else { "Sound" };
    let first = if matches!(s.page, Page::Beat | Page::Ideas) { "Ideas" } else { "Beat" };
    let third = if matches!(s.page, Page::Song | Page::Songs | Page::Metronome | Page::Tuner) { "Songs" } else { "Song" };
    for (i, (name, on)) in
        [(first, matches!(s.page, Page::Beat | Page::Ideas)), (second, matches!(s.page, Page::Sound | Page::Tapes)), (third, matches!(s.page, Page::Song | Page::Songs)), (back, false)]
            .into_iter()
            .enumerate()
    {
        let a = area(i as i32 * w / 4, y, w / 4, FOOT);
        if on {
            p.fill(a, Dark);
        }
        if i > 0 && !on && !before {
            p.fill(area(a.x0, y + 7, 1, FOOT - 13), Dark);
        }
        before = on;
        let ink = if on { Light } else { Dark };
        let key = format!("F{}", i + 1);
        let wide = Picture::width(&key, Small) + 6 + Picture::width(name, Bold);
        let x = p.text(a.x0 + (w / 4 - wide) / 2, y + 9, Small, ink, &key);
        p.text(x + 5, y + 9, Bold, ink, name);
    }
    let hint = match s.page {
        _ if !s.say.is_empty() => s.say.as_str(),
        _ if s.lesson.is_some() => "F4: end the lesson   ?: all keys",
        _ if s.hello == Some(0) => "Space: play and stop   Enter: a new song   ?: all keys",
        Page::Beat if s.block().is_some() => "C: copy   n m: change   Backspace: empty   B: let go",
        Page::Beat if s.top => "Enter: into the pattern   C: copy   V: paste",
        Page::Beat if s.playing() => "Space: stop   Enter: step on or off   ?: all keys",
        Page::Beat => "Space: play   Enter: step on or off   ?: all keys",
        Page::Ideas if s.track == CHORDS => "letters: a chord   ←→ place   ↑↓ how   ?: all keys",
        Page::Ideas => "↑↓ choose   ←→ turn   Backspace: as it was",
        Page::Sound if s.hold => "↑↓ change this step only   v: let go",
        Page::Sound => "←→ choose   ↑↓ turn   v: this step   F2: recordings",
        Page::Tapes if s.reel().is_none() => "↑↓ choose   ←→ which   Enter: do it",
        Page::Tapes => "↑↓ choose   ←→ turn   letters: play   Enter: do it",
        Page::Song if s.setting == Some(0) => "Enter: type a name   ←→↑↓ move",
        Page::Song if s.setting.is_some() => "n m: less, more   ←→↑↓ move",
        Page::Song if s.stretch().is_some() => "C: copy   n m: change   Backspace: remove   B: let go",
        Page::Song if s.row >= s.song.head.row_count as usize => "Enter: one more part   V: paste   F3: more songs",
        Page::Song if s.top => "Enter: open it   b: next thing   n m: change   B: mark",
        Page::Song => "Enter: on or off   n m: change   F3: songs   c: take away",
        Page::Songs => "Enter: open   c: take away   Backspace: delete your own",
        Page::Mixer if s.fader >= TRACKS => "↑↓ turn   b: balance   c: sound check",
        Page::Mixer => "↑↓ level   n m: echo   v: only this   b: balance",
        Page::Metronome => "↑↓ choose   ←→ change   Enter: tap the tempo",
        Page::Tuner => "←→ ↑↓ another note   1-6: guitar strings",
        Page::Away if s.door_wanted() => "Enter: shut the door",
        Page::Away => "←→ squares   Enter: open the door   F3: back",
        Page::Check => "Any F key: back to the mixer",
        _ => "1-8: silence one   ←→ scene   ↑↓ sweep   ?: all keys",
    };
    p.text(10, y - 15, Small, Dark, hint);
}

fn key_cap(p: &mut Picture, x: i32, y: i32, c: &str) {
    p.pill(area(x, y, 13, 15), Dark);
    p.middle(x + 7, y + 4, Small, Light, c);
}

// ---- Beat ----

const GRID: i32 = 72;
const TALL: i32 = 28;
const LEFT: i32 = 62;

/// Left edge of a step: sixteen of 16 dots, and a little air after each beat.
fn step_x(i: usize) -> i32 { LEFT + i as i32 * 16 + i as i32 / 4 * 4 }

fn beat(s: &Studio, p: &mut Picture) {
    let w = p.size().0;
    // Patterns.
    for i in 0..PATTERNS {
        let a = area(8 + i as i32 * 20 + i as i32 / 4, 36, 18, 20);
        let full = !s.song.patterns[i].is_empty();
        let here = i == s.pattern as usize;
        if here {
            p.pill(a, Dark);
        } else if full {
            p.pill(a, Dark);
            p.pill(a.inside(1), Light);
        }
        let ink = if here { Light } else { Dark };
        if full || here {
            p.middle(a.x0 + 9, a.y0 + 6, Small, ink, &Studio::pattern_label(i as u8));
        } else {
            p.fill(area(a.x0 + 8, a.y0 + 9, 2, 2), Dark);
        }
        if s.playing() && s.look.pattern == i as u8 {
            p.fill(area(a.x0, a.y1 + 2, 18, 3), Dark);
        } else if s.queued == Some(i as u8) {
            p.fill(area(a.x0, a.y1 + 2, 18, 3), Grey);
        }
        if s.top && here {
            p.frame(area(a.x0 - 3, a.y0 - 3, 24, 26), 2, Dark);
        }
    }
    let heard = s.heard_step();
    if let Some(i) = heard {
        p.fill(area(step_x(i) + 1, GRID - 6, 14, 3), Dark);
    }
    for t in 0..TRACKS {
        let y = GRID + t as i32 * TALL;
        let here = t == s.track && !s.top;
        let muted = s.mutes >> t & 1 == 1;
        if here {
            p.pill(area(4, y + 2, 54, TALL - 4), Dark);
        }
        let ink = if here { Light } else { Dark };
        p.text(8, y + 9, Small, ink, &(t + 1).to_string());
        let x = p.text(17, y + 9, if here { Bold } else { Small }, ink, TRACK_NAMES[t]);
        if muted {
            p.fill(area(8, y + 13, x - 8, 1), ink);
        }
        let line = &s.song.patterns[s.pattern as usize].tracks[t];
        let (low, high) = line.iter().filter(|s| s.on()).fold((HIGH, LOW), |(a, b), s| (a.min(s.note), b.max(s.note)));
        for (i, step) in line.iter().enumerate() {
            let a = area(step_x(i), y + 1, 15, TALL - 3);
            if step.on() {
                cell(p, a, step, t < DRUMS, low, high, line, i, muted);
            } else {
                p.fill(area(a.x0 + 7, a.y1 - 4, 2, 2), Dark);
            }
            if heard == Some(i) {
                p.fill(area(a.x0, a.y1, 15, 1), Dark);
            }
        }
        if t == DRUMS - 1 {
            p.fill(area(LEFT, y + TALL - 1, 268, 1), Grey);
        }
    }
    if let Some(((t0, t1), (s0, s1))) = s.block() {
        // A row of dashes round what is marked.
        let a = area(step_x(s0) - 1, GRID + t0 as i32 * TALL, step_x(s1) + 16 - step_x(s0) + 1, (t1 - t0 + 1) as i32 * TALL - 1);
        for x in (a.x0..a.x1).filter(|x| x % 6 < 4) {
            p.fill(area(x, a.y0 - 1, 1, 2), Dark);
            p.fill(area(x, a.y1 - 1, 1, 2), Dark);
        }
        for y in (a.y0..a.y1).filter(|y| y % 6 < 4) {
            p.fill(area(a.x0 - 1, y, 2, 1), Dark);
            p.fill(area(a.x1 - 1, y, 2, 1), Dark);
        }
    }
    if !s.top {
        let a = area(step_x(s.step) - 1, GRID + s.track as i32 * TALL, 17, TALL - 1);
        p.frame(area(a.x0 - 1, a.y0 - 1, 19, TALL + 1), 1, Light);
        p.frame(a, 2, Dark);
    }
    // What the step is.
    let y = GRID + 8 * TALL + 9;
    details(s, p, y);
    piano(s, p, area(8, y + 45, w - 16, 104));
}

#[allow(clippy::too_many_arguments)]
fn cell(p: &mut Picture, a: Area, step: &Step, drum: bool, low: u8, high: u8, line: &Line, i: usize, muted: bool) {
    let ink = if muted { Grey } else { Dark };
    let h = a.y1 - a.y0;
    if drum {
        // As tall as it is loud, split into its hits.
        let tall = 6 + step.loud as i32 * (h - 8) / 100;
        let n = step.roll.clamp(1, 4) as i32;
        let each = (12 - (n - 1)) / n;
        for k in 0..n {
            p.fill(area(a.x0 + 2 + k * (each + 1), a.y1 - 2 - tall, each, tall), ink);
        }
    } else {
        // Higher notes sit higher; the bar is as long as the note.
        let span = (high - low).max(7) as i32;
        let y = a.y1 - 7 - (step.note - low) as i32 * (h - 10) / span;
        let until = line[i + 1..].iter().position(Step::on).map_or(STEPS, |n| i + 1 + n);
        let end = (i + (step.long as usize).div_ceil(2)).min(until).max(i + 1) - 1;
        let right = step_x(end) + if step.long < 2 { 8 } else { 14 };
        let thick = if step.loud > 85 { 5 } else if step.loud > 55 { 4 } else { 3 };
        let n = CHORDS_ABOVE[step.chord as usize % CHORDS_ABOVE.len()].len() as i32;
        if n > 1 {
            for k in 0..n.min(4) {
                p.fill(area(a.x0 + 1, a.y1 - 4 - k * 5, right - a.x0 - 1, 3), ink);
            }
        } else {
            p.fill(area(a.x0 + 1, y, right - a.x0 - 1, thick), ink);
            for k in 1..step.roll as i32 {
                p.fill(area(a.x0 + 1 + k * 13 / step.roll as i32, y, 1, thick), Light);
            }
        }
        if step.slide {
            p.line((a.x0 - 3, y + 4), (a.x0 + 1, y), ink);
        }
    }
    if step.held.iter().any(|h| *h != FREE) {
        p.fill(area(a.x0 + 6, a.y0, 4, 2), Dark);
        p.fill(area(a.x0 + 7, a.y0 + 2, 2, 1), Dark);
    }
}

fn long_text(long: u8) -> String {
    match (long / 2, long % 2) {
        (0, _) => "half".into(),
        (n, 0) => n.to_string(),
        (n, _) => format!("{n} 1/2"),
    }
}

/// "F#3".
pub fn full_note(note: u8) -> String { format!("{}{}", note_name(note), octave(note)) }

fn details(s: &Studio, p: &mut Picture, y: i32) {
    let w = p.size().0;
    let step = s.here();
    let n = s.details();
    p.fill(area(8, y, w - 16, 1), Dark);
    if s.top || !step.on() {
        let t = if s.top {
            format!("Pattern {}. ←→ picks another.", Studio::pattern_label(s.pattern))
        } else {
            format!("Step {} is empty. Enter puts {} here.", s.step + 1, TRACK_NAMES[s.track].to_lowercase())
        };
        p.text(8, y + 16, Small, Dark, &t);
        return;
    }
    let wide = (w - 16) / n as i32;
    for i in 0..n {
        let value = match i {
            0 if s.pieces() > 1 => format!("{} of {}", (step.note as i32 - 60).rem_euclid(s.pieces() as i32) + 1, s.pieces()),
            0 if s.track < DRUMS => match step.note as i32 - 60 {
                0 => "as is".into(),
                n if n > 0 => format!("+{n}"),
                n => n.to_string(),
            },
            0 => full_note(step.note),
            1 => step.loud.to_string(),
            2 => long_text(step.long),
            3 => step.roll.to_string(),
            4 => if step.slide { "yes" } else { "no" }.into(),
            _ => CHORD_NAMES[step.chord as usize % CHORD_NAMES.len()].into(),
        };
        let a = area(8 + i as i32 * wide, y + 5, wide - 3, 32);
        let on = i == s.detail.min(n - 1);
        if on {
            p.pill(a, Dark);
        }
        let ink = if on { Light } else { Dark };
        p.text(a.x0 + 6, a.y0 + 5, Small, ink, if i == 0 && s.pieces() > 1 { "Slice" } else if i == 0 && s.track < DRUMS { "Tune" } else { DETAILS[i] });
        p.text(a.x0 + 6, a.y0 + 18, Bold, ink, &value);
    }
}

/// The two rows of letters, as whatever they play.
fn piano(s: &Studio, p: &mut Picture, a: Area) {
    let struck = |c: char| s.struck == Some(c);
    // The note the track plays right now lights up too.
    let sounding = s.playing().then(|| s.song.patterns[s.look.pattern as usize % PATTERNS].tracks[s.track][s.look.step as usize % STEPS]);
    let now = sounding.filter(|x| x.on() && s.mutes >> s.track & 1 == 0).map(|x| x.note);
    let n = s.pieces();
    if n > 1 {
        // A recording in pieces: the keys that have one, in their order.
        p.text(a.x0, a.y0 + 1, Small, Dark, &format!("{n} slices. Each letter plays one."));
        for (i, c) in LOWER.chars().chain(UPPER.chars()).take(n).enumerate() {
            let b = area(a.x0 + i as i32 % 9 * 35 + 2, a.y0 + 14 + i as i32 / 9 * 41, 33, 38);
            let on = struck(c) || now.is_some_and(|m| (m as i32 - 60).rem_euclid(n as i32) == i as i32);
            p.pill(b, Dark);
            if !on {
                p.pill(b.inside(1), Light);
            }
            let ink = if on { Light } else { Dark };
            p.middle(b.x0 + 16, b.y0 + 8, Bold, ink, &(i + 1).to_string());
            p.middle(b.x0 + 16, b.y0 + 24, Small, ink, &c.to_string());
        }
        return;
    }
    if s.track < DRUMS {
        for (i, (c, up)) in LOWER.chars().zip(UPPER.chars()).take(DRUMS).enumerate() {
            let b = area(a.x0 + i as i32 * 80, a.y0 + 8, 76, 78);
            let on = struck(c) || struck(up);
            p.pill(b, Dark);
            if !on {
                p.pill(b.inside(if i == s.track { 3 } else { 1 }), Light);
            }
            let ink = if on { Light } else { Dark };
            p.middle(b.x0 + 38, b.y0 + 16, Bold, ink, TRACK_NAMES[i]);
            key_cap(p, b.x0 + 18, b.y0 + 48, &c.to_string());
            key_cap(p, b.x0 + 44, b.y0 + 48, &up.to_string());
            p.middle(b.x0 + 25, b.y0 + 35, Small, ink, "soft");
            p.middle(b.x0 + 51, b.y0 + 35, Small, ink, "loud");
        }
        return;
    }
    let h = &s.song.head;
    if h.scale > 0 {
        // Only the notes that fit.
        for (row, keys) in [UPPER, LOWER].into_iter().enumerate() {
            for (i, c) in keys.chars().enumerate() {
                let b = area(a.x0 + i as i32 * 32 + row as i32 * 8, a.y0 + 14 + row as i32 * 41, 30, 38);
                let Some((_, note)) = s.letter(c) else { continue };
                let on = struck(c) || now == Some(note);
                p.pill(b, Dark);
                if !on {
                    p.pill(b.inside(if note % 12 == h.root { 3 } else { 1 }), Light);
                }
                let ink = if on { Light } else { Dark };
                p.middle(b.x0 + 15, b.y0 + 8, Bold, ink, note_name(note));
                p.middle(b.x0 + 15, b.y0 + 24, Small, ink, &c.to_string());
            }
        }
        let t = format!("{} {}, from {}", note_name(h.root), SCALES[h.scale as usize].0, s.letter('a').map_or(String::new(), |n| full_note(n.1)));
        p.text(a.x0, a.y0 + 1, Small, Dark, &t);
        p.right(a.x1, a.y0 + 1, Small, Dark, "z x: lower, higher");
        return;
    }
    p.text(a.x0, a.y0 + 1, Small, Dark, &format!("Any note, from {}", s.letter('a').map_or(String::new(), |n| full_note(n.1))));
    p.right(a.x1, a.y0 + 1, Small, Dark, "z x: lower, higher");
    let white = |i: i32| area(a.x0 + i * 35 + 2, a.y0 + 14, 34, 80);
    for (i, c) in LOWER.chars().enumerate() {
        let b = white(i as i32);
        let note = s.letter(c);
        let on = struck(c) || note.is_some_and(|n| now == Some(n.1));
        p.pill(b, Dark);
        if !on {
            p.pill(b.inside(1), Light);
        }
        p.middle(b.x0 + 17, b.y1 - 14, Small, if on { Light } else { Dark }, &c.to_string());
    }
    for (c, at) in [('w', 1), ('e', 2), ('t', 4), ('y', 5), ('u', 6), ('o', 8), ('p', 9)] {
        let b = area(white(at).x0 - 12, a.y0 + 14, 23, 48);
        let on = struck(c) || s.letter(c).is_some_and(|n| now == Some(n.1));
        p.fill(b, Dark);
        if on {
            p.fill(b.inside(2), Light);
        }
        p.middle(b.x0 + 12, b.y1 - 14, Small, if on { Dark } else { Light }, &c.to_string());
    }
}

// ---- Sound ----

/// What a knob says.
fn reading(patch: &Patch, k: usize) -> String {
    let v = patch.knobs[k];
    match (patch.machine, k) {
        (Machine::Wave, 0) => {
            let at = v as usize * (SHAPES.len() - 1);
            SHAPES[(at + 50) / 100].into()
        }
        (Machine::Fm, 0) => ratio(v).1.into(),
        (Machine::Skin, 1) => ["middle", "between", "edge"][(v as usize + 16) / 39].into(),
        (Machine::Organ, 0) => ["flute", "jazz", "gospel", "church", "full"][(v as usize + 12) / 25].into(),
        (Machine::Sing, 0 | 1) => VOWEL_NAMES[(v as usize + 12) / 25].into(),
        (Machine::Sing, 2) => ["child", "small", "grown", "large", "giant"][(v as usize + 12) / 25].into(),
        (Machine::Tape(_), 0 | 1) => format!("{v}%"),
        (Machine::Tape(_), 2) if v >= 90 => "hits".into(),
        (Machine::Tape(_), 2) => cuts_text(v, CUTS[(v as usize + 10) / 20]),
        (Machine::Tape(_), 3) => way_text(v).into(),
        (_, knob::KIND) => match kind(v) {
            Kind::Low => "low",
            Kind::Band => "band",
            Kind::High => "high",
        }
        .into(),
        (_, knob::WOBBLE) if v == 50 => "off".into(),
        (_, knob::WOBBLE) if v < 50 => format!("cut {}", (50 - v) * 2),
        (_, knob::WOBBLE) => format!("tune {}", (v - 50) * 2),
        (_, knob::SWEEP) => match v as i32 * 2 - 100 {
            0 => "off".into(),
            n if n > 0 => format!("+{n}"),
            n => n.to_string(),
        },
        _ => v.to_string(),
    }
}

fn sound(s: &Studio, p: &mut Picture) {
    let w = p.size().0;
    let patch = s.patch_here();
    let y = HEAD + 10;
    p.text(10, y + 2, Big, Dark, &format!("{} {}", s.track + 1, TRACK_NAMES[s.track]));
    let known = crate::kit::ALL.iter().find(|k| k.1 == s.song.head.patches[s.track]).map_or("your own", |k| k.0);
    for (i, (name, value)) in [("Ready-made", known), ("Machine", patch.machine.name())].into_iter().enumerate() {
        let a = area(w - 186 + i as i32 * 92, y - 4, 86, 32);
        let on = s.place == i;
        p.pill(a, Dark);
        if !on {
            p.pill(a.inside(1), Light);
        }
        let ink = if on { Light } else { Dark };
        p.text(a.x0 + 7, a.y0 + 5, Small, ink, name);
        p.text(a.x0 + 7, a.y0 + 18, Bold, ink, value);
    }
    // One or two waves close up, and the whole note.
    let y = HEAD + 46;
    let (close, whole) = (area(10, y, 114, 92), area(130, y, w - 140, 92));
    let sings = patch.machine == Machine::Sing;
    for (a, t) in [(close, if sings { VOWEL_NAMES[(sung(s, &patch) as usize + 12) / 25] } else { "close up" }), (whole, "the whole note")] {
        p.pill(a, Dark);
        p.text(a.x0 + 7, a.y0 + 6, Small, Light, t);
    }
    let mid = y + 54;
    let most = |v: &[(i16, i16)]| v.iter().map(|x| (x.0 as i32).max(-(x.1 as i32))).max().unwrap_or(0).max(600);
    let half = s.close.len() / 2;
    if sings {
        mouth(s, p, sung(s, &patch), (close.x0 + 57, mid));
    } else if half > 0 {
        let one = |i: usize| s.close[i].0 as i32 + s.close[i].1 as i32;
        // Begin where the wave goes up through the middle, so that it stands still.
        let from = (1..half).find(|i| one(*i - 1) <= 0 && one(*i) > 0).unwrap_or(0);
        let top = most(&s.close);
        let at = |i: usize| (close.x0 + 2 + i as i32, mid - one(from + i) * 32 / top);
        for i in 1..half.min(110) {
            let (a, b) = (at(i - 1), at(i));
            p.line(a, b, Light);
            p.line((a.0, a.1 + 1), (b.0, b.1 + 1), Light);
        }
    }
    let top = most(&s.shape);
    let room = whole.x1 - whole.x0 - 8;
    for x in 0..room {
        if let Some((hi, lo)) = s.shape.get((x as usize * s.shape.len()) / room as usize) {
            let (hi, lo) = (*hi as i32 * 32 / top, *lo as i32 * 32 / top);
            p.fill(area(whole.x0 + 4 + x, mid - hi, 1, hi - lo + 1), Light);
        }
    }
    // Sixteen knobs.
    let y = HEAD + 150;
    for k in 0..KNOBS {
        let a = area(8 + k as i32 % 4 * 81, y + k as i32 / 4 * 59, 77, 56);
        let on = s.place == k + 2;
        if on {
            p.pill(a, Dark);
        }
        let ink = if on { Light } else { Dark };
        dial(p, a.x0 + 18, a.y0 + 33, 13, patch.knobs[k], ink);
        p.text(a.x0 + 6, a.y0 + 5, Small, ink, patch.name(k));
        p.text(a.x0 + 35, a.y0 + 30, if k == knob::WOBBLE || k <= 2 && patch.machine != Machine::Drum { Small } else { Bold }, ink, &reading(&patch, k));
        if s.here().held(k).is_some() {
            p.fill(area(a.x1 - 11, a.y0 + 5, 6, 6), ink);
        }
    }
    let y = y + 4 * 59 + 3;
    let t = if s.hold {
        format!("Holding step {}: knobs change this step only.", s.step + 1)
    } else if s.track < DRUMS {
        "a s d f play the drums. Space plays the beat.".into()
    } else {
        "Letters play it. z x: lower, higher.".into()
    };
    p.text(10, y, if s.hold { Bold } else { Small }, Dark, &t);
}

/// The vowel to show: of the note that is heard, or of the knob.
fn sung(s: &Studio, patch: &Patch) -> u8 {
    let line = &s.song.patterns[s.look.pattern as usize % PATTERNS].tracks[s.track];
    let heard = if s.playing() { line[..=s.look.step as usize % STEPS].iter().rev().find(|n| n.on()) } else { None };
    heard.and_then(|n| n.held(0)).unwrap_or(patch.knobs[0]).min(100)
}

/// A mouth that says it, as wide open as the track is loud.
fn mouth(s: &Studio, p: &mut Picture, vowel: u8, (x, y): (i32, i32)) {
    /// How wide and how high, for each of the five.
    const LIPS: [(i32, i32); 5] = [(12, 11), (17, 19), (27, 27), (36, 17), (43, 10)];
    let (at, mix) = (vowel as usize / 25, vowel as i32 % 25);
    let (a, b) = (LIPS[at], LIPS[(at + 1).min(4)]);
    let wide = a.0 + (b.0 - a.0) * mix / 25;
    let open = if s.playing() { (s.meters[s.track] as i32 * 2).min(256) } else { 256 };
    let high = (a.1 + (b.1 - a.1) * mix / 25) * open / 256;
    let mut oval = |rx: i32, ry: i32, ink| {
        for dy in -ry..=ry {
            let half = crate::math::isqrt((rx * rx * (ry * ry - dy * dy)) as u64) as i32 / ry.max(1);
            p.fill(area(x - half, y + dy, half * 2 + 1, 1), ink);
        }
    };
    oval(wide + 7, high + 6, Light);
    oval(wide, high.max(1), Dark);
    // Teeth show when the lips are drawn wide.
    if wide > 24 && high > 6 {
        p.fill(area(x - wide * 2 / 3, y - high + 3, wide * 4 / 3, high / 3), Light);
    }
}

fn dial(p: &mut Picture, x: i32, y: i32, r: i32, v: u8, ink: Ink) {
    let back = if ink == Dark { Light } else { Dark };
    p.disc(x, y, r, ink);
    p.disc(x, y, r - 1, back);
    // From lower left over the top to lower right.
    let turn = ((v as i64 * 270 / 100 + 225) << 32) / 360;
    let (sx, cy) = (sin30(turn as u32) as i64, sin30((turn + (1 << 30)) as u32) as i64);
    let at = |r: i32| (x + ((sx * r as i64 + (1 << 29)) >> 30) as i32, y - ((cy * r as i64 + (1 << 29)) >> 30) as i32);
    let (a, b) = (at(r / 4), at(r - 2));
    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        p.line((a.0 + dx, a.1 + dy), (b.0 + dx, b.1 + dy), ink);
    }
}

// ---- Recordings ----

fn tapes(s: &Studio, p: &mut Picture) {
    let w = p.size().0;
    let patch = s.reel_patch();
    let plays = s.song.head.patches[s.track] == patch;
    // The four reels.
    for i in 0..TAPES {
        let a = area(8 + i as i32 * 81, HEAD + 8, 77, 34);
        let on = i == s.reel;
        p.pill(a, if on { Dark } else { Grey });
        if !on {
            p.pill(a.inside(1), Light);
        }
        let ink = if on { Light } else { Dark };
        p.text(a.x0 + 7, a.y0 + 6, Bold, ink, &format!("{}", i + 1));
        match &s.song.tapes[i] {
            Some(t) => {
                p.right(a.x1 - 7, a.y0 + 6, Small, ink, &seconds(t.len()));
                let short: String = t.name.as_str().chars().take(12).collect();
                p.text(a.x0 + 7, a.y0 + 20, Small, ink, &short);
            }
            None => drop(p.text(a.x0 + 7, a.y0 + 20, Small, ink, if s.song.head.tapes[i] == 0 { "empty" } else { "unreadable" })),
        }
    }
    // The picture of it, with what is cut away in grey.
    let a = area(8, HEAD + 48, w - 16, 104);
    p.pill(a, Dark);
    let mid = a.y0 + 52;
    let left = a.x0 + 8;
    if let Some(t) = s.reel() {
        let x_of = |sample: usize| left + (sample * REEL / t.len()) as i32;
        let (from, to) = region(t, &patch.knobs);
        for (i, (hi, lo)) in s.reel_shape.iter().enumerate() {
            let x = left + i as i32;
            let (hi, lo) = (*hi as i32 * 46 / 128, *lo as i32 * 46 / 128);
            p.fill(area(x, mid - hi, 1, hi - lo + 1), Light);
        }
        for (x0, x1) in [(left, x_of(from)), (x_of(to), left + REEL as i32)] {
            p.fill(area(x0, a.y0 + 4, x1 - x0, 96), Grey);
            p.fill(area(x0 + 1, a.y0 + 4, x1 - x0 - 1, 96), Grey);
        }
        let n = pieces(t, &patch.knobs);
        for i in 0..n {
            let x = x_of(piece(t, &patch.knobs, i).0);
            if n > 1 || i > 0 || from > 0 {
                p.fill(area(x, a.y0 + 4, 1, 96), Flip);
            }
            if n > 1 && (n <= 16) {
                let key = LOWER.chars().chain(UPPER.chars()).nth(i).unwrap_or(' ');
                p.text(x + 3, a.y0 + 5, Small, Light, &key.to_string());
            }
        }
        if n == 1 && to < t.len() {
            p.fill(area(x_of(to), a.y0 + 4, 1, 96), Flip);
        }
        // Where it is now.
        let at = s.look.places[s.track] as usize;
        if s.sounding && plays && at < t.len() {
            p.fill(area(x_of(at) - 1, a.y0 + 4, 3, 96), Flip);
        }
        if let Some(pitch) = t.pitch {
            p.right(a.x1 - 8, a.y1 - 13, Small, Light, &format!("sounds as {}", full_note(((pitch + 128) / 256) as u8)));
        }
    } else {
        p.middle(w / 2, mid - 4, Small, Light, "Nothing on this one yet");
    }
    let y = a.y1 + 8;
    p.text(10, y, Small, Dark, &format!("Played by track {} {}", s.track + 1, TRACK_NAMES[s.track]));
    p.right(w - 10, y, Small, Dark, &format!("{} left", seconds(s.song.tape_room(TAPES))));
    // The lines.
    let y = y + 14;
    let tall = 22;
    let cut = s.reel().map_or(1, |t| pieces(t, &patch.knobs));
    for (i, item) in ITEMS.into_iter().enumerate() {
        let a = area(8, y + i as i32 * tall, w - 16, tall - 1);
        let on = s.item == i;
        if on {
            p.pill(a, Dark);
        } else {
            p.fill(area(a.x0 + 4, a.y1, w - 24, 1), Mist);
        }
        let ink = if on { Light } else { Dark };
        let (name, value): (&str, String) = match item {
            Item::Which => ("Recording", format!("{} of 4", s.reel + 1)),
            Item::From => ("From", format!("{}%", patch.knobs[0])),
            Item::Long => ("Long", format!("{}%", patch.knobs[1])),
            Item::Slices => ("Slices", cuts_text(patch.knobs[2], cut)),
            Item::Way => ("Way", way_text(patch.knobs[3]).into()),
            Item::Microphone => ("Record the microphone", if s.microphone { "Enter" } else { "none here" }.into()),
            Item::Pattern => ("Record this pattern", format!("{}  Enter", Studio::pattern_label(s.pattern))),
            Item::Ready => ("Ready-made", format!("← {} →  Enter", crate::tapes::NAMES[s.ready])),
            Item::Spread => ("Put the slices on the steps", "Enter".into()),
            Item::Trim => ("Cut the rest away", "Enter".into()),
            Item::Remove => ("Remove this recording", "Enter".into()),
        };
        p.text(a.x0 + 7, a.y0 + 7, Small, ink, name);
        p.right(a.x1 - 7, a.y0 + 7, Bold, ink, &value);
    }
    if let Some(m) = s.making {
        making(p, &m);
    }
}

fn seconds(samples: usize) -> String { format!("{}.{} s", samples / 8000, samples % 8000 / 800) }

fn cuts_text(knob: u8, n: usize) -> String {
    match (knob as usize + 10) / 20 {
        0 => "off".into(),
        5 => format!("at the hits: {n}"),
        _ => n.to_string(),
    }
}

fn way_text(knob: u8) -> &'static str {
    match way(knob) {
        Way::Once => "once",
        Way::Held => "held",
        Way::Loop => "loop",
        Way::Back => "back",
    }
}

fn making(p: &mut Picture, m: &Making) {
    let title = match (m.from, m.waiting) {
        (_, true) => "Waiting for a sound",
        (crate::tape::From::Microphone, _) => "● Recording",
        _ => "● Recording the pattern",
    };
    let a = question(p, title, "", "Enter: that's it   Backspace: forget it");
    let bar = area(a.x0 + 16, a.y0 + 36, a.x1 - a.x0 - 32, 12);
    p.frame(bar, 1, Dark);
    let room = bar.x1 - bar.x0 - 4;
    if m.waiting {
        // How loud it is, as ears take it, up to where it starts.
        let loud = crate::engine::meter(m.level * 8) as i32 * room / 255;
        p.fill(area(bar.x0 + 2, bar.y0 + 2, loud, 8), Grey);
        p.text(bar.x0, bar.y1 + 6, Small, Dark, "It starts by itself.");
    } else {
        p.fill(area(bar.x0 + 2, bar.y0 + 2, (m.len * room as usize / m.most.max(1)) as i32, 8), Dark);
        p.text(bar.x0, bar.y1 + 6, Small, Dark, &format!("{} of {}", seconds(m.len), seconds(m.most)));
    }
}

// ---- Song ----

fn time_text(seconds: u32) -> String { format!("{}:{:02}", seconds / 60, seconds % 60) }

/// Parts of the song side by side, and lines of them: all 48 on one screen.
const ACROSS: usize = 16;
const PART: i32 = 17;

fn part_x(i: usize) -> i32 { 52 + (i % ACROSS) as i32 * PART + (i % ACROSS) as i32 / 4 * 3 }

fn song(s: &Studio, p: &mut Picture) {
    let (w, h) = p.size();
    let head = &s.song.head;
    for (i, name) in SETTINGS.iter().enumerate() {
        let a = area(8 + i as i32 % 2 * 162, HEAD + 4 + i as i32 / 2 * 17, 158, 17);
        let on = s.setting == Some(i);
        if on {
            p.pill(a, Dark);
        }
        let ink = if on { Light } else { Dark };
        let value = match i {
            0 => head.name.as_str().into(),
            1 => head.tempo.to_string(),
            2 => note_name(head.root).into(),
            3 => SCALES[head.scale as usize % SCALES.len()].0.into(),
            4 => head.swing.to_string(),
            5 => head.duck.to_string(),
            6 => ECHOES[head.echo as usize % ECHOES.len()].1.to_string(),
            _ => head.again.to_string(),
        };
        p.text(a.x0 + 6, a.y0 + 5, Small, ink, name);
        p.right(a.x1 - 6, a.y0 + 5, Bold, ink, &value);
    }
    let top = HEAD + 4 + 4 * 17 + 7;
    let ask = h - FOOT - 59;
    p.fill(area(8, top - 5, w - 16, 1), Grey);
    let count = head.row_count as usize;
    // With the place after the last, where the song grows.
    let lines = (count + 1).min(ROWS).div_ceil(ACROSS);
    let room = (ask - 4 - top) / lines as i32;
    let tall = ((room - 28) / TRACKS as i32).clamp(6, 22);
    let on_grid = s.setting.is_none();
    for line in 0..lines {
        let y = top + line as i32 * room;
        let lanes = y + 27;
        // No names beside a line that only has the place to grow.
        for t in (0..TRACKS).filter(|_| line * ACROSS < count) {
            let y = lanes + t as i32 * tall;
            let here = on_grid && !s.top && t == s.track && s.row / ACROSS == line;
            if here {
                p.pill(area(3, y, 47, tall), Dark);
            }
            let ink = if here { Light } else { Dark };
            let text = y + (tall - 7) / 2;
            p.text(6, text, Small, ink, &(t + 1).to_string());
            let x = p.text(14, text, Small, ink, TRACK_NAMES[t]);
            if s.mutes >> t & 1 == 1 {
                p.fill(area(6, text + 3, x - 6, 1), ink);
            }
        }
        for i in line * ACROSS..count.min((line + 1) * ACROSS) {
            part(s, p, i, y, lanes, tall);
        }
    }
    let at = |i: usize| (part_x(i), top + (i / ACROSS) as i32 * room);
    if count < ROWS {
        let (x, y) = at(count);
        for k in 0..8 {
            p.fill(area(x + k * 2, y + 11, 1, 1), Dark);
            p.fill(area(x + k * 2, y + 23, 1, 1), Dark);
        }
        p.middle(x + 8, y + 14, Bold, Dark, "+");
    }
    // The cursor, over everything.
    if on_grid {
        let (x, y) = at(s.row);
        let a = if s.top || s.row == count { area(x - 2, y + 9, PART + 3, 17) } else { area(x - 2, y + 27 + s.track as i32 * tall - 1, PART + 3, tall + 1) };
        p.frame(a.inside(-1), 1, Light);
        p.frame(a, 2, Dark);
        p.frame(a.inside(2), 1, Light);
    }
    // What the part is.
    p.fill(area(8, ask, w - 16, 1), Dark);
    if !on_grid || s.row >= count {
        let t = if on_grid { "The end. Enter puts one more part here." } else { "↓ goes to the parts of the song." };
        p.text(14, ask + 16, Small, Dark, t);
        return;
    }
    let r = head.rows[s.row];
    for (i, name) in ASKS.iter().enumerate() {
        let value = match i {
            0 => Studio::pattern_label(r.pattern),
            1 => r.times.to_string(),
            2 if r.shift > 0 => format!("+{}", r.shift),
            2 => r.shift.to_string(),
            _ if r.section == 0 => "goes on".into(),
            _ => head.section_name(s.row),
        };
        let a = area(8 + i as i32 * 80, ask + 5, 77, 32);
        let on = i == s.ask;
        if on {
            p.pill(a, Dark);
        }
        let ink = if on { Light } else { Dark };
        p.text(a.x0 + 6, a.y0 + 5, Small, ink, name);
        p.text(a.x0 + 6, a.y0 + 18, Bold, ink, &value);
    }
}

/// One part of the song: its section if one begins, its pattern, how often, and
/// every note of every track that plays, a dot wide.
fn part(s: &Studio, p: &mut Picture, i: usize, y: i32, lanes: i32, tall: i32) {
    let head = &s.song.head;
    let (r, x) = (head.rows[i], part_x(i));
    let (from, to) = head.section(i);
    if i == from && r.section > 0 {
        // As much of the name as fits over the section on this line.
        let end = to.min(i / ACROSS * ACROSS + ACROSS - 1);
        let (room, name) = (part_x(end) + PART - 5 - x, head.section_name(i));
        let mut fits = name.as_str();
        while Picture::width(fits, Bold) > room {
            fits = &fits[..fits.len() - 1];
        }
        let done = p.text(x, y, Bold, Dark, fits);
        if done + 4 < x + room {
            p.fill(area(done + 4, y + 4, x + room - done - 4, 1), Dark);
        }
    } else if r.section == 0 && i % ACROSS == 0 && head.rows[from].section > 0 {
        let end = to.min(i + ACROSS - 1);
        p.fill(area(x, y + 4, part_x(end) + PART - 2 - x, 1), Dark);
    }
    let marked = s.stretch().is_some_and(|(a, b)| (a..=b).contains(&i));
    let heard = s.playing() && s.look.song && s.look.row as usize == i;
    let label = area(x, y + 10, 16, 13);
    if marked || heard {
        p.pill(label, Dark);
    }
    p.middle(x + 8, y + 13, Small, if marked || heard { Light } else { Dark }, &Studio::pattern_label(r.pattern));
    if r.shift != 0 {
        // Above or below the middle: higher or lower.
        p.fill(area(x + 14, if r.shift > 0 { y + 9 } else { y + 21 }, 3, 3), Dark);
    }
    // A dash for every time it is played.
    if r.times > 1 {
        for k in 0..r.times as i32 {
            let (a, b) = (k * 16 / r.times as i32, (k + 1) * 16 / r.times as i32);
            p.fill(area(x + a, y + 24, (b - a - 1).max(1), 2), Dark);
        }
    }
    for t in 0..TRACKS {
        let a = area(x, lanes + t as i32 * tall, 16, tall - 1);
        if r.mutes >> t & 1 == 1 {
            p.fill(area(x + 7, (a.y0 + a.y1) / 2, 2, 1), Dark);
            continue;
        }
        p.fill(a, Dark);
        small_line(p, a, &s.song.patterns[r.pattern as usize % PATTERNS].tracks[t], t < DRUMS);
    }
    if marked {
        p.frame(area(x - 1, lanes - 1, 18, tall * TRACKS as i32 + 1), 1, Dark);
    }
    if heard {
        // How far it has come.
        let done = (s.look.time as i32 * 16 + s.look.step as i32 + 1) / r.times.max(1) as i32;
        p.fill(area(x, lanes + tall * TRACKS as i32, done.clamp(1, 16), 2), Dark);
    }
}

/// A bar of one track, a dot to a step, light on dark.
fn small_line(p: &mut Picture, a: Area, line: &Line, drum: bool) {
    let h = a.y1 - a.y0;
    let (low, high) = line.iter().filter(|s| s.on()).fold((HIGH, LOW), |(a, b), s| (a.min(s.note), b.max(s.note)));
    let mut until = STEPS;
    for (i, step) in line.iter().enumerate().rev().filter(|(_, s)| s.on()) {
        let x = a.x0 + i as i32;
        if drum {
            let tall = 1 + step.loud as i32 * (h - 3) / 100;
            p.fill(area(x, a.y1 - 1 - tall, 1, tall), Light);
        } else {
            let long = (step.long as usize).div_ceil(2).min(until - i).max(1) as i32;
            let chord = CHORDS_ABOVE[step.chord as usize % CHORDS_ABOVE.len()].len() > 1;
            let thick = if chord { (h / 2).max(3) } else { (h / 6).max(1) };
            let y = a.y1 - 1 - thick - (step.note - low) as i32 * (h - 2 - thick) / (high - low).max(7) as i32;
            // Two notes in a row need a gap to be two.
            let gap = (i as i32 + long == until as i32 && long > 1) as i32;
            p.fill(area(x, y, long - gap, thick), Light);
        }
        until = i;
    }
}

fn songs(s: &Studio, p: &mut Picture) {
    let (w, h) = p.size();
    let top = HEAD + 10;
    let tall = 33;
    // What else there is to do here, below the list.
    let tools = h - FOOT - 50;
    for (i, (key, name)) in [("b", "Lesson"), ("n", "Metronome"), ("m", "Tuner")].into_iter().enumerate() {
        let a = area(8 + i as i32 * 108, tools, 104, 25);
        p.pill(a, Dark);
        p.pill(a.inside(1), Light);
        key_cap(p, a.x0 + 8, a.y0 + 5, key);
        p.text(a.x0 + 28, a.y0 + 8, Bold, Dark, name);
    }
    let fit = ((tools - 4 - top) / tall).max(1) as usize;
    let n = s.picks();
    let first = s.pick.saturating_sub(fit / 2).min(n.saturating_sub(fit));
    for i in first..n.min(first + fit) {
        let a = area(8, top + (i - first) as i32 * tall, w - 16, tall - 3);
        let on = i == s.pick;
        if on {
            p.pill(a, Dark);
        } else {
            p.fill(area(a.x0 + 6, a.y1 + 1, w - 28, 1), Grey);
        }
        let ink = if on { Light } else { Dark };
        let (name, about) = match i.checked_sub(SONGS.len()) {
            None => (SONGS[i].name, SONGS[i].about),
            Some(0) => ("New song", "Eight sounds and an empty pattern"),
            Some(k) => (s.shelf[k - 1].as_str(), "Your own"),
        };
        p.text(a.x0 + 26, a.y0 + 5, Bold, ink, name);
        p.text(a.x0 + 26, a.y0 + 18, Small, ink, about);
        let sign = if i < SONGS.len() { "♪" } else if i == SONGS.len() { "+" } else { "●" };
        p.text(a.x0 + 9, a.y0 + 10, Bold, ink, sign);
    }
}

// ---- Mixer ----

fn mixer(s: &Studio, p: &mut Picture) {
    let h = p.size().1;
    // The tracks, and below them the whole mix.
    let whole = h - FOOT - 116;
    let (top, bottom) = (HEAD + 40, whole - 74);
    let long = bottom - top;
    for t in 0..TRACKS {
        let x = 8 + t as i32 * 40;
        let on = t == s.fader;
        let muted = s.mutes >> t & 1 == 1;
        let k = &s.song.head.patches[t].knobs;
        if on {
            p.pill(area(x, HEAD + 8, 38, 26), Dark);
        }
        let ink = if on { Light } else { Dark };
        p.middle(x + 19, HEAD + 12, Bold, ink, &(t + 1).to_string());
        p.middle(x + 19, HEAD + 23, Small, ink, TRACK_NAMES[t]);
        // The level, and beside it what is heard.
        let y = bottom - long * k[knob::LEVEL] as i32 / 100;
        p.fill(area(x + 12, top, 2, long), Dark);
        for i in 0..=10 {
            p.fill(area(x + 7, top + long * i / 10, 4, 1), Dark);
        }
        p.pill(area(x + 4, y - 6, 18, 13), Dark);
        p.fill(area(x + 7, y, 12, 1), Light);
        let lit = if muted { 0 } else { s.meters[t] as i32 * 16 / 256 };
        for i in 0..16 {
            let a = area(x + 28, bottom - (i + 1) * long / 16 + 2, 4, long / 16 - 3);
            if i < lit { p.fill(a, Dark) } else { p.fill(area(a.x0, a.y1 - 1, 4, 1), Dark) }
        }
        p.middle(x + 19, bottom + 8, Small, Dark, &k[knob::LEVEL].to_string());
        dial(p, x + 19, bottom + 34, 11, k[knob::ECHO], Dark);
        p.middle(x + 19, bottom + 49, Small, Dark, if muted { "silent" } else { "echo" });
        if muted {
            p.fill(area(x + 2, bottom + 47, 34, 12), Flip);
        }
    }
    p.text(8, whole, Bold, Dark, "The whole mix");
    p.fill(area(92, whole + 4, 236, 1), Dark);
    let head = &s.song.head;
    for (i, (name, v)) in WHOLE.into_iter().zip([head.push, head.low, head.high, head.room, head.tape, s.volume]).enumerate() {
        let x = 6 + i as i32 * 44;
        if s.fader == TRACKS + i {
            p.pill(area(x, whole + 12, 42, 74), Dark);
        }
        let ink = if s.fader == TRACKS + i { Light } else { Dark };
        p.middle(x + 21, whole + 18, Small, ink, name);
        dial(p, x + 21, whole + 48, 16, v, ink);
        // Around the middle where the middle is "as it is".
        let value = if i < 3 && v != 50 { format!("{:+}", v as i32 - 50) } else if i < 3 { "0".into() } else { v.to_string() };
        p.middle(x + 21, whole + 73, Small, ink, &value);
    }
    // How far the limiter holds it down: 1 dB a light.
    p.text(274, whole + 18, Small, Dark, "Held back");
    let db = s.squeeze as i32 * 6 / METER;
    for i in 0..10 {
        let a = area(274 + i * 5, whole + 34, 4, 22);
        p.frame(a, 1, if i < db { Dark } else { Mist });
        if i < db {
            p.fill(a, Dark);
        }
    }
    p.text(274, whole + 73, Small, Dark, &if db == 0 { "nothing".to_string() } else { format!("{db} dB") });
}

// ---- The sound check ----

fn check(s: &Studio, p: &mut Picture) {
    let w = p.size().0;
    p.text(14, HEAD + 14, Big, Dark, "Sound check");
    p.text(14, HEAD + 44, Small, Dark, "Four tones, low to high, then everything at once.");
    p.text(14, HEAD + 58, Small, Dark, "It should sound clean, with no clicks.");
    let a = area(14, HEAD + 78, w - 28, 28);
    p.pill(a, Dark);
    p.middle(w / 2, a.y0 + 10, Bold, Light, if s.checking { "■  Enter: stop" } else { "▶  Enter: play" });
    let mut y = a.y1 + 22;
    let Some(r) = s.report.filter(|r| r.blocks > 0) else {
        p.text(14, y, Small, Dark, if s.silent { "There is no loudspeaker here." } else { "Nothing has been played yet." });
        return;
    };
    // The blocks that wait, and the low water mark.
    p.text(14, y, Bold, Dark, "Ready to be heard");
    p.right(w - 14, y, Small, Dark, &format!("{} ms", r.ready as u32 * 32));
    for i in 0..10u8 {
        let a = area(14 + i as i32 * 31, y + 18, 28, 26);
        p.frame(a, 1, if i < r.wanted { Dark } else { Mist });
        if i < r.ready {
            p.fill(a.inside(3), if i < r.lowest { Dark } else { Grey });
        }
    }
    y += 54;
    p.text(14, y, Small, Dark, "Black: never ran out. Grey: was needed.");
    y += 30;
    let good = r.gaps == 0 && r.lowest > 0;
    for (what, value) in [
        ("Times it ran out", r.gaps.to_string()),
        ("Fewest blocks ready", r.lowest.to_string()),
        ("Work, of the time there is", format!("{}%", r.busy())),
        ("Samples a second", r.rate().map_or("measuring".into(), |n| n.to_string())),
        ("Played", time_text(r.blocks * 32 / 1000)),
    ] {
        p.text(14, y, Small, Dark, what);
        p.right(w - 14, y, Bold, Dark, &value);
        p.fill(area(14, y + 14, w - 28, 1), Mist);
        y += 22;
    }
    p.text(14, y + 10, Bold, Dark, if good { "All is well." } else { "It ran short, and keeps more ready now." });
}

// ---- Metronome and tuner ----

/// What Space does, large.
fn space_key(p: &mut Picture, y: i32, text: &str) {
    let w = p.size().0;
    let a = area(14, y, w - 28, 28);
    p.pill(a, Dark);
    p.middle(w / 2, a.y0 + 10, Bold, Light, text);
}

fn metronome(s: &Studio, p: &mut Picture) {
    let w = p.size().0;
    let m = &s.tools.metro;
    let on = s.other.is_some();
    p.text(14, HEAD + 14, Big, Dark, "Metronome");
    p.right(w - 14, HEAD + 12, Huge, Dark, &m.tempo.to_string());
    // The beats. In a silent bar nobody helps: the lights are out as well.
    let n = m.beats as i32;
    let gap = ((w - 40) / n).min(72);
    let at = s.tools.at.filter(|_| on);
    for i in 0..n {
        let (x, y) = (w / 2 - (n - 1) * gap / 2 + i * gap, HEAD + 96);
        let r = if i == 0 { 19 } else { 14 };
        p.ring(x, y, r, 2, Dark);
        if at.is_some_and(|(bar, beat)| beat == i as usize && !m.is_silent(bar)) {
            p.disc(x, y, r - 4, Dark);
        }
    }
    // Four bars, and which of them are silent.
    for bar in 0..4 {
        let a = area(w / 2 - 110 + bar as i32 * 56, HEAD + 132, 52, 16);
        let (silent, now) = (m.is_silent(bar), at.is_some_and(|a| a.0 == bar));
        p.frame(a, 1, if silent { Mist } else { Dark });
        if now {
            p.fill(a.inside(3), Dark);
        }
        p.middle(a.x0 + 26, a.y0 + 4, Small, if now { Light } else { Dark }, if silent { "you" } else { "click" });
    }
    let mut y = HEAD + 170;
    let values = [format!("{} a minute", m.tempo), m.beats.to_string(), BETWEEN[m.between as usize].into(), SILENT[m.silent as usize].into()];
    for (i, (name, value)) in PACES.iter().zip(&values).enumerate() {
        let a = area(8, y, w - 16, 24);
        let ink = if i == s.tools.line { Light } else { Dark };
        if i == s.tools.line {
            p.pill(a, Dark);
        }
        p.text(18, y + 8, Small, ink, name);
        p.right(w - 18, y + 8, Bold, ink, value);
        y += 26;
    }
    space_key(p, y + 14, if on { "■  Space: stop" } else { "▶  Space: start" });
    p.text(14, y + 56, Small, Dark, "Silent bars show whether you keep time by yourself.");
    p.text(14, y + 70, Small, Dark, &format!("c gives this tempo to {}.", s.song.head.name.as_str()));
}

/// "440.0 Hz".
fn hertz(pitch: i32) -> String {
    let tenths = (step_of(pitch) as u64 * 80_000 + (1 << 31)) >> 32;
    format!("{}.{} Hz", tenths / 10, tenths % 10)
}

fn tuner(s: &Studio, p: &mut Picture) {
    let w = p.size().0;
    let t = &s.tools;
    p.text(14, HEAD + 14, Big, Dark, "Tuner");
    let listening = s.other == Some(Other::Listen);
    let heard = t.heard.filter(|_| listening).map(|h| (h, nearest(h)));
    let shown = heard.map_or(t.note, |h| h.1 .0);
    p.right(w - 14, HEAD + 17, Bold, Dark, &hertz(heard.map_or(t.note as i32 * SEMITONE, |h| h.0)));
    p.middle(w / 2, HEAD + 48, Huge, Dark, &full_note(shown));
    // A hundred steps from one half of a semitone to the other.
    let y = HEAD + 112;
    let x = |cents: i32| w / 2 + cents * 5 / 2;
    for c in (-50..=50).step_by(5) {
        let tall = if c == 0 { 26 } else if c % 25 == 0 { 16 } else { 8 };
        p.fill(area(x(c), y + 26 - tall, 1 + (c == 0) as i32, tall), Dark);
    }
    p.text(x(-50) - 8, y + 44, Small, Dark, "too low");
    p.right(x(50) + 8, y + 44, Small, Dark, "too high");
    match heard {
        Some((_, (_, off))) => {
            for i in 0..12 {
                p.fill(area(x(off) - i / 2, y + 30 + i, i / 2 * 2 + 1, 1), Dark);
            }
            let word = if off.abs() <= 3 { "In tune".into() } else { format!("{} cents {}", off.abs(), if off < 0 { "low" } else { "high" }) };
            if off.abs() <= 3 {
                p.pill(area(w / 2 - 42, y + 58, 84, 24), Dark);
            }
            p.middle(w / 2, y + 66, Bold, if off.abs() <= 3 { Light } else { Dark }, &word);
        }
        None if listening => p.middle(w / 2, y + 66, Bold, Dark, if t.level < 60 { "Listening" } else { "Not one clear note" }),
        None => {}
    }
    // The strings of a guitar.
    for (i, n) in STRINGS.into_iter().enumerate() {
        let a = area(14 + i as i32 * 52, y + 98, 48, 34);
        p.pill(a, Dark);
        if n != shown {
            p.pill(a.inside(1), Light);
        }
        let ink = if n == shown { Light } else { Dark };
        p.middle(a.x0 + 24, a.y0 + 6, Bold, ink, &full_note(n));
        p.middle(a.x0 + 24, a.y0 + 20, Small, ink, &(i + 1).to_string());
    }
    let y = y + 146;
    space_key(p, y, &if s.other == Some(Other::Tone) { "■  Space: stop".into() } else { format!("▶  Space: give me {}", full_note(t.note)) });
    let a = area(14, y + 36, w - 28, 28);
    p.pill(a, Dark);
    p.pill(a.inside(1), Light);
    p.middle(w / 2, a.y0 + 10, Bold, Dark, if listening { "Enter: stop listening" } else { "Enter: listen to me" });
    let about = if s.microphone { "Listens from C2 to B5, and keeps nothing of what it hears." } else { "No microphone here. It gives you the note instead." };
    p.text(14, y + 76, Small, Dark, about);
}

// ---- The lesson and the welcome ----

fn card(s: &Studio, p: &mut Picture, (title, lines): (&str, [&str; 2]), at: usize, of: usize) {
    let (w, h) = p.size();
    // Where nothing is that the step needs.
    let y = match s.page {
        Page::Beat => h - FOOT - 178,
        Page::Stage => h - FOOT - 80,
        Page::Help => return,
        _ => h - FOOT - 80,
    };
    let a = area(4, y, w - 8, 60);
    p.fill(area(0, a.y0 - 2, w, 64), Light);
    p.pill(a, Dark);
    p.text(a.x0 + 10, a.y0 + 8, Bold, Light, title);
    for i in 0..of as i32 {
        let dot = area(a.x1 - 10 - (of as i32 - i) * 7, a.y0 + 10, 4, 4);
        if i as usize <= at { p.fill(dot, Light) } else { p.fill(area(dot.x0 + 1, dot.y0 + 1, 2, 2), Light) }
    }
    for (i, l) in lines.iter().enumerate() {
        p.text(a.x0 + 10, a.y0 + 25 + i as i32 * 14, Small, Light, l);
    }
}

// ---- Take away ----

/// A square code with the light around it that readers want. Returns where it ends.
fn square(p: &mut Picture, q: &Qr, top: i32, room: i32) -> i32 {
    let w = p.size().0;
    let dot = (room / (q.wide as i32 + 8)).max(1);
    let (x0, y0) = ((w - q.wide as i32 * dot) / 2, top + 4 * dot);
    for y in 0..q.wide {
        for x in (0..q.wide).filter(|x| q.dark(*x, y)) {
            p.fill(area(x0 + x as i32 * dot, y0 + y as i32 * dot, dot, dot), Dark);
        }
    }
    y0 + (q.wide as i32 + 4) * dot
}

fn away(s: &Studio, p: &mut Picture) {
    let w = p.size().0;
    let Some(a) = &s.away else { return };
    if let Door::Open { address, code, done, part } = &a.door {
        p.text(14, HEAD + 14, Big, Dark, "The door is open");
        p.text(14, HEAD + 42, Small, Dark, "On a phone or computer on the same network, open:");
        p.middle(w / 2, HEAD + 60, Bold, Dark, &address.replacen("HTTP", "http", 1));
        let y = square(p, code, HEAD + 72, 270) + 2;
        p.text(14, y, Small, Dark, "There: this song as a sound file or as text, and a box");
        p.text(14, y + 13, Small, Dark, "to send a song here. Whoever has the address can come in.");
        p.text(14, y + 34, Bold, Dark, done);
        if let Some(n) = part {
            let bar = area(14, y + 50, w - 28, 12);
            p.frame(bar, 1, Dark);
            p.fill(area(bar.x0 + 2, bar.y0 + 2, (bar.x1 - bar.x0 - 4) * *n as i32 / 100, 8), Dark);
        }
        return;
    }
    let n = a.text.pieces.len();
    let Some(code) = &a.code else { return };
    let y = square(p, code, HEAD, w);
    let title = if n == 1 { "The whole song in one square".into() } else { format!("Square {} of {n}", a.at + 1) };
    p.text(14, y, Bold, Dark, &title);
    for i in 0..n.min(14) {
        let dot = area(w - 14 - (n.min(14) - i) as i32 * 12, y, 8, 8);
        if i == a.at { p.fill(dot, Dark) } else { p.frame(dot, 1, Dark) }
    }
    let left = match (a.text.no_tapes, a.text.no_take) {
        (true, true) => "Its recordings and its take stay here: they are too big.",
        (true, false) => "Its recordings stay here: they are too big.",
        (false, true) => "Its take stays here: it is too big.",
        _ => "Any Studio makes the song of that text again.",
    };
    p.text(14, y + 17, Small, Dark, "Read with a phone's camera it is text you can pass on.");
    p.text(14, y + 30, Small, Dark, left);
    p.text(14, y + 53, Bold, Dark, "Sound file, or a song coming in?");
    p.text(14, y + 70, Small, Dark, "Enter opens a door to other machines on your network.");
}

// ---- Stage ----

/// How far a dancer is off the ground, moments after a hit.
const HOP: [i32; 5] = [0, 2, 8, 11, 6];

fn stage(s: &Studio, p: &mut Picture) {
    let (w, h) = p.size();
    // Two rows of four, the drums in front.
    let floor = [HEAD + 116, HEAD + 244];
    for (row, y) in floor.into_iter().enumerate() {
        p.fill(area(8, y, w - 16, 2), Dark);
        p.fill(area(8, y + 2, w - 16, 5), Mist);
        for i in 0..4 {
            let t = if row == 0 { DRUMS + i } else { i };
            dancer(s, p, t, 48 + i as i32 * 80, y);
        }
    }
    // What is heard, as a line.
    let y = floor[1] + 24;
    let band = area(8, y, w - 16, 36);
    p.pill(band, Dark);
    let from = |i: usize| s.scope[(s.scope_at + i) % 256] as i32;
    let start = (1..60).find(|i| from(*i - 1) <= 0 && from(*i) > 0).unwrap_or(0);
    // In columns of four dots: chunky, and quick to send.
    for i in 0..76usize {
        let (a, b) = (from(start + i * 5 / 2) * 16 / 128, from(start + (i + 1) * 5 / 2) * 16 / 128);
        p.fill(area(band.x0 + 8 + i as i32 * 4, y + 17 - a.max(b), 4, (a - b).abs() + 2), Light);
    }
    // The hands on the mix.
    let y = band.y1 + 7;
    let pad = |p: &mut Picture, a: Area, key: &str, name: &str, on: bool| {
        p.pill(a, Dark);
        if !on {
            p.pill(a.inside(1), Light);
        }
        key_cap(p, a.x0 + 4, a.y0 + 4, key);
        if on {
            p.frame(area(a.x0 + 3, a.y0 + 3, 15, 17), 1, Light);
        }
        p.text(a.x0 + 21, a.y0 + 7, Bold, if on { Light } else { Dark }, name);
    };
    for (i, (key, name)) in [("b", "No drums"), ("n", "Stutter"), ("m", "Echo"), ("z", "Fill")].into_iter().enumerate() {
        pad(p, area([8, 96, 176, 256][i], y, [84, 76, 76, 72][i], 23), key, name, s.tricks[i]);
    }
    // Scenes: this one, and what comes at the next bar line.
    let y = y + 29;
    let playing = s.playing() && s.look.song;
    let now = s.scene_name(s.scene_now());
    let x = p.text(10, y + 7, Small, Dark, if playing { "Now " } else { "Begin with " });
    p.text(x, y + 7, Bold, Dark, &if playing { now } else { format!("← {now} →") });
    if playing {
        let next = s.scene_name(s.scene_next());
        let chosen = s.going.is_some();
        let wide = Picture::width(&next, Bold);
        if chosen {
            p.pill(area(150, y, wide + 36, 23), Dark);
        }
        let ink = if chosen { Light } else { Dark };
        p.text(157, y + 7, Small, ink, "→");
        p.text(171, y + 7, Bold, ink, &next);
        pad(p, area(256, y, 72, 23), "v", "Stay", s.staying);
    }
    // The take.
    let y = y + 29;
    let long = |steps: u32| time_text(steps * 15 / h_of(s));
    if s.performing {
        let all = s.song.show.as_ref().map_or(0, |t| t.end.step as u32);
        p.text(10, y + 7, Bold, Dark, "Your take, as you played it");
        p.right(w - 10, y + 7, Small, Dark, &long(all));
    } else if s.playing() {
        let did = s.fresh.map_or(0, |f| f.1);
        p.text(10, y + 7, Small, Dark, &if did == 0 { "What you do here is remembered.".into() } else { format!("{did} {} so far. Stop, then c keeps the take.", if did == 1 { "move" } else { "moves" }) });
    } else {
        let mut x = 8;
        if s.song.show.is_some() {
            pad(p, area(x, y, 92, 23), "x", "Play take", false);
            x += 96;
        }
        if let Some((steps, moves)) = s.fresh {
            pad(p, area(x, y, 96, 23), "c", "Keep this", false);
            p.text(x + 102, y + 7, Small, Dark, &format!("{}, {moves} {}", long(steps as u32), if moves == 1 { "move" } else { "moves" }));
        } else if let Some(t) = &s.song.show {
            p.text(x + 6, y + 7, Small, Dark, &format!("{}, {} {}", long(t.end.step as u32), t.moves.len(), if t.moves.len() == 1 { "move" } else { "moves" }));
        } else {
            p.text(10, y + 7, Small, Dark, "Play it your way, then keep the take.");
        }
    }
    let y = y + 29;
    p.text(10, y + 2, Small, Dark, "Duller");
    p.right(w - 10, y + 2, Small, Dark, "Thinner");
    let (l, r) = (54, w - 60);
    p.fill(area(l, y + 5, r - l, 2), Dark);
    p.fill(area((l + r) / 2, y + 1, 1, 10), Dark);
    p.disc((l + r) / 2 + s.sweep * (r - l) / 200, y + 5, 5, Dark);
    // How far the song is.
    let y = (y + 17).min(h - FOOT - 26);
    let all = s.song.bars().max(1) as i32;
    let mut x = 10;
    let mut done = 0;
    for (i, r) in s.song.head.rows[..s.song.head.row_count as usize].iter().enumerate() {
        done += r.times as i32;
        let next = 10 + done * (w - 20) / all;
        let passed = playing && i < s.look.row as usize;
        let here = playing && i == s.look.row as usize;
        p.fill(area(x, y, next - x - 1, 4), if passed || here { Dark } else { Mist });
        if here {
            p.fill(area(x, y - 2, next - x - 1, 2), Dark);
        }
        x = next;
    }
}

fn h_of(s: &Studio) -> u32 { s.song.head.tempo.max(1) as u32 }

/// One of the eight, standing on `y`. A silenced one sits down and sleeps.
fn dancer(s: &Studio, p: &mut Picture, t: usize, x: i32, floor: i32) {
    let asleep = s.mutes >> t & 1 == 1;
    let hop = if asleep { 0 } else { HOP[s.hops[t] as usize % HOP.len()] };
    let loud = if asleep || !s.playing() { 0 } else { s.meters[t] as i32 };
    let legs = if asleep { 3 } else { 16 };
    // Bodies: half width, height, and how round.
    let (half, tall) = [(27, 46), (24, 38), (22, 30), (18, 34), (22, 62), (17, 56), (20, 48), (30, 40)][t];
    let base = floor - legs - hop;
    let top = base - tall;
    let lean = if s.hop_side[t] { 3 } else { -3 } * (hop > 0) as i32;
    // Legs bend as it lands.
    if !asleep {
        for side in [-1, 1] {
            let foot = x + side * (half / 2 + 2);
            let hip = x + side * half / 2 + lean;
            p.line((hip, base - 2), (foot, floor - 2 - hop / 2), Dark);
            p.line((hip + 1, base - 2), (foot + 1, floor - 2 - hop / 2), Dark);
            p.fill(area(foot - 3 + side * 2, floor - 3 - hop / 2, 7, 3), Dark);
        }
        // Arms go up with the hop.
        for side in [-1, 1] {
            let shoulder = (x + lean + side * (half - 2), top + tall / 2);
            let hand = (shoulder.0 + side * 9, shoulder.1 + 8 - hop * 2);
            p.line(shoulder, hand, Dark);
            p.line((shoulder.0, shoulder.1 + 1), (hand.0, hand.1 + 1), Dark);
            p.disc(hand.0, hand.1, 2, Dark);
        }
    }
    let x = x + lean;
    let body = area(x - half, top, half * 2, tall);
    match t {
        // A drum, a tin, a cymbal, a pebble, a pear, a candle, a cat, a piano.
        0 => {
            p.disc(x, top + tall / 2, tall / 2 + 3, Dark);
            p.ring(x, top + tall / 2, tall / 2, 1, Light);
        }
        1 => {
            p.pill(body, Dark);
            p.fill(area(body.x0 + 2, top + 5, half * 2 - 4, 1), Light);
            p.fill(area(body.x0 + 2, base - 6, half * 2 - 4, 1), Light);
        }
        2 => {
            // The lid lifts while it rings.
            p.disc(x, top + 18, 14, Dark);
            let up = (loud / 40).min(4);
            p.pill(area(x - 28, top + 4 - up, 56, 5), Dark);
            p.pill(area(x - 6, top - up, 12, 5), Dark);
            p.fill(area(x - 26, top + 9, 52, 1), Dark);
        }
        3 => p.disc(x, top + tall / 2, tall / 2, Dark),
        4 => {
            p.disc(x, base - 20, 22, Dark);
            p.pill(area(x - 13, top, 26, tall - 14), Dark);
        }
        5 => {
            p.pill(body, Dark);
            // A flame.
            let up = 4 + loud / 30;
            for i in 0..up {
                let wide = (up - i) / 2;
                p.fill(area(x - wide, top - 2 - i, 2 * wide + 1, 1), Dark);
            }
        }
        6 => {
            p.pill(body, Dark);
            for i in 0..11 {
                p.fill(area(x - half + 1, top - i, 11 - i, 1), Dark);
                p.fill(area(x + half - 1 - (11 - i), top - i, 11 - i, 1), Dark);
            }
        }
        _ => {
            p.pill(body, Dark);
            for i in 0..8 {
                p.fill(area(body.x0 + 4 + i * 7, base - 12, 5, 9), Light);
            }
        }
    }
    // The face.
    let y = match t {
        2 => top + 14,
        4 => top + 12,
        _ => top + tall / 3,
    };
    for side in [-1, 1] {
        let e = x + side * if t == 0 || t == 7 { 9 } else { 6 };
        if asleep {
            p.fill(area(e - 3, y + 1, 6, 1), Light);
        } else {
            p.disc(e, y, 3, Light);
            p.fill(area(e + lean.signum(), y, 2, 2), Dark);
        }
    }
    let open = if asleep { 1 } else { 2 + loud / 32 };
    let wide = if t == 0 || t == 7 { 7 } else { 5 };
    p.pill(area(x - wide, y + 7, wide * 2, open.max(2)), Light);
    if asleep {
        p.text(x + half - 4, top - 14, Small, Dark, "z");
        p.text(x + half + 3, top - 22, Bold, Dark, "z");
    }
    p.middle(48 + (t % DRUMS) as i32 * 80, floor + 10, Small, Dark, &format!("{} {}", t + 1, TRACK_NAMES[t]));
}

// ---- Help ----

// ---- Ideas ----

/// A sine for drawing: `at` in sixteenths of the way round, from the top, clockwise.
fn round_at(centre: (i32, i32), r: i32, at: usize) -> (i32, i32) {
    let phase = |quarter: u32| (at as u32 * (1 << 28)).wrapping_add(quarter << 30);
    let by = |phase| ((sin30(phase) >> 14) * r + (1 << 15)) >> 16;
    (centre.0 + by(phase(0)), centre.1 - by(phase(1)))
}

fn ideas(s: &Studio, p: &mut Picture) {
    let w = p.size().0;
    let bar = s.idea_bar();
    let first = first_bar(bar as u8);
    p.text(10, HEAD + 12, Big, Dark, &format!("{} {}", s.track + 1, TRACK_NAMES[s.track]));
    // Two things that surprise.
    for (i, (key, name)) in [("Enter", "Surprise me"), ("b", "Surprise the band")].into_iter().enumerate() {
        let a = area(w - 198 + i as i32 * 84, HEAD + 7, 80 + i as i32 * 26, 32);
        p.pill(a, Dark);
        p.pill(a.inside(1), Light);
        p.text(a.x0 + 7, a.y0 + 5, Small, Dark, key);
        p.text(a.x0 + 7, a.y0 + 17, if i == 0 { Bold } else { Small }, Dark, name);
    }
    let tall = if s.track == CHORDS { chord_board(s, p) } else { rhythm(s, p, bar) };
    // The four bars, with their chords above.
    let y = tall + 16;
    let all = area(8, y, w - 16, (p.size().1 - FOOT - 26 - y).min(120));
    let chords = slots(&s.song, bar as u8);
    for (i, c) in chords.iter().enumerate() {
        if let Some((note, chord)) = c.filter(|_| i % 2 == 0 || *c != chords[i - 1]) {
            p.text(all.x0 + 3 + i as i32 * 40, y - 13, Small, Dark, &chord_name(note, chord));
        }
    }
    p.pill(all, Dark);
    let lines: [&Line; BARS] = core::array::from_fn(|i| &s.song.patterns[first + i].tracks[s.track]);
    let notes = || lines.iter().flat_map(|l| l.iter()).filter(|s| s.on());
    let (low, high) = notes().fold((HIGH, LOW), |(a, b), s| {
        let top = CHORDS_ABOVE[s.chord as usize % CHORDS_ABOVE.len()].iter().max().copied().unwrap_or(0);
        (a.min(s.note), b.max(s.note + top))
    });
    let (low, span) = (low as i32, (high as i32 - low as i32).max(7));
    let h = all.y1 - all.y0 - 24;
    for (b, line) in lines.iter().enumerate() {
        let x0 = all.x0 + b as i32 * 80;
        if b > 0 {
            for y in (all.y0 + 4..all.y1 - 4).step_by(4) {
                p.dot(x0, y, Light);
            }
        }
        if s.playing() && b == bar % BARS {
            p.fill(area(x0 + 4 + s.look.step as i32 * 9 / 2, all.y1 - 5, 5, 2), Light);
        }
        for (i, n) in line.iter().enumerate().filter(|n| n.1.on()) {
            let x = x0 + 4 + i as i32 * 9 / 2;
            if s.track < DRUMS {
                let tall = 4 + n.loud as i32 * h / 110;
                p.fill(area(x, all.y1 - 10 - tall, 3, tall), Light);
                continue;
            }
            let until = line[i + 1..].iter().position(Step::on).map_or(2 * STEPS, |k| 2 * (k + 1));
            let long = (n.long as usize).min(until) as i32 * 9 / 4;
            let right = (x + long - 1).max(x + 3).min(all.x1 - 4);
            for a in CHORDS_ABOVE[n.chord as usize % CHORDS_ABOVE.len()] {
                let y = all.y1 - 13 - (n.note as i32 + *a as i32 - low) * h / span;
                p.fill(area(x, y, right - x, 3), Light);
            }
        }
    }
    if notes().next().is_none() {
        p.middle(w / 2, (all.y0 + all.y1) / 2 - 4, Small, Light, "Nothing here yet.");
    }
}

/// The circle of sixteen steps, and what can be turned. Gives back where it ends.
fn rhythm(s: &Studio, p: &mut Picture, bar: usize) -> i32 {
    let w = p.size().0;
    let line = &s.song.patterns[bar].tracks[s.track];
    let (centre, r) = ((83, HEAD + 134), 66);
    let hits: Vec<usize> = (0..STEPS).filter(|i| line[*i].on()).collect();
    for (k, i) in hits.iter().enumerate() {
        let next = hits[(k + 1) % hits.len()];
        let (a, b) = (round_at(centre, r, *i), round_at(centre, r, next));
        for (dx, dy) in [(0, 0), (1, 0), (0, 1)] {
            p.line((a.0 + dx, a.1 + dy), (b.0 + dx, b.1 + dy), Dark);
        }
    }
    let heard = (s.playing() && s.look.pattern as usize == bar).then_some(s.look.step as usize);
    for i in 0..STEPS {
        let (x, y) = round_at(centre, r, i);
        let on = line[i].on();
        if on {
            let size = 5 + line[i].loud as i32 / 25;
            p.disc(x, y, size + 2, Light);
            p.disc(x, y, size, Dark);
        } else {
            p.disc(x, y, if i % 4 == 0 { 4 } else { 3 }, Light);
            p.disc(x, y, if i % 4 == 0 { 2 } else { 1 }, Dark);
        }
        if heard == Some(i) {
            let (x, y) = round_at(centre, r + 14, i);
            p.disc(x, y, 3, Dark);
        }
    }
    p.pill(area(centre.0 - 19, centre.1 - 12, 40, 26), Light);
    p.middle(centre.0, centre.1 - 10, Big, Dark, &hits.len().to_string());
    let idea = &s.ideas.idea;
    let mut y = HEAD + 52;
    for (i, ask) in s.asks().iter().enumerate() {
        if *ask == Ask::Follow {
            y += 8;
        }
        let a = area(176, y, w - 184, 19);
        let on = s.ideas.line == i;
        if on {
            p.pill(a, Dark);
        }
        let ink = if on { Light } else { Dark };
        let (name, value) = match ask {
            Ask::Hits => ("Hits", idea.hits.to_string()),
            Ask::OutOf => ("Out of", format!("{} steps", idea.out_of)),
            Ask::Turn => ("Later by", if idea.turn == 1 { "1 step".into() } else { format!("{} steps", idea.turn) }),
            Ask::Push => ("Loud", PUSHES[idea.push as usize % PUSHES.len()].into()),
            Ask::Follow => ("Notes", FOLLOWS[idea.follow as usize % FOLLOWS.len()].into()),
            Ask::Octaves => ("Octaves", idea.octaves.to_string()),
            Ask::Long => ("Long", LONGS[idea.long as usize % LONGS.len()].into()),
            Ask::Bars if s.ideas.four => {
                let first = first_bar(bar as u8) as u8;
                ("Bars", format!("{} to {}", Studio::pattern_label(first), Studio::pattern_label(first + 3)))
            }
            Ask::Bars => ("Bars", format!("only {}", Studio::pattern_label(s.pattern))),
        };
        p.text(a.x0 + 7, a.y0 + 6, Small, ink, name);
        p.right(a.x1 - 7, a.y0 + 6, Bold, ink, &value);
        y += 20;
    }
    HEAD + 234
}

/// Eight places, and the chords of the key on two rows of keys. Gives back where it ends.
fn chord_board(s: &Studio, p: &mut Picture) -> i32 {
    let h = &s.song.head;
    let all = slots(&s.song, s.pattern);
    let first = first_bar(s.pattern);
    let heard = s.playing().then_some((s.look.pattern as usize, s.look.step as usize * 2 / STEPS));
    for (i, c) in all.iter().enumerate() {
        let a = area(8 + i as i32 * 40, HEAD + 60, 38, 34);
        if i % 2 == 0 {
            p.text(a.x0 + 2, a.y0 - 12, Small, Dark, &Studio::pattern_label((first + i / 2) as u8));
        }
        let on = s.ideas.slot == i;
        if on || c.is_some() {
            p.pill(a, Dark);
            if !on {
                p.pill(a.inside(1), Light);
            }
        }
        let ink = if on { Light } else { Dark };
        match c {
            Some((n, c)) => {
                let name = chord_name(*n, *c);
                p.middle(a.x0 + 19, a.y0 + 12, if name.len() < 5 { Bold } else { Small }, ink, &name);
            }
            None => p.fill(area(a.x0 + 15, a.y0 + 16, 8, 1), ink),
        }
        if heard == Some((first + i / 2, i % 2)) {
            p.fill(area(a.x0 + 2, a.y1 + 2, 34, 3), Dark);
        }
    }
    let good = s.good_next();
    let y = HEAD + 116;
    p.text(8, y - 10, Small, Dark, "Chords that fit. The thick ones go well here.");
    for (row, keys) in [UPPER, LOWER].into_iter().enumerate() {
        for (d, c) in keys.chars().take(7).enumerate() {
            let a = area(8 + d as i32 * 46, y + 4 + row as i32 * 42, 43, 38);
            let Some((note, chord)) = s.chord_key(c) else { continue };
            let down = s.struck == Some(c);
            p.pill(a, Dark);
            if !down {
                p.pill(a.inside(if good.contains(&d) { 4 } else { 1 }), Light);
            }
            let ink = if down { Light } else { Dark };
            let name = chord_name(note, chord);
            p.middle(a.x0 + 21, a.y0 + 8, if name.len() < 5 { Bold } else { Small }, ink, &name);
            p.middle(a.x0 + 21, a.y0 + 23, Small, ink, &c.to_string());
        }
    }
    let y = y + 94;
    let x = p.text(8, y, Small, Dark, "Played ");
    p.text(x, y, Bold, Dark, HOWS[s.ideas.how % HOWS.len()]);
    p.right(328, y, Small, Dark, &format!("{} {}", note_name(h.root), SCALES[h.scale as usize].0));
    y + 14
}

fn help(s: &Studio, p: &mut Picture) {
    let w = p.size().0;
    p.fill(area(0, 0, w, HEAD), Dark);
    p.text(10, 10, Bold, Light, "All keys");
    p.right(w - 10, 10, Small, Light, if s.help_more { "Any key: back" } else { "?: more   Any other key: back" });
    let one: &[(&str, &str)] = &[
        ("space", "Play and stop"),
        ("a to l", "Play notes, low row"),
        ("q to p", "Play notes, high row. Drums: loud"),
        ("z x", "Lower, higher"),
        ("1 to 8", "Go to a track"),
        ("9", "Mixer"),
        ("0", "Stage"),
        ("!", "Silence this track"),
        (", .", "Undo, do it again"),
        ("F4", "Back. From Beat: leave"),
        ("", "Beat"),
        ("Enter", "Put a step, or take it away"),
        ("c", "Write what you play"),
        ("b", "Next thing about a step"),
        ("n m", "Less, more. N M: a lot"),
        ("v", "Hold a step: knobs change only it"),
        ("C V", "Copy, paste a track or pattern"),
        ("B", "Mark steps. Twice: the pattern"),
        ("", "Ideas: F1 on Beat"),
        ("Enter", "Surprise me: this track, in key"),
        ("b", "Surprise me: the whole band"),
        ("↑↓ ←→", "Spread hits evenly, follow the chords"),
        ("a to j", "Chord track: three notes of the key"),
        ("q to u", "Chord track: four notes of the key"),
        ("Backspace", "As it was. Chords: empty this place"),
    ];
    let two: &[(&str, &str)] = &[
        ("", "Song"),
        ("Enter", "Track in or out. On top: open it"),
        ("b", "Next thing about a part"),
        ("B C V", "Mark, copy, paste parts"),
        ("c", "Take away: squares, text, sound file"),
        ("", "Songs: F3 on Song"),
        ("b n m", "Lesson, metronome, tuner"),
        ("", "Sound"),
        ("←→ ↑↓", "Choose a knob, turn it"),
        ("n m", "Turn it by one"),
        ("F2", "Recordings: make, cut, spread out"),
        ("", "Mixer"),
        ("b v c", "Balance, only this, sound check"),
        ("", "Stage"),
        ("1 to 8", "Silence one, let it back in"),
        ("b n m", "Drums out, stutter, into the echo"),
        ("z", "Drum fill into the next bar"),
        ("←→", "Choose the scene that comes next"),
        ("v", "Stay in this scene, go on"),
        ("↑↓ Enter", "Sweep the whole mix, sweep off"),
        ("c", "Keep the take, when it has stopped"),
        ("x", "Play the take"),
        ("Backspace", "Throw the take away"),
    ];
    let mut y = HEAD + 12;
    for (key, what) in if s.help_more { two } else { one } {
        if key.is_empty() {
            let x = p.text(10, y + 6, Bold, Dark, what) + 8;
            p.fill(area(x, y + 10, w - 10 - x, 1), Dark);
            y += 21;
        } else {
            p.text(14, y, Bold, Dark, key);
            p.text(84, y, Small, Dark, what);
            y += 14;
        }
    }
}

/// The picture shown before anything else is ready.
pub fn hello(p: &mut Picture) {
    let (w, h) = p.size();
    p.clear();
    p.middle(w / 2, h / 2 - 30, Huge, Dark, "Studio");
    p.middle(w / 2, h / 2 + 12, Small, Dark, "Warming up");
}
