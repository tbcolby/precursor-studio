//! What the keys do. Knows nothing of sound or storage: it hands out
//! [`Order`]s for the engine and [`Wish`]es for the app.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use precursor_appkit_core::keys::Key;

use crate::engine::{Engine, From, Look, Trick};
use crate::feed::Report;
use crate::kit;
use crate::math::SEMITONE;
use crate::screens::full_note;
use crate::show::{Act, Show, TRICKS};
use crate::song::*;
use crate::songs::{pattern_name, SONGS};
use crate::tape::{self, Take, Tape};
use crate::tapes;

mod arrange;
mod away;
pub use away::{Away, Door};
use arrange::Clip;
pub use arrange::{Block, ASKS};
mod stage;
mod ideas;
pub use ideas::{Ask, Ideas};
mod lesson;
pub use lesson::{HELLO, LESSON};
mod tools;
pub use tools::{nearest, Metro, Other, Tools, BETWEEN, PACE, PACES, SILENT, STRINGS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Stay,
    Leave,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Beat,
    /// Help with the tune.
    Ideas,
    Sound,
    /// The recordings of the song.
    Tapes,
    Song,
    Songs,
    Mixer,
    Stage,
    /// How the sound gets out.
    Check,
    /// How a song gets out, and others in.
    Away,
    Metronome,
    Tuner,
    Help,
}

/// For the engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Order {
    /// The song changed.
    Sync,
    Play(From),
    Stop,
    Hush,
    Queue(u8),
    Note { track: u8, note: u8, loud: u8, chord: u8 },
    /// Already played by hand: leave this step out once.
    Skip { track: u8, step: u8 },
    Mutes(u8),
    /// Done on stage.
    Act(Act),
    Sweep(i32),
    /// Play the take that was kept, or keep the one just made.
    Perform,
    Keep,
    Volume(u8),
    /// Even out the levels from what was heard.
    Balance,
    /// The sound check plays, or is over.
    Check(bool),
    /// Something else borrows the engine, or gives it back.
    Other(Option<Other>),
    /// The metronome goes faster or slower, without missing a beat.
    Pace,
    /// Record, this many samples at most.
    Record(tape::From, usize),
    /// The recording ends here, or was never wanted.
    Recorded(bool),
}

/// For whoever keeps the songs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    /// Open one of those that come with it.
    Given(usize),
    New,
    /// The very first song of one's own, made up on the spot.
    Hello,
    /// An empty song, and the lesson about it.
    Lesson,
    /// Open the person's own song, by its place on the shelf.
    Open(usize),
    Delete(usize),
    /// Bring back the song just deleted.
    Restore,
    /// Open the song that was open before.
    Former,
}

/// Where the open song comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Home {
    /// One of those that come with it. The first change makes it a new song.
    Given(u8),
    New,
    Own,
}

/// A piece of a song as it was.
enum Part {
    Head(alloc::boxed::Box<Head>),
    Line(u8, u8, alloc::boxed::Box<Line>),
    Tape(u8, Option<Arc<Tape>>),
    /// Who was silent. Not a part of the song.
    Mutes(u8),
    Show(Option<Arc<Show>>),
}

/// Pieces that changed together, and what the person was turning.
struct Change {
    parts: Vec<Part>,
    turning: Option<(u8, u8, u8)>,
}

/// Room for about 40 KB of the past.
const PAST: usize = 220;
/// Samples of old recordings the past may hold on to.
const PAST_TAPE: usize = 24_000;

#[derive(Default)]
pub struct Past {
    back: Vec<Change>,
    forward: Vec<Change>,
    /// The oldest changes had to go.
    cut: bool,
}

/// Another song that was open, with its own past. Undo goes back to it.
struct Former {
    /// It was opened after this one: "do it again" leads there.
    ahead: bool,
    past: Past,
}

/// The places on the sound page: a ready-made sound, the machine, sixteen knobs.
pub const PLACES: usize = 2 + KNOBS;

/// What a step can be asked for.
pub const DETAILS: [&str; 6] = ["Note", "Loud", "Long", "Hits", "Slide", "Chord"];

/// The settings above the rows of a song.
pub const SETTINGS: [&str; 8] = ["Name", "Tempo", "Key", "Scale", "Swing", "Kick push", "Echo time", "Echo back"];

/// The dials at the end of the mixer, after the tracks.
pub const WHOLE: [&str; 6] = ["Loud", "Low", "High", "Room", "Tape", "Volume"];

/// How loud each track is when a mix sounds right, as [`Engine::loud_was`] counts,
/// taken from the songs that come with it. Only the distances matter.
const RIGHT: [i32; TRACKS] = [2892, 3062, 2892, 2807, 2807, 3019, 2849, 2934];

/// The lines of the recordings page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Which,
    From,
    Long,
    Slices,
    Way,
    Microphone,
    Pattern,
    Ready,
    Spread,
    Trim,
    Remove,
}

pub const ITEMS: [Item; 11] = [
    Item::Which,
    Item::From,
    Item::Long,
    Item::Slices,
    Item::Way,
    Item::Microphone,
    Item::Pattern,
    Item::Ready,
    Item::Spread,
    Item::Trim,
    Item::Remove,
];

/// A recording being made, as the screen shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Making {
    pub from: tape::From,
    pub waiting: bool,
    pub level: i32,
    pub len: usize,
    pub most: usize,
}

pub struct Studio {
    pub song: Song,
    /// The song as the engine and the past know it.
    before: Song,
    past: Past,
    /// The song that was open before this one.
    former: Option<Former>,
    pub home: Home,
    /// Counts changes, so that the app knows when to save.
    pub edits: u32,
    pub page: Page,
    pub track: usize,
    pub step: usize,
    /// The cursor is on the row of patterns, above the tracks.
    pub top: bool,
    pub pattern: u8,
    pub detail: usize,
    pub place: usize,
    /// Knobs change only the step under the cursor.
    pub hold: bool,
    /// The piano writes.
    pub write: bool,
    pub octaves: [u8; TRACKS],
    last: [Step; TRACKS],
    clip: Option<Clip>,
    /// Parts of a song that were copied.
    parts: Vec<Row>,
    /// Where marking began: a step and a track, or a part. The cursor is the other end.
    mark: Option<(usize, usize)>,
    /// On the song page: a setting, or a row and what in it.
    pub setting: Option<usize>,
    pub row: usize,
    /// Which of [`ASKS`].
    pub ask: usize,
    /// Typing a name.
    pub naming: Option<String>,
    pub shelf: Vec<Name>,
    pub pick: usize,
    pub asking: bool,
    /// A song was just deleted, and can still come back.
    pub gone: bool,
    pub mutes: u8,
    /// The mutes as the past knows them.
    were: u8,
    /// Only one track is to be heard: that one, and who was silent before.
    only: Option<(u8, u8)>,
    /// On the mixer: a track, or [`WHOLE`] of the mix.
    pub fader: usize,
    pub volume: u8,
    /// On the recordings page: the line, the recording, and the ready-made one offered.
    pub item: usize,
    pub reel: usize,
    pub ready: usize,
    pub making: Option<Making>,
    /// Made, but not looked at yet.
    made: Option<Take>,
    /// There is a microphone to listen to.
    pub microphone: bool,
    pub reel_shape: Vec<(i8, i8)>,
    shown_reel: u32,
    pub report: Option<Report>,
    pub checking: bool,
    pub sweep: i32,
    pub help_from: Page,
    /// The second page of the help.
    pub help_more: bool,
    pub ideas: Ideas,
    /// There while its page is open.
    pub away: Option<alloc::boxed::Box<Away>>,
    pub tools: Tools,
    /// What the engine plays instead of the song.
    pub other: Option<Other>,
    /// How far the lesson is.
    pub lesson: Option<usize>,
    /// What a new owner is told, at the very first start.
    pub hello: Option<usize>,
    /// Milliseconds, from whoever has a clock. Only the differences matter.
    pub now: u32,
    /// Said once, until the next key.
    pub say: String,
    orders: Vec<Order>,
    wish: Option<Wish>,
    // What the engine said last.
    pub look: Look,
    pub scope: [i8; 256],
    pub scope_at: usize,
    pub queued: Option<u8>,
    pub tricks: [bool; TRICKS],
    /// On stage: the scene to begin with, the one that was chosen to come next,
    /// and whether this one goes round.
    pub start: u8,
    pub going: Option<u8>,
    pub staying: bool,
    /// A take is being played again, and who was silent before it began.
    pub performing: bool,
    were_mutes: Option<u8>,
    /// Steps and moves of the take that could be kept.
    pub fresh: Option<(u16, usize)>,
    pub sounding: bool,
    /// There is no loudspeaker here.
    pub silent: bool,
    /// The note of the page's sound, drawn, and one or two of its waves close up.
    pub shape: Vec<(i16, i16)>,
    pub close: Vec<(i16, i16)>,
    shown_sound: Option<(Patch, u8)>,
    /// Which piano key was hit last.
    pub struck: Option<char>,
    struck_for: u8,
    /// For the dancers: moments since the last hit, counted down, and which way it leans.
    pub hops: [u8; TRACKS],
    pub hop_side: [bool; TRACKS],
    hits: [u8; TRACKS],
    /// How far the limiter holds the mix down, falling slowly.
    pub squeeze: u8,
    /// How loud each track is: up at once, down slowly, so that nothing flickers.
    pub meters: [u8; TRACKS],
    ticks: u32,
}

/// How many parts of the whole note, and samples in each: 0.8 seconds.
const SHAPE: (usize, usize) = (200, 32);
const CLOSE: usize = 110;
/// Columns of the picture of a recording.
pub const REEL: usize = 304;

/// The two rows of letters.
pub const LOWER: &str = "asdfghjkl";
pub const UPPER: &str = "qwertyuiop";
/// As a piano: white keys below, black ones above.
pub const PIANO: &str = "awsedftgyhujkolp";

fn turned(value: u8, by: i32, low: u8, high: u8) -> u8 { (value as i32 + by).clamp(low as i32, high as i32) as u8 }

fn round(value: usize, by: i32, n: usize) -> usize { (value as i32 + by).rem_euclid(n as i32) as usize }

impl Studio {
    pub fn new() -> Self {
        let song = SONGS[0].song();
        let mut s = Studio {
            before: song.clone(),
            song,
            past: Past::default(),
            home: Home::Given(0),
            edits: 0,
            page: Page::Beat,
            track: 0,
            step: 0,
            top: false,
            pattern: 0,
            detail: 0,
            place: 0,
            hold: false,
            write: false,
            octaves: [5, 5, 5, 5, 3, 5, 5, 4],
            last: [Step { loud: 78, ..Step::EMPTY }; TRACKS],
            clip: None,
            parts: Vec::new(),
            mark: None,
            setting: None,
            row: 0,
            ask: 0,
            naming: None,
            shelf: Vec::new(),
            pick: 0,
            asking: false,
            gone: false,
            mutes: 0,
            were: 0,
            former: None,
            only: None,
            fader: 0,
            volume: 90,
            squeeze: 0,
            item: 0,
            reel: 0,
            ready: 1,
            making: None,
            made: None,
            microphone: false,
            reel_shape: Vec::new(),
            shown_reel: 0,
            report: None,
            checking: false,
            sweep: 0,
            help_from: Page::Beat,
            help_more: false,
            ideas: Ideas::new(),
            away: None,
            tools: Tools::new(),
            other: None,
            lesson: None,
            hello: None,
            now: 0,
            say: String::new(),
            orders: alloc::vec![Order::Volume(90)],
            wish: None,
            look: Look::default(),
            scope: [0; 256],
            scope_at: 0,
            queued: None,
            tricks: [false; TRICKS],
            start: 0,
            going: None,
            staying: false,
            performing: false,
            were_mutes: None,
            fresh: None,
            sounding: false,
            silent: false,
            shape: Vec::new(),
            close: Vec::new(),
            shown_sound: None,
            struck: None,
            struck_for: 0,
            hops: [0; TRACKS],
            hop_side: [false; TRACKS],
            hits: [0; TRACKS],
            meters: [0; TRACKS],
            ticks: 0,
        };
        s.settle();
        s
    }

    /// Put the cursor somewhere sensible in a song just opened.
    fn settle(&mut self) {
        self.pattern = self.song.row(0).pattern;
        // The busiest of the first patterns shows best what the song is.
        let full = |p: u8| self.song.patterns[p as usize].tracks.iter().flatten().filter(|s| s.on()).count();
        if let Some(best) = (0..4).max_by_key(|p| (full(*p), 4 - *p)) {
            if full(best) > full(self.pattern) + 8 {
                self.pattern = best;
            }
        }
        for t in 0..TRACKS {
            let start = Step { loud: 78, note: if t < DRUMS { 60 } else { (self.octaves[t] + 1) * 12 + self.song.head.root }, ..Step::EMPTY };
            let written = self.song.patterns.iter().flat_map(|p| p.tracks[t]).find(|s| s.on());
            self.last[t] = written.map_or(start, |s| Step { held: [FREE; HELD], slide: false, roll: 1, ..s });
        }
        (self.track, self.step, self.top, self.row, self.setting, self.mark) = (0, 0, false, 0, None, None);
        (self.hold, self.write, self.mutes, self.were, self.sweep, self.only) = (false, false, 0, 0, 0, None);
        (self.start, self.were_mutes) = (0, None);
        self.shown_sound = None;
    }

    /// Start working on this song. Undo leads back to the one that was open.
    pub fn open(&mut self, song: Song, home: Home) {
        self.former = Some(Former { ahead: false, past: core::mem::take(&mut self.past) });
        self.show(song, home);
    }

    /// Nothing leads back: the song that was open is gone.
    pub fn forget_former(&mut self) { self.former = None; }

    /// Go back, or forward, to the song that was open before this one.
    pub fn reopen(&mut self, song: Song, home: Home) {
        let Some(f) = self.former.take() else { return };
        let past = core::mem::replace(&mut self.past, f.past);
        self.former = Some(Former { ahead: !f.ahead, past });
        self.show(song, home);
        self.say = format!("{} {}.", if f.ahead { "Forward to" } else { "Back to" }, self.song.head.name.as_str());
    }

    fn show(&mut self, song: Song, home: Home) {
        self.end_tools();
        self.song = song;
        self.before.copy_from(&self.song);
        self.home = home;
        self.edits = 0;
        self.settle();
        self.orders.extend([Order::Hush, Order::Mutes(0), Order::Sync]);
        self.page = Page::Beat;
        (self.away, self.lesson, self.hello) = (None, None, None);
    }

    pub fn take_wish(&mut self) -> Option<Wish> { self.wish.take() }

    pub fn changed(&self) -> bool { self.edits > 0 }

    /// A new name that isn't a change to undo.
    pub fn rename(&mut self, name: Name) {
        self.song.head.name = name;
        self.before.head.name = name;
        // Undo keeps whole heads; the old name must not come back with one.
        for p in self.past.back.iter_mut().chain(&mut self.past.forward).flat_map(|c| &mut c.parts) {
            if let Part::Head(h) = p {
                h.name = name;
            }
        }
    }

    pub fn saved(&mut self) {
        self.edits = 0;
        self.home = Home::Own;
    }

    // ---- The engine ----

    /// Tell the engine what the keys asked for.
    pub fn conduct(&mut self, e: &mut Engine) {
        for o in core::mem::take(&mut self.orders) {
            match o {
                // The song waits while something else is played.
                Order::Sync if self.other.is_some() => {}
                Order::Sync => e.sync(&self.song),
                Order::Play(from) => {
                    e.play(from);
                    self.sweep = 0;
                }
                Order::Stop => e.stop(),
                Order::Hush => e.hush(),
                Order::Queue(p) => e.queue(p),
                Order::Note { track, note, loud, chord } => e.note(track as usize, note, loud, chord),
                Order::Skip { track, step } => e.skip(track, step),
                Order::Mutes(m) => e.act(Act::Mutes(m)),
                Order::Act(a) => e.act(a),
                Order::Perform => self.perform(e),
                Order::Keep => self.keep_take(e),
                Order::Sweep(to) => e.sweep(to),
                Order::Volume(v) => e.set_volume(v),
                Order::Balance => self.balance(e),
                Order::Check(true) => {
                    e.sync(&Song::check());
                    e.mutes = 0;
                    e.play(From::Row(0));
                }
                Order::Other(o) => self.conduct_other(e, o),
                Order::Pace => e.sync(&self.tools.metro.song()),
                Order::Record(from, most) => {
                    // The bar and its recording begin with the same sample.
                    e.take = None;
                    if from == tape::From::Studio { e.play(From::Pattern(self.pattern)) } else { e.stop() }
                    e.take = Some(Take::new(from, most));
                }
                Order::Recorded(keep) => {
                    let take = e.take.take();
                    self.making = None;
                    if keep {
                        self.made = take;
                    }
                    e.stop();
                }
                Order::Check(false) => {
                    e.stop();
                    e.sync(&self.song);
                    e.mutes = self.mutes;
                }
            }
        }
    }

    /// Turn the levels so that the tracks are as far apart as in a good mix. The
    /// whole stays about as loud as it was.
    fn balance(&mut self, e: &mut Engine) {
        let was = e.loud_was();
        let off = |t: usize| was[t].map(|w| w - RIGHT[t]);
        let known = (0..TRACKS).filter_map(off).count() as i32;
        if known < 2 {
            self.say = "Play a few bars first, so that it can listen.".into();
            return;
        }
        let mean = (0..TRACKS).filter_map(off).sum::<i32>() / known;
        for t in 0..TRACKS {
            if let Some(off) = off(t) {
                // A step of the knob is a twelfth and a half of an octave.
                let k = &mut self.song.head.patches[t].knobs[knob::LEVEL];
                let by = (off - mean) * 100;
                *k = (*k as i32 - (by + by.signum() * 1024) / 2048).clamp(30, 100) as u8;
            }
        }
        e.forget_loud();
        self.say = "Balanced. Comma puts it back.".into();
        self.commit(None);
        e.sync(&self.song);
    }

    /// See how far it is. `late` samples are still waiting to be heard.
    pub fn watch(&mut self, e: &mut Engine, late: usize) {
        self.look = e.look(late);
        if e.take.as_ref().is_some_and(Take::done) {
            (self.made, self.making) = (e.take.take(), None);
            e.stop();
        }
        self.making = e.take.as_ref().map(|t| Making { from: t.from, waiting: t.waiting(), level: t.level(), len: t.len(), most: t.most() });
        let mark = self.song.head.tapes[self.reel];
        if self.page == Page::Tapes && self.shown_reel != mark {
            self.shown_reel = mark;
            self.reel_shape.clear();
            if let Some(t) = &self.song.tapes[self.reel] {
                self.reel_shape.extend(t.outline(REEL).map(|(a, b)| ((a >> 8) as i8, (b >> 8) as i8)));
            }
        }
        if !e.playing() {
            self.look.playing = false;
        }
        self.struck_for = self.struck_for.saturating_sub(1);
        if self.struck_for == 0 {
            self.struck = None;
        }
        self.ticks = self.ticks.wrapping_add(1);
        self.squeeze = self.look.squeeze.max(self.squeeze.saturating_sub(3));
        for (m, now) in self.meters.iter_mut().zip(self.look.levels) {
            *m = now.max(m.saturating_sub(8));
        }
        // The dancers move on one tick and the wave on the next: half the work each time.
        let dance = self.ticks % 2 == 0;
        if !dance {
            self.scope = *e.scope();
            self.scope_at = e.scope_at();
        }
        for t in (0..TRACKS).filter(|_| dance) {
            self.hops[t] = self.hops[t].saturating_sub(1);
            // One hop ends before the next begins, however fast the hits come.
            if self.hits[t] != self.look.hits[t] && self.hops[t] == 0 {
                self.hits[t] = self.look.hits[t];
                self.hops[t] = 4;
                self.hop_side[t] ^= true;
            }
        }
        if e.playing() && !self.look.song && self.goes_round() && e.queued().is_none() {
            let now = e.pattern();
            e.queue(crate::ideas::first_bar(now) as u8 + (now + 1) % crate::ideas::BARS as u8);
        }
        self.queued = e.queued();
        self.tricks = e.tricks();
        self.watch_stage(e);
        self.watch_tools(e);
        self.watch_lesson();
        self.sounding = !e.quiet();
        // Work out what the sound looks like, if it is on the screen and has changed.
        let now = (self.patch_here(), self.last[self.track].note);
        if self.page == Page::Sound && self.shown_sound != Some(now) {
            self.shown_sound = Some(now);
            self.shape.resize(SHAPE.0, (0, 0));
            e.outline(&now.0, now.1, SHAPE.1, &mut self.shape);
            // Close up: a stretch from 60 ms in, where the start is over.
            let skip = 480;
            self.close.resize(skip + CLOSE * 2, (0, 0));
            e.outline(&now.0, now.1, 1, &mut self.close);
            self.close.drain(..skip);
        }
    }

    pub fn playing(&self) -> bool { self.look.playing }

    /// What can move on the page without a key. Two that are the same draw the
    /// same picture. None: on this page something always moves.
    pub fn glance(&self) -> Option<impl PartialEq> {
        let sings = self.song.head.patches[self.track].machine == Machine::Sing;
        let mouth = match self.page {
            Page::Stage | Page::Mixer | Page::Check | Page::Tuner | Page::Tapes => return None,
            Page::Sound if sings => self.meters[self.track],
            _ => 0,
        };
        let l = &self.look;
        Some((
            (l.playing, l.song, l.pattern, l.step, l.row, l.time),
            (self.queued, self.struck, self.lesson, self.tools.at, self.making.is_some()),
            (mouth, self.silent, self.edits, self.say.len(), self.shown_sound),
        ))
    }

    // ---- Undo ----

    /// Keep what changed since the last time, tell the engine. Turning one thing
    /// further and further is one change.
    fn commit(&mut self, turning: Option<(u8, u8, u8)>) {
        let parts = self.differing();
        if parts.is_empty() {
            return;
        }
        self.past.forward.clear();
        // One past at a time: the other song keeps its name, not its history.
        self.former = self.former.take().filter(|f| !f.ahead).map(|f| {
            let cut = f.past.cut || !f.past.back.is_empty();
            Former { past: Past { cut, ..Past::default() }, ..f }
        });
        let same = turning.is_some() && self.past.back.last().is_some_and(|c| c.turning == turning);
        if !same {
            self.past.back.push(Change { parts, turning });
            while self.past.back.iter().map(|c| c.parts.len()).sum::<usize>() > PAST || self.past.back.len() > 1 && self.past_tape() > PAST_TAPE {
                self.past.back.remove(0);
                self.past.cut = true;
            }
        }
        self.after_change();
    }

    /// Samples in recordings, and bytes in takes, that only the past still knows.
    fn past_tape(&self) -> usize {
        let parts = self.past.back.iter().chain(&self.past.forward).flat_map(|c| &c.parts);
        let mut seen: Vec<*const Tape> = self.song.tapes.iter().flatten().map(Arc::as_ptr).collect();
        let mut all = 0;
        for p in parts {
            if let Part::Show(Some(s)) = p {
                all += s.moves.len() * size_of::<crate::show::Move>();
            }
            if let Part::Tape(_, Some(t)) = p {
                if !seen.contains(&Arc::as_ptr(t)) {
                    seen.push(Arc::as_ptr(t));
                    all += t.len();
                }
            }
        }
        all
    }

    fn after_change(&mut self) {
        if self.were != self.mutes {
            self.were = self.mutes;
            self.orders.push(Order::Mutes(self.mutes));
        }
        if self.song != self.before {
            self.before.copy_from(&self.song);
            self.edits += 1;
            self.orders.push(Order::Sync);
        }
    }

    /// The old state of every piece that is different now.
    fn differing(&self) -> Vec<Part> {
        let mut parts = Vec::new();
        if self.song.head != self.before.head {
            parts.push(Part::Head(alloc::boxed::Box::new(self.before.head)));
        }
        for (i, (new, old)) in self.song.patterns.iter().zip(&self.before.patterns).enumerate() {
            for t in (0..TRACKS).filter(|t| new.tracks[*t] != old.tracks[*t]) {
                parts.push(Part::Line(i as u8, t as u8, alloc::boxed::Box::new(old.tracks[t])));
            }
        }
        for i in 0..TAPES {
            if self.song.head.tapes[i] != self.before.head.tapes[i] {
                parts.push(Part::Tape(i as u8, self.before.tapes[i].clone()));
            }
        }
        if self.song.show != self.before.show {
            parts.push(Part::Show(self.before.show.clone()));
        }
        if self.mutes != self.were {
            parts.push(Part::Mutes(self.were));
        }
        parts
    }

    fn travel(&mut self, back: bool) {
        let from = if back { self.past.back.pop() } else { self.past.forward.pop() };
        self.mark = None;
        let Some(change) = from else {
            if self.former.as_ref().is_some_and(|f| f.ahead != back) && !(back && self.past.cut) {
                self.wish = Some(Wish::Former);
                return;
            }
            self.say = match back {
                true if self.past.cut => "Nothing left to undo. What came before is forgotten.",
                true => "Nothing left to undo.",
                false => "Nothing to do again.",
            }
            .into();
            return;
        };
        for p in change.parts {
            match p {
                Part::Head(h) => self.song.head = *h,
                Part::Mutes(m) => (self.mutes, self.only) = (m, None),
                Part::Show(s) => self.song.show = s,
                Part::Tape(i, tape) => self.song.tapes[i as usize] = tape,
                Part::Line(p, t, line) => {
                    self.song.patterns[p as usize].tracks[t as usize] = *line;
                    // Look at what changed.
                    if matches!(self.page, Page::Beat | Page::Sound) {
                        (self.pattern, self.track) = (p, t as usize);
                    }
                }
            }
        }
        let other = Change { parts: self.differing(), turning: None };
        if back { &mut self.past.forward } else { &mut self.past.back }.push(other);
        self.after_change();
        if self.past.back.is_empty() && !self.past.cut && matches!(self.home, Home::Given(_)) {
            // As it came: nothing to keep.
            self.edits = 0;
        }
        self.row = self.row.min(self.song.head.row_count as usize - 1);
        self.start = self.start.min(self.song.head.row_count - 1);
        self.say = if back { "Undone. The full stop key does it again." } else { "Done again." }.into();
    }

    // ---- What is under the cursor ----

    pub fn here(&self) -> &Step { &self.song.patterns[self.pattern as usize].tracks[self.track][self.step] }

    fn here_mut(&mut self) -> &mut Step { &mut self.song.patterns[self.pattern as usize].tracks[self.track][self.step] }

    /// The sound of the track, as the held step hears it.
    pub fn patch_here(&self) -> Patch {
        let mut p = self.song.head.patches[self.track];
        if self.hold {
            p.knobs = p.with(&self.here().held);
        }
        p
    }

    /// The step that is heard, if this pattern and page show it.
    pub fn heard_step(&self) -> Option<usize> {
        (self.look.playing && self.look.pattern == self.pattern).then_some(self.look.step as usize)
    }

    // ---- The piano ----

    /// Into how many slices the track's recording is cut, 1 if it isn't or has none.
    pub fn pieces(&self) -> usize { self.song.pieces(&self.patch_here()) }

    /// The note a letter plays on this track, and on which drum.
    pub fn letter(&self, c: char) -> Option<(usize, u8)> {
        let c = c.to_ascii_lowercase();
        // A recording in pieces: a piece to a key, along both rows.
        let pieces = self.pieces();
        if pieces > 1 {
            let at = LOWER.find(c).or_else(|| UPPER.find(c).map(|i| i + LOWER.len()))?;
            return (at < pieces).then_some((self.track, 60 + at as u8));
        }
        if self.track < DRUMS {
            let at = LOWER.find(c).or_else(|| UPPER.find(c)).filter(|i| *i < DRUMS)?;
            return Some((at, if at == self.track { self.last[at].note } else { 60 }));
        }
        let h = &self.song.head;
        let first = (self.octaves[self.track] + 1) * 12;
        let note = if h.scale == 0 {
            first as usize + PIANO.find(c)?
        } else {
            let from = first + h.root;
            let size = SCALES[h.scale as usize].1.count_ones() as usize;
            let at = LOWER.find(c).or_else(|| UPPER.find(c).map(|i| i + size))?;
            degree(from, at, h.root, h.scale) as usize
        };
        (LOW as usize..=HIGH as usize).contains(&note).then_some((self.track, note as u8))
    }

    fn strike(&mut self, c: char) {
        let Some((track, note)) = self.letter(c) else { return };
        self.struck = Some(c.to_ascii_lowercase());
        self.struck_for = 4;
        let hard = c.is_ascii_uppercase() || (track < DRUMS && UPPER.contains(c));
        let loud = if hard { 100 } else { 78 };
        self.last[track].note = note;
        let like = Step { loud, ..self.last[track] };
        self.orders.push(Order::Note { track: track as u8, note, loud, chord: like.chord });
        if track < DRUMS {
            self.track = track;
        }
        if !self.write || matches!(self.page, Page::Stage | Page::Songs | Page::Away) {
            return;
        }
        if self.look.playing {
            // To the nearest step of what is heard.
            let mut step = self.look.step as usize;
            let late = self.look.part > 127;
            if late {
                step = (step + 1) % STEPS;
                self.orders.push(Order::Skip { track: track as u8, step: step as u8 });
            }
            self.pattern = self.look.pattern;
            self.song.patterns[self.pattern as usize].tracks[track][step] = Step { held: [FREE; HELD], ..like };
        } else {
            *self.here_mut() = like;
            self.step = (self.step + 1) % STEPS;
        }
        self.commit(None);
    }

    fn sound_here(&mut self) {
        let s = *self.here();
        if s.on() && !self.look.playing {
            self.orders.push(Order::Note { track: self.track as u8, note: s.note, loud: s.loud, chord: s.chord });
        }
    }

    // ---- Keys ----

    pub fn on_key(&mut self, key: Key) -> Action {
        self.say.clear();
        self.struck = None;
        let (page, pattern) = (self.page, self.pattern);
        let action = self.press(key);
        // What is marked belongs to the page and pattern it was marked on.
        if self.page != page || self.page == Page::Beat && self.pattern != pattern {
            self.mark = None;
        }
        if self.page != Page::Away && self.page != Page::Help {
            self.away = None;
        }
        if page == Page::Ideas && self.page != page && self.look.playing && !self.look.song {
            // Back to one pattern, round and round.
            self.orders.push(Order::Queue(self.pattern));
        }
        self.greet();
        self.tune_in();
        action
    }

    fn press(&mut self, key: Key) -> Action {
        if self.naming.is_some() {
            self.name_key(key);
            return Action::Stay;
        }
        if self.asking {
            self.asking = false;
            if key == Key::Enter {
                self.wish = Some(Wish::Delete(self.pick - SONGS.len() - 1));
            } else {
                self.say = "Kept.".into();
            }
            return Action::Stay;
        }
        if self.making.is_some() {
            match key {
                Key::Enter | Key::Char(' ') => self.orders.push(Order::Recorded(true)),
                Key::Backspace | Key::F(_) => {
                    self.orders.push(Order::Recorded(false));
                    self.say = "Nothing recorded.".into();
                }
                _ => {}
            }
            return Action::Stay;
        }
        if self.door_wanted() {
            if matches!(key, Key::Enter | Key::Backspace | Key::F(_)) {
                self.shut_door();
            }
            return Action::Stay;
        }
        if self.lesson_key(key) || self.hello_key(key) {
            return Action::Stay;
        }
        if self.page == Page::Help {
            if key == Key::Char('?') && !self.help_more {
                self.help_more = true;
            } else {
                self.page = self.help_from;
            }
            return Action::Stay;
        }
        if matches!(self.page, Page::Metronome | Page::Tuner) {
            match key {
                Key::F(_) | Key::Backspace => {
                    self.end_tools();
                    self.page = Page::Songs;
                }
                _ if self.page == Page::Tuner => self.tuner_key(key),
                _ => self.metronome_key(key),
            }
            return Action::Stay;
        }
        match key {
            Key::F(_) if self.page == Page::Check => {
                self.end_check();
                self.page = Page::Mixer;
            }
            Key::F(1) if self.page == Page::Beat => self.page = Page::Ideas,
            Key::F(1) => self.page = Page::Beat,
            Key::F(2) if self.page == Page::Sound => {
                self.page = Page::Tapes;
                self.hold = false;
                if let Machine::Tape(i) = self.song.head.patches[self.track].machine {
                    self.reel = i as usize;
                }
            }
            Key::F(2) => self.page = Page::Sound,
            Key::F(3) if self.page == Page::Song => {
                self.page = Page::Songs;
                self.pick = match self.home {
                    Home::Given(i) => i as usize,
                    _ => self.pick,
                };
            }
            Key::F(3) => {
                self.page = Page::Song;
                self.row = self.row.min(self.song.head.row_count as usize - 1);
            }
            Key::F(4) if self.page == Page::Beat => return Action::Leave,
            Key::F(4) => self.page = Page::Beat,
            Key::Enter | Key::Char(' ') if self.page == Page::Check => {
                if self.checking {
                    self.end_check();
                } else {
                    self.checking = true;
                    self.orders.push(Order::Check(true));
                }
            }
            _ if self.page == Page::Check => {}
            Key::Char(' ') => self.start_stop(),
            Key::Char('?') => (self.help_from, self.page, self.help_more) = (self.page, Page::Help, false),
            Key::Char('9') => {
                self.fader = self.track;
                self.page = if self.page == Page::Mixer { Page::Beat } else { Page::Mixer };
            }
            Key::Char('c') if self.page == Page::Songs && !self.picked_is_open() => self.say = "Enter opens that one. Then c takes it away.".into(),
            Key::Char('c') if matches!(self.page, Page::Song | Page::Songs) => self.take_away(),
            Key::Char('0') => self.page = if self.page == Page::Stage { Page::Beat } else { Page::Stage },
            Key::Char(c @ '1'..='8') => {
                let t = c as usize - '1' as usize;
                if self.page == Page::Stage {
                    self.mute(t);
                }
                (self.track, self.fader) = (t, t);
                self.top = false;
            }
            Key::Char('!') => self.mute(self.track),
            Key::Char(',') if self.page == Page::Songs && self.gone => self.wish = Some(Wish::Restore),
            // What is on the page is the song as it was when it opened.
            Key::Char(c @ (',' | '.')) if self.page == Page::Away => {
                self.page = Page::Song;
                self.travel(c == ',');
            }
            Key::Char(',') => self.travel(true),
            Key::Char('.') => self.travel(false),
            Key::Char(c @ ('z' | 'x' | 'Z' | 'X')) if self.page != Page::Stage => {
                let o = &mut self.octaves[self.track];
                *o = turned(*o, if c.eq_ignore_ascii_case(&'x') { 1 } else { -1 }, 1, 6);
                self.idea_moved();
            }
            Key::Char(c) if self.place_chord(c) => {}
            Key::Char(c) if LOWER.contains(c.to_ascii_lowercase()) || UPPER.contains(c.to_ascii_lowercase()) => self.strike(c),
            _ => match self.page {
                Page::Beat => self.beat_key(key),
                Page::Ideas => self.ideas_key(key),
                Page::Sound => self.sound_key(key),
                Page::Tapes => self.tapes_key(key),
                Page::Song => self.song_key(key),
                Page::Songs => self.songs_key(key),
                Page::Mixer => self.mixer_key(key),
                Page::Stage => self.stage_key(key),
                Page::Away => self.away_key(key),
                Page::Help | Page::Check | Page::Metronome | Page::Tuner => {}
            },
        }
        Action::Stay
    }

    fn start_stop(&mut self) {
        self.orders.push(if self.look.playing {
            Order::Stop
        } else {
            Order::Play(match self.page {
                Page::Song if self.setting.is_none() => From::Row(self.row as u8),
                Page::Stage => From::Row(self.start),
                Page::Song | Page::Songs | Page::Away => From::Row(0),
                Page::Ideas if self.goes_round() => From::Pattern(crate::ideas::first_bar(self.pattern) as u8),
                _ => From::Pattern(self.pattern),
            })
        });
        // The next look tells, but another key may come first.
        self.look.playing = !self.look.playing;
    }

    /// Out of 100. Kept by the desk, not in the song.
    pub fn set_volume(&mut self, v: u8) {
        self.volume = v.min(100);
        self.orders.push(Order::Volume(self.volume));
    }

    pub fn end_check(&mut self) {
        if core::mem::take(&mut self.checking) {
            self.orders.push(Order::Check(false));
        }
    }

    pub fn mute(&mut self, track: usize) {
        self.only = None;
        self.mutes ^= 1 << track;
        self.commit(None);
    }

    /// `n` and `m` on what is chosen; as capitals, further.
    fn less_more(key: Key) -> Option<(i32, bool)> {
        match key {
            Key::Char('n') => Some((-1, false)),
            Key::Char('m') => Some((1, false)),
            Key::Char('N') => Some((-1, true)),
            Key::Char('M') => Some((1, true)),
            _ => None,
        }
    }

    fn beat_key(&mut self, key: Key) {
        if let Some((by, far)) = Self::less_more(key) {
            return if self.top { self.go_to(round(self.pattern as usize, by, PATTERNS) as u8) } else { self.change_detail(by, far) };
        }
        match key {
            Key::Left | Key::Right if self.top => {
                let by = if key == Key::Left { -1 } else { 1 };
                self.go_to(round(self.pattern as usize, by, PATTERNS) as u8);
            }
            Key::Left => self.step = round(self.step, -1, STEPS),
            Key::Right => self.step = round(self.step, 1, STEPS),
            Key::Up if self.top => (self.top, self.track) = (false, TRACKS - 1),
            // Marked steps stay inside the pattern.
            Key::Up if self.track == 0 && self.mark.is_some() => {}
            Key::Down if self.track == TRACKS - 1 && self.mark.is_some() => {}
            Key::Up if self.track == 0 => self.top = true,
            Key::Up => self.track -= 1,
            Key::Down if self.top => (self.top, self.track) = (false, 0),
            Key::Down if self.track == TRACKS - 1 => self.top = true,
            Key::Down => self.track += 1,
            Key::Enter if self.top => self.top = false,
            Key::Enter if self.here().on() => {
                *self.here_mut() = Step::EMPTY;
                self.commit(None);
            }
            Key::Enter => {
                *self.here_mut() = self.last[self.track];
                self.sound_here();
                self.commit(None);
            }
            Key::Backspace if self.top => {}
            Key::Backspace => self.clear_steps(),
            Key::Char('b') => self.detail = round(self.detail, 1, self.details()),
            Key::Char('B') => self.mark_steps(),
            Key::Char('c') => self.toggle_write(),
            Key::Char('v') => self.toggle_hold(),
            Key::Char('C') => self.copy_steps(),
            Key::Char('V') => self.paste_steps(),
            _ => {}
        }
    }

    fn toggle_write(&mut self) {
        self.write = !self.write;
        self.say = if self.write { "Writing: what you play goes into the pattern." } else { "Not writing: play what you like." }.into();
    }

    fn toggle_hold(&mut self) {
        self.top = false;
        if !self.hold && !self.here().on() {
            self.say = "Put a sound on this step first, then hold it.".into();
            return;
        }
        self.hold = !self.hold;
        if self.hold {
            self.page = Page::Sound;
            self.place = self.place.max(2);
            self.say = "Knobs now change this one step. v lets go.".into();
        }
    }

    /// Show another pattern, and play it next if one is going round.
    fn go_to(&mut self, p: u8) {
        self.pattern = p;
        if self.look.playing && !self.look.song {
            self.orders.push(Order::Queue(p));
        }
    }

    pub fn details(&self) -> usize { if self.track == CHORDS { 6 } else if self.track < DRUMS { 4 } else { 5 } }

    fn change_detail(&mut self, by: i32, far: bool) {
        self.detail = self.detail.min(self.details() - 1);
        let ((t0, t1), (s0, s1)) = self.block().unwrap_or(((self.track, self.track), (self.step, self.step)));
        let (h, detail) = (self.song.head, self.detail);
        let mut any = false;
        for t in t0..=t1 {
            let drum = t < DRUMS;
            let pieces = if t == self.track { self.pieces() } else { self.song.pieces(&h.patches[t]) };
            for s in self.song.patterns[self.pattern as usize].tracks[t][s0..=s1].iter_mut().filter(|s| s.on()) {
                any = true;
                match detail {
                    0 if pieces > 1 => s.note = 60 + round((s.note as i32 - 60).rem_euclid(pieces as i32) as usize, by, pieces) as u8,
                    0 if far => s.note = turned(s.note, 12 * by, LOW, HIGH),
                    0 if drum => s.note = turned(s.note, by, LOW, HIGH),
                    0 => s.note = next_note(s.note, by, h.root, h.scale),
                    1 => s.loud = turned(s.loud, by * if far { 20 } else { 5 }, 5, 100),
                    2 => s.long = turned(s.long, by * if far { 4 } else { 1 }, 1, 64),
                    3 => s.roll = turned(s.roll, by, 1, 4),
                    4 if !drum => s.slide = by > 0,
                    5 if t == CHORDS => s.chord = round(s.chord as usize, by, CHORD_NAMES.len()) as u8,
                    _ => {}
                }
            }
        }
        if !any {
            self.say = "Nothing here yet. Enter puts a sound on this step.".into();
            return;
        }
        let s = *self.here();
        if s.on() {
            self.last[self.track] = Step { held: [FREE; HELD], slide: false, roll: 1, ..s };
            if detail != 2 && detail != 4 {
                self.sound_here();
            }
        }
        let from = self.mark.map_or(0, |(s, t)| (1 + s + t * STEPS) as u8 | 128);
        self.commit(Some((detail as u8 | from & 128, self.track as u8 | (from & 127) << 3, self.pattern << 4 | self.step as u8)));
    }

    fn sound_key(&mut self, key: Key) {
        match key {
            Key::Left => self.place = round(self.place, -1, PLACES),
            Key::Right => self.place = round(self.place, 1, PLACES),
            // Down a row, and round.
            Key::Enter => self.place = if self.place < 2 { 2 } else if self.place + 4 < PLACES { self.place + 4 } else { 0 },
            Key::Up => self.turn(5),
            Key::Down => self.turn(-5),
            Key::Char('m') => self.turn(1),
            Key::Char('n') => self.turn(-1),
            Key::Char('M') => self.turn(20),
            Key::Char('N') => self.turn(-20),
            Key::Char('v') if self.hold => self.hold = false,
            Key::Char('v') => self.toggle_hold(),
            Key::Char('c') => self.toggle_write(),
            Key::Char('b') => {
                self.step = round(self.step, 1, STEPS);
                self.hold &= self.here().on();
            }
            // Back to how the track has it.
            Key::Backspace if self.hold && self.place >= 2 => {
                let knob = self.place as u8 - 2;
                self.here_mut().held.iter_mut().filter(|h| h.0 == knob).for_each(|h| *h = FREE);
                self.commit(None);
            }
            _ => {}
        }
    }

    fn turn(&mut self, by: i32) {
        let track = self.track;
        match self.place {
            0 => {
                let now = kit::ALL.iter().position(|k| k.1 == self.song.head.patches[track]);
                let next = match now {
                    // A capital goes seven on.
                    Some(i) => round(i, by.signum() * if by.abs() == 20 { 7 } else { 1 }, kit::ALL.len()),
                    // From a sound of one's own: the first that suits the track.
                    None => kit::ALL.iter().position(|k| k.1 == kit::START[track]).unwrap_or(0),
                };
                self.song.head.patches[track] = kit::ALL[next].1;
                (self.hold, self.shown_sound) = (false, None);
            }
            1 => {
                let p = &mut self.song.head.patches[track];
                // Those that need none, then the recordings there are.
                let reels = (0..TAPES).filter(|i| self.song.head.tapes[*i] != 0).map(|i| Machine::Tape(i as u8));
                let all: Vec<Machine> = Machine::ALL.into_iter().chain(reels).collect();
                let at = all.iter().position(|m| *m == p.machine).unwrap_or(0);
                p.machine = all[round(at, by.signum(), all.len())];
                if let Machine::Tape(i) = p.machine {
                    p.knobs = kit::tape(i, 0, 0).knobs;
                }
                self.hold = false;
            }
            place => {
                let knob = place - 2;
                let value = turned(
                    self.patch_here().knobs[knob],
                    match (self.song.head.patches[track].machine, knob) {
                        (_, knob::KIND) => by.signum() * 50,
                        (Machine::Tape(_), 2) => by.signum() * 20,
                        (Machine::Tape(_), 3) => by.signum() * 33,
                        _ => by,
                    },
                    0,
                    100,
                );
                if !self.hold {
                    self.song.head.patches[track].knobs[knob] = value;
                } else if !self.here_mut().hold(knob, value) {
                    self.say = "A step can hold three knobs. Backspace frees one.".into();
                }
            }
        }
        let held = if self.hold { self.step as u8 + 1 } else { 0 };
        self.commit(Some((100 + self.place as u8, track as u8, held)));
        // Hear it, if nothing else sounds.
        if !self.look.playing {
            let s = self.last[track];
            self.orders.push(Order::Note { track: track as u8, note: s.note, loud: s.loud, chord: s.chord });
        }
    }

    // ---- Recordings ----

    /// The recording on the page, if there is one.
    pub fn reel(&self) -> Option<&Arc<Tape>> { self.song.tapes[self.reel].as_ref() }

    /// How the track plays the recording on the page: as it is, or as it would.
    pub fn reel_patch(&self) -> Patch {
        let p = self.song.head.patches[self.track];
        if p.machine == Machine::Tape(self.reel as u8) { p } else { kit::tape(self.reel as u8, 0, 0) }
    }

    /// Put a recording on the reel, and let the track play it.
    fn thread(&mut self, tape: Tape, slices: u8, way: u8) {
        self.song.set_tape(self.reel, Some(Arc::new(tape)));
        self.song.head.patches[self.track] = kit::tape(self.reel as u8, slices, way);
        self.last[self.track].note = 60;
        self.shown_sound = None;
        self.commit(None);
    }

    /// Look at a recording that was just made. Takes a tenth of a second, so
    /// nobody may hold the engine meanwhile. True if there was one.
    pub fn develop(&mut self) -> bool {
        let Some(take) = self.made.take() else { return false };
        let bar = take.from == tape::From::Studio;
        let name = if bar { format!("Pattern {}", Self::pattern_label(self.pattern)) } else { format!("Recording {}", self.reel + 1) };
        match take.finish(&name) {
            Some(t) => {
                self.say = match (t.pitch, t.hits.len()) {
                    (_, n) if n > 2 => format!("Got it: {n} hits, and cut there. A letter for each."),
                    (Some(p), _) => {
                        let note = full_note(((p + SEMITONE / 2) / SEMITONE) as u8);
                        format!("Got it: {} {note}. Letters play it in tune.", if note.starts_with(['A', 'E', 'F']) { "an" } else { "a" })
                    }
                    _ => "Got it. Letters play it.".into(),
                };
                let slices = if t.hits.len() > 2 { 100 } else { 0 };
                self.thread(t, slices, 0);
            }
            None => self.say = "Nothing was heard.".into(),
        }
        true
    }

    /// The app is left: no recording goes on.
    pub fn forget_making(&mut self) {
        if self.making.take().is_some() {
            self.orders.push(Order::Recorded(false));
        }
    }

    /// What somebody recorded is not written over while another place is empty.
    /// A ready-made one may be: it can be had again.
    fn spare_reel(&mut self) {
        if self.reel().is_some_and(|t| !tapes::NAMES.contains(&t.name.as_str())) {
            if let Some(i) = (0..TAPES).find(|i| self.song.head.tapes[*i] == 0) {
                self.reel = i;
            }
        }
    }

    fn record(&mut self, from: tape::From) {
        self.spare_reel();
        let mut most = self.song.tape_room(self.reel);
        if from == tape::From::Microphone && !self.microphone {
            self.say = "No microphone here. Try a ready-made one.".into();
            return;
        }
        if from == tape::From::Studio {
            // One bar, to the sample.
            let bar = 8000 * 60 * 4 / self.song.head.tempo as usize;
            if self.song.patterns[self.pattern as usize].is_empty() {
                self.say = "This pattern is empty.".into();
                return;
            }
            if bar > most {
                most = 0;
            } else {
                most = bar;
            }
        }
        if most < 4000 {
            self.say = "No room for that. Remove or trim another recording.".into();
            return;
        }
        self.orders.push(Order::Record(from, most));
        self.making = Some(Making { from, waiting: from == tape::From::Microphone, level: 0, len: 0, most });
    }

    fn tapes_key(&mut self, key: Key) {
        let item = ITEMS[self.item];
        let (by, far) = match key {
            Key::Up => return self.item = round(self.item, -1, ITEMS.len()),
            Key::Down => return self.item = round(self.item, 1, ITEMS.len()),
            Key::Left => (-1, false),
            Key::Right => (1, false),
            Key::Enter => return self.act(item),
            Key::Backspace => return self.act(Item::Remove),
            Key::Char('c') => return self.toggle_write(),
            _ => match Self::less_more(key) {
                Some(x) => x,
                None => return,
            },
        };
        let knob = match item {
            Item::Which => return self.reel = round(self.reel, by, TAPES),
            Item::Ready => return self.ready = round(self.ready, by, tapes::NAMES.len()),
            Item::From => 0,
            Item::Long => 1,
            Item::Slices => 2,
            Item::Way => 3,
            _ => return,
        };
        if self.reel().is_none() {
            self.say = "Nothing on it yet. Try a ready-made one.".into();
            return;
        }
        let mut p = self.reel_patch();
        let k = &mut p.knobs[knob];
        *k = match knob {
            2 => turned((*k + 10) / 20, by, 0, 5) * 20,
            3 => turned((*k + 16) / 33, by, 0, 3) * 33,
            _ => turned(*k, by * if far { 10 } else { 1 }, 0, 100),
        };
        self.song.head.patches[self.track] = p;
        self.commit(Some((140 + knob as u8, self.track as u8, self.reel as u8)));
        if !self.look.playing {
            self.orders.push(Order::Note { track: self.track as u8, note: 60, loud: 90, chord: 0 });
        }
    }

    fn act(&mut self, item: Item) {
        match item {
            Item::Microphone => self.record(tape::From::Microphone),
            Item::Pattern => self.record(tape::From::Studio),
            Item::Ready => {
                self.spare_reel();
                let t = tapes::given(self.ready);
                if t.len() > self.song.tape_room(self.reel) {
                    self.say = "No room for that. Remove or trim another recording.".into();
                    return;
                }
                self.say = tapes::ABOUT[self.ready].into();
                let (slices, way) = tapes::SUITS[self.ready];
                self.thread(t, slices, way);
                if !self.look.playing {
                    self.orders.push(Order::Note { track: self.track as u8, note: 60, loud: 90, chord: 0 });
                }
            }
            Item::Which => self.item = if self.reel().is_some() { 1 } else { 7 },
            Item::From | Item::Long | Item::Slices | Item::Way if self.reel().is_some() => {
                self.orders.push(Order::Note { track: self.track as u8, note: 60, loud: 90, chord: 0 });
            }
            _ if self.reel().is_none() => self.say = "Nothing on it yet. Try a ready-made one.".into(),
            Item::Spread => self.spread(),
            Item::Trim => self.trim(),
            Item::Remove => {
                // Tracks that played it are silent now, and one undo brings it all back.
                self.song.set_tape(self.reel, None);
                self.say = "Removed. Comma brings it back.".into();
                self.commit(None);
            }
            _ => {}
        }
    }

    /// Put the pieces on the steps where they were in the recording.
    fn spread(&mut self) {
        let Some(t) = self.reel().cloned() else { return };
        let mut p = self.reel_patch();
        if crate::song::pieces(&t, &p.knobs) < 2 {
            p.knobs[2] = 100;
        }
        let n = crate::song::pieces(&t, &p.knobs);
        if n < 2 {
            self.say = "One long sound: there is nothing to cut.".into();
            return;
        }
        let (from, to) = crate::song::region(&t, &p.knobs);
        // A recording of about a bar is meant to be one.
        let bar = 8000 * 60 * 4 / self.song.head.tempo as usize;
        let long = to - from;
        let fits = long * 4 > bar * 3 && long * 3 < bar * 4;
        let step = (if fits { long } else { bar } / STEPS).max(1);
        let mut line = [Step::EMPTY; STEPS];
        let mut put = 0;
        for i in 0..n {
            let at = (crate::song::piece(&t, &p.knobs, i).0 - from + step / 2) / step;
            if at < STEPS && !line[at].on() {
                line[at] = Step { note: 60 + i as u8, loud: 95, ..Step::EMPTY };
                put += 1;
            }
        }
        self.song.head.patches[self.track] = p;
        self.song.patterns[self.pattern as usize].tracks[self.track] = line;
        self.say = format!("{put} pieces on the steps of {}. Space plays them.", Self::pattern_label(self.pattern));
        self.commit(None);
    }

    /// Keep what From and Long leave.
    fn trim(&mut self) {
        let Some(t) = self.reel().cloned() else { return };
        let mut p = self.reel_patch();
        let (from, to) = crate::song::region(&t, &p.knobs);
        if to - from == t.len() {
            self.say = "Set From and Long first.".into();
            return;
        }
        if to - from < 400 {
            self.say = "That would be too short.".into();
            return;
        }
        let new = Tape::new(t.name.as_str(), t.data()[from..to].to_vec());
        (p.knobs[0], p.knobs[1]) = (0, 100);
        self.song.head.patches[self.track] = p;
        self.song.set_tape(self.reel, Some(Arc::new(new)));
        self.say = "The rest is gone. Comma brings it back.".into();
        self.commit(None);
    }

    fn mixer_key(&mut self, key: Key) {
        let step = match key {
            Key::Left | Key::Right => {
                self.fader = round(self.fader, if key == Key::Left { -1 } else { 1 }, TRACKS + WHOLE.len());
                self.track = self.fader.min(TRACKS - 1);
                return;
            }
            Key::Char('b') => return self.orders.push(Order::Balance),
            Key::Char('c') => {
                self.orders.push(Order::Stop);
                return self.page = Page::Check;
            }
            Key::Enter if self.fader < TRACKS => return self.mute(self.track),
            Key::Char('v') if self.fader < TRACKS => return self.only_this(),
            Key::Up => 2,
            Key::Down => -2,
            _ => match Self::less_more(key) {
                Some((by, far)) => by * if far { 20 } else { 5 },
                None => return,
            },
        };
        let level = matches!(key, Key::Up | Key::Down);
        let h = &mut self.song.head;
        let k = match self.fader.checked_sub(TRACKS) {
            None => &mut h.patches[self.track].knobs[if level { knob::LEVEL } else { knob::ECHO }],
            Some(0) => &mut h.push,
            Some(1) => &mut h.low,
            Some(2) => &mut h.high,
            Some(3) => &mut h.room,
            Some(4) => &mut h.tape,
            Some(_) => &mut self.volume,
        };
        *k = turned(*k, step, 0, 100);
        if self.fader == TRACKS + WHOLE.len() - 1 {
            return self.orders.push(Order::Volume(self.volume));
        }
        self.commit(Some((120 + level as u8, self.fader as u8, 0)));
    }

    /// Silence everybody else, or let them back in.
    fn only_this(&mut self) {
        let t = self.track as u8;
        match self.only {
            Some((now, before)) if now == t => (self.mutes, self.only) = (before, None),
            other => {
                let before = other.map_or(self.mutes, |o| o.1);
                (self.mutes, self.only) = (!(1 << t), Some((t, before)));
            }
        }
        self.commit(None);
    }

    fn setting_key(&mut self, i: usize, key: Key) {
        let (by, far) = match key {
            Key::Up => return self.setting = Some(i.checked_sub(2).unwrap_or(i)),
            Key::Down if i + 2 < SETTINGS.len() => return self.setting = Some(i + 2),
            Key::Down => return self.setting = None,
            Key::Left | Key::Right => return self.setting = Some(i ^ 1),
            Key::Enter if i == 0 => return self.naming = Some(self.song.head.name.as_str().into()),
            _ => match Self::less_more(key) {
                Some(x) => x,
                None => return,
            },
        };
        let h = &mut self.song.head;
        let five = by * if far { 20 } else { 5 };
        match i {
            0 => {
                self.say = "Enter lets you type a name.".into();
                return;
            }
            1 => h.tempo = turned(h.tempo, by * if far { 10 } else { 1 }, TEMPO.0, TEMPO.1),
            2 => h.root = round(h.root as usize, by, 12) as u8,
            3 => h.scale = round(h.scale as usize, by, SCALES.len()) as u8,
            4 => h.swing = turned(h.swing, five, 0, 100),
            5 => h.duck = turned(h.duck, five, 0, 100),
            6 => h.echo = turned(h.echo, by, 0, ECHOES.len() as u8 - 1),
            _ => h.again = turned(h.again, five, 0, 100),
        }
        self.commit(Some((80 + i as u8, 0, 0)));
    }

    fn name_key(&mut self, key: Key) {
        let Some(name) = &mut self.naming else { return };
        match key {
            Key::Char(c) if c.is_ascii() && name.len() < NAME => name.push(c),
            Key::Char(_) => {}
            Key::Backspace => drop(name.pop()),
            Key::Enter => {
                let n = Name::new(name.trim());
                self.naming = None;
                if !n.as_str().is_empty() {
                    self.song.head.name = n;
                    self.commit(None);
                }
            }
            Key::F(4) => self.naming = None,
            _ => {}
        }
    }

    /// Lines on the songs page: those that come with it, "New song", then the person's own.
    pub fn picks(&self) -> usize { SONGS.len() + 1 + self.shelf.len() }

    /// The song under the cursor is the one that plays.
    fn picked_is_open(&self) -> bool {
        match self.pick.checked_sub(SONGS.len()) {
            None => self.home == Home::Given(self.pick as u8),
            Some(0) => self.home == Home::New,
            Some(k) => self.home == Home::Own && self.shelf.get(k - 1) == Some(&self.song.head.name),
        }
    }

    fn songs_key(&mut self, key: Key) {
        let n = self.picks();
        match key {
            Key::Up => self.pick = round(self.pick, -1, n),
            Key::Down => self.pick = round(self.pick, 1, n),
            Key::Enter if self.pick < SONGS.len() => {
                self.wish = Some(Wish::Given(self.pick));
            }
            Key::Char('b') => self.wish = Some(Wish::Lesson),
            Key::Char('n') => self.open_tools(Page::Metronome),
            Key::Char('m') => self.open_tools(Page::Tuner),
            Key::Enter if self.pick == SONGS.len() => self.wish = Some(Wish::New),
            Key::Enter => self.wish = Some(Wish::Open(self.pick - SONGS.len() - 1)),
            Key::Backspace if self.pick > SONGS.len() => self.asking = true,
            Key::Backspace => self.say = "These songs stay. Your own can be deleted.".into(),
            _ => {}
        }
    }

    /// "A1".
    pub fn pattern_label(p: u8) -> String { pattern_name(p).iter().map(|b| *b as char).collect() }
}

impl Default for Studio {
    fn default() -> Self { Self::new() }
}
