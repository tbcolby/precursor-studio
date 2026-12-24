//! The studio with its shelf of songs: when to save, what to open, what to say
//! when the memory won't have it. Storage itself is behind [`Shelf`].

use alloc::format;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;

use precursor_appkit_core::keys::Key;

use crate::engine::Engine;
use crate::song::{Name, Song, Trouble, TAPES};
use crate::songs::SONGS;
use crate::studio::{Action, Home, Page, Studio, Wish};
use crate::tape::Tape;

/// Milliseconds between two ticks.
pub const TICK_MS: usize = 62;
/// Songs of one's own there is room for.
pub const MOST: usize = 24;
/// Ticks without a key before saving: two seconds, or a minute while music
/// plays, because writing may make it stumble.
const PAUSE: u32 = 32;
const LONG_PAUSE: u32 = 960;
/// Remembers which song was open.
const OPEN: &str = "open";
/// One byte, 0 to 100.
const VOLUME: &str = "volume";

/// Where a recording of the song `song.NN` is kept.
fn reel_key(song: &str, mark: u32) -> String { format!("tape.{}.{mark:08x}", &song[5..]) }

/// It couldn't be done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused;

/// Something that keeps bytes under names.
pub trait Shelf {
    fn keys(&self) -> Result<Vec<String>, Refused>;
    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, Refused>;
    /// All of it or, if that fails, none.
    fn write(&mut self, key: &str, bytes: &[u8]) -> Result<(), Refused>;
    fn delete(&mut self, key: &str) -> Result<(), Refused>;
}

pub struct Desk<S: Shelf> {
    pub studio: Studio,
    shelf: S,
    /// Keys of the songs, in the order of the list.
    keys: Vec<String>,
    /// Keys of the recordings: `tape.NN.` with the song's number, then the recording's mark.
    reels: Vec<String>,
    /// The key of the open song, if it is one's own.
    open: Option<String>,
    /// Ticks since the last key.
    idle: u32,
    /// After a failure, wait this long before trying again.
    again: u32,
    /// The volume as it is stored.
    volume: u8,
    /// Deleted, but still there until the page is left.
    gone: Option<String>,
    /// The song that was open before.
    former: Option<Place>,
}

/// Where a song can be opened again.
enum Place {
    Given(u8),
    New,
    Own(String),
}

impl<S: Shelf> Desk<S> {
    pub fn new(shelf: S) -> Self {
        let mut d = Desk { studio: Studio::new(), shelf, keys: Vec::new(), reels: Vec::new(), open: None, idle: PAUSE, again: 0, volume: 0, gone: None, former: None };
        if let Ok(Some([v])) = d.shelf.read(VOLUME).as_ref().map(|b| b.as_deref()) {
            d.studio.set_volume(*v);
        }
        d.volume = d.studio.volume;
        d.list();
        // Carry on where it was left.
        if let Ok(Some(b)) = d.shelf.read(OPEN) {
            let key = String::from_utf8(b).unwrap_or_default();
            if let Some(i) = key.strip_prefix("given.").and_then(|n| n.parse::<usize>().ok()).filter(|i| *i < SONGS.len()) {
                d.studio.open(SONGS[i].song(), Home::Given(i as u8));
            } else if d.keys.contains(&key) {
                if let Err(t) = d.open_own(&key) {
                    d.studio.say = t.into();
                }
            }
        }
        d.studio.forget_former();
        // Nothing kept, nothing opened: somebody new.
        if d.shelf.keys().is_ok_and(|k| k.is_empty()) {
            d.studio.hello = Some(0);
        }
        d
    }

    /// Read the names of the songs.
    fn list(&mut self) {
        let Ok(mut keys) = self.shelf.keys() else {
            self.studio.say = "Can't read your songs now. They are left alone.".into();
            return;
        };
        self.reels = keys.iter().filter(|k| k.starts_with("tape.")).cloned().collect();
        keys.retain(|k| k.starts_with("song.") && self.gone.as_ref() != Some(k));
        keys.sort();
        let name = |k: &String| match self.shelf.read(k) {
            Ok(Some(b)) => match Song::name_in(&b) {
                Ok(n) => n,
                Err(Trouble::Newer) => Name::new("Needs newer Studio"),
                Err(Trouble::Damaged) => Name::new("Damaged song"),
            },
            _ => Name::new("Can't be read"),
        };
        self.studio.shelf = keys.iter().map(name).collect();
        self.studio.pick = self.studio.pick.min(SONGS.len() + keys.len());
        self.keys = keys;
    }

    /// The set of open bases changed: a song that is gone must not stay on the screen.
    pub fn reload(&mut self) {
        self.list();
        if self.open.as_ref().is_some_and(|k| !self.keys.contains(k)) {
            self.open = None;
            self.studio.open(SONGS[0].song(), Home::Given(0));
            self.studio.forget_former();
        }
    }

    /// Where the open song is.
    fn place(&self) -> Place {
        match (&self.open, self.studio.home) {
            (Some(k), _) => Place::Own(k.clone()),
            (None, Home::Given(i)) => Place::Given(i),
            _ => Place::New,
        }
    }

    fn read_own(&self, key: &str) -> Result<(Song, bool), &'static str> {
        let bytes = self.shelf.read(key).ok().flatten().ok_or("That song can't be read now. It is left alone.")?;
        match Song::from_bytes(&bytes) {
            Ok(mut song) => {
                // A recording that can't be read keeps its place: it may be back tomorrow.
                let mut lost = false;
                for i in 0..TAPES {
                    let mark = song.head.tapes[i];
                    if mark != 0 {
                        let b = self.shelf.read(&reel_key(key, mark)).ok().flatten();
                        song.tapes[i] = b.and_then(|b| Tape::from_bytes(&b)).filter(|t| t.mark() == mark).map(Arc::new);
                        lost |= song.tapes[i].is_none();
                    }
                }
                Ok((song, lost))
            }
            Err(Trouble::Newer) => Err("That song needs a newer Studio. It is left alone."),
            Err(Trouble::Damaged) => Err("That song is damaged. It is left as it is."),
        }
    }

    fn open_own(&mut self, key: &str) -> Result<(), &'static str> {
        let (song, lost) = self.read_own(key)?;
        self.studio.open(song, Home::Own);
        self.opened(key, lost);
        Ok(())
    }

    fn opened(&mut self, key: &str, lost: bool) {
        self.open = Some(key.into());
        if lost {
            self.studio.say = "A recording can't be read now. It stays where it is.".into();
        }
    }

    /// Undo and "do it again" can lead to the song that was open before.
    fn back_to_former(&mut self) {
        let Some(place) = self.former.take() else { return };
        let left = self.place();
        match &place {
            Place::Given(i) => {
                self.studio.reopen(SONGS[*i as usize].song(), Home::Given(*i));
                self.open = None;
                self.remember(&format!("given.{i}"));
            }
            Place::New => {
                self.studio.reopen(Song::blank("New song"), Home::New);
                self.open = None;
            }
            Place::Own(key) => match self.read_own(key) {
                Ok((song, lost)) => {
                    self.studio.reopen(song, Home::Own);
                    self.opened(key, lost);
                    self.remember(key);
                }
                Err(t) => {
                    self.studio.say = t.into();
                    self.former = Some(place);
                    return;
                }
            },
        }
        self.former = Some(left);
    }

    /// Now the deleted song really goes.
    fn finish_delete(&mut self) {
        self.studio.gone = false;
        let Some(key) = self.gone.take() else { return };
        if self.shelf.delete(&key).is_err() {
            self.list();
            self.studio.say = "Couldn't delete that song. It is still there.".into();
            return;
        }
        self.sweep(&key, &[]);
    }

    pub fn on_key(&mut self, key: Key) -> Action {
        self.idle = 0;
        let page = self.studio.page;
        let action = self.studio.on_key(key);
        if let Some(w) = self.studio.take_wish() {
            self.grant(w);
        }
        if self.studio.page != Page::Songs {
            self.finish_delete();
        } else if page != Page::Songs {
            // Whoever looks at the list wants to see the song there.
            if self.studio.changed() && self.again == 0 {
                self.save();
            }
            if page == Page::Song {
                self.studio.pick = match self.place() {
                    Place::Given(i) => i as usize,
                    Place::New => SONGS.len(),
                    Place::Own(k) => SONGS.len() + 1 + self.keys.iter().position(|key| *key == k).unwrap_or(0),
                };
            }
        }
        action
    }

    fn grant(&mut self, w: Wish) {
        if let Wish::Delete(i) = w {
            let Some(key) = self.keys.get(i).cloned() else { return };
            self.finish_delete();
            if self.open.as_ref() == Some(&key) {
                self.save();
                self.open = None;
                self.studio.open(SONGS[0].song(), Home::Given(0));
                self.studio.page = Page::Songs;
                self.remember("given.0");
                self.studio.forget_former();
            }
            if matches!(&self.former, Some(Place::Own(k)) if *k == key) {
                self.studio.forget_former();
            }
            self.gone = Some(key);
            self.studio.gone = true;
            self.list();
            self.studio.say = "Deleted. A comma brings it back.".into();
            return;
        }
        if w == Wish::Restore {
            self.studio.gone = false;
            self.gone = None;
            self.list();
            self.studio.say = "It is back.".into();
            return;
        }
        // Never open one song over the unsaved changes of another.
        if self.studio.changed() && !self.save() {
            return;
        }
        let left = self.place();
        match w {
            Wish::Former => return self.back_to_former(),
            Wish::Given(i) => {
                self.studio.open(SONGS[i].song(), Home::Given(i as u8));
                self.studio.say = SONGS[i].about.into();
                self.open = None;
                self.remember(&format!("given.{i}"));
            }
            Wish::New => {
                self.studio.open(Song::blank("New song"), Home::New);
                self.studio.say = "Empty, with eight sounds. Enter puts one on a step.".into();
                self.open = None;
            }
            Wish::Hello => {
                self.studio.open(Song::blank("First song"), Home::New);
                self.studio.say_hello();
                self.open = None;
            }
            Wish::Lesson => {
                self.studio.open(Studio::first_song(), Home::New);
                self.studio.start_lesson();
                self.open = None;
            }
            Wish::Open(i) => {
                let Some(key) = self.keys.get(i).cloned() else { return };
                match self.open_own(&key) {
                    Ok(()) => self.remember(&key),
                    Err(t) => {
                        self.studio.say = t.into();
                        return;
                    }
                }
            }
            Wish::Delete(_) | Wish::Restore => return,
        }
        self.former = Some(left);
    }

    /// A song came from elsewhere: open it, and keep it as one's own.
    pub fn receive(&mut self, song: Song) -> Result<(), String> {
        self.finish_delete();
        if self.keys.len() >= MOST {
            return Err("No room for it: 24 songs is the most. Delete one.".into());
        }
        if self.studio.changed() && !self.save() {
            return Err(self.studio.say.clone());
        }
        let left = self.place();
        self.studio.open(song, Home::New);
        self.studio.edits = 1;
        self.open = None;
        self.former = Some(left);
        if self.save() {
            self.studio.say = format!("Here is {}. It is in Songs now.", self.studio.song.head.name.as_str());
        }
        Ok(())
    }

    /// The same, from a text.
    pub fn receive_text(&mut self, text: &[u8]) -> Result<(), String> { self.receive(crate::away::from_text(&String::from_utf8_lossy(text))?) }

    /// Losing this is no great harm, so nobody needs to hear of it.
    fn remember(&mut self, key: &str) { self.shelf.write(OPEN, key.as_bytes()).ok(); }

    /// A song that came with it is saved as one's own, under a name of its own.
    fn own_name(&self) -> Name {
        let now = self.studio.song.head.name;
        let base = match self.studio.home {
            Home::Given(i) if now.as_str() == SONGS[i as usize].name => format!("My {}", now.as_str().to_lowercase()),
            _ => now.as_str().to_string(),
        };
        let mut name = Name::new(&base);
        let mut n = 2;
        while self.studio.shelf.contains(&name) {
            let tail = format!(" {n}");
            let room = crate::song::NAME - tail.len();
            name = Name::new(&format!("{}{tail}", base.chars().take(room).collect::<String>().trim_end()));
            n += 1;
        }
        name
    }

    /// Write the song down if it changed. False if that failed; the changes stay
    /// open then, and it says so.
    pub fn save(&mut self) -> bool {
        if self.volume != self.studio.volume {
            // Not worth a word if it fails.
            self.volume = self.studio.volume;
            self.shelf.write(VOLUME, &[self.volume]).ok();
        }
        if !self.studio.changed() {
            return true;
        }
        let fail = |d: &mut Self, t: &str| {
            d.studio.say = t.into();
            d.again = LONG_PAUSE / 2;
            false
        };
        let (key, fresh) = match &self.open {
            Some(k) => (k.clone(), false),
            None => {
                if self.keys.len() >= MOST {
                    return fail(self, "Not saved: 24 songs is the most. Delete one.");
                }
                // Only a place that is surely empty.
                let free = (0..100).map(|i| format!("song.{i:02}")).find(|k| {
                    // Recordings without a song may belong to one in a closed base.
                    let reels = reel_key(k, 0);
                    !self.keys.contains(k) && !self.reels.iter().any(|r| r[..8] == reels[..8]) && self.shelf.read(k) == Ok(None)
                });
                match free {
                    Some(k) => (k, true),
                    None => return fail(self, "Couldn't save. It will try again."),
                }
            }
        };
        if fresh {
            let name = self.own_name();
            self.studio.rename(name);
        }
        // First the new recordings, then the song that names them, then away with
        // those it no longer names: whatever goes wrong, nothing is missing.
        for t in self.studio.song.tapes.clone().iter().flatten() {
            let k = reel_key(&key, t.mark());
            if !self.reels.contains(&k) {
                if self.shelf.write(&k, &t.to_bytes()).is_err() {
                    return fail(self, "Couldn't save. It will try again.");
                }
                self.reels.push(k);
            }
        }
        if self.shelf.write(&key, &self.studio.song.to_bytes()).is_err() {
            return fail(self, "Couldn't save. It will try again.");
        }
        let named = self.studio.song.head.tapes;
        self.sweep(&key, &named);
        self.studio.saved();
        if fresh {
            self.studio.say = format!("Saved in Songs as {}.", self.studio.song.head.name.as_str());
            self.remember(&key);
        }
        self.open = Some(key);
        let say = core::mem::take(&mut self.studio.say);
        self.list();
        self.studio.say = say;
        true
    }

    /// The app is left: nothing stays undecided.
    pub fn close(&mut self) {
        self.finish_delete();
        self.save();
    }

    /// Delete the recordings of this song but for these. If that fails they only take room.
    fn sweep(&mut self, song: &str, keep: &[u32]) {
        let own = reel_key(song, 0);
        for k in self.reels.clone() {
            if k.starts_with(&own[..8]) && !keep.iter().any(|m| reel_key(song, *m) == k) && self.shelf.delete(&k).is_ok() {
                self.reels.retain(|r| *r != k);
            }
        }
    }

    /// One tick. `late` samples are worked out but not yet heard. True if there is something new to show.
    pub fn tick(&mut self, e: &mut Engine, late: usize) -> bool {
        self.idle = self.idle.saturating_add(1);
        self.again = self.again.saturating_sub(1);
        let moving = self.studio.sounding || self.studio.struck.is_some();
        let before = self.studio.glance();
        self.studio.conduct(e);
        self.studio.watch(e, late);
        // Drawing is most of the work while music plays.
        moving && (before.is_none() || before != self.studio.glance())
    }

    /// Save if it is time to. Apart from [`tick`](Self::tick), so that nobody holds
    /// the engine while the memory is slow. True if there is something new to show.
    pub fn save_if_due(&mut self) -> bool {
        if self.studio.develop() {
            self.idle = 0;
            return true;
        }
        let long = if self.studio.sounding { LONG_PAUSE } else { PAUSE };
        if self.unsaved() && self.idle >= long && self.again == 0 {
            self.save();
            return true;
        }
        false
    }

    /// Whether ticks are needed: something sounds or moves, or waits to be saved.
    pub fn busy(&self) -> bool { self.studio.sounding || self.studio.struck.is_some() || self.studio.door_wanted() || self.unsaved() }

    fn unsaved(&self) -> bool { self.studio.changed() || self.volume != self.studio.volume }
}
