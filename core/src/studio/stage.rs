//! Playing the song live. The engine writes down what is done, always; the person
//! only says whether to keep it.

use super::*;

impl Studio {
    /// Where the scenes begin: the sections, or every part if they have no names.
    pub fn scenes(&self) -> impl DoubleEndedIterator<Item = usize> + '_ {
        let h = &self.song.head;
        (0..h.row_count as usize).filter(|i| h.scene(*i).0 == *i)
    }

    pub fn scene_name(&self, row: usize) -> String {
        let name = self.song.head.section_name(row);
        if name.is_empty() || self.song.head.scene(row) != self.song.head.section(row) { format!("Part {}", row + 1) } else { name }
    }

    /// The scene that plays, or that Space begins with.
    pub fn scene_now(&self) -> usize {
        let row = if self.look.playing && self.look.song { self.look.row } else { self.start } as usize;
        self.song.head.scene(row.min(self.song.head.row_count as usize - 1)).0
    }

    /// The one after it, as things stand.
    pub fn scene_next(&self) -> usize {
        let now = self.scene_now();
        match self.going {
            Some(r) => r as usize,
            None if self.staying => now,
            None => self.scenes().find(|r| *r > now).unwrap_or(0),
        }
    }

    pub(super) fn stage_key(&mut self, key: Key) {
        match key {
            Key::Up | Key::Down => {
                self.sweep = (self.sweep + if key == Key::Up { 10 } else { -10 }).clamp(-100, 100);
                self.orders.push(Order::Sweep(self.sweep));
            }
            Key::Enter => {
                self.sweep = 0;
                self.orders.push(Order::Sweep(0));
            }
            Key::Left | Key::Right => {
                let from = self.going.map_or_else(|| self.scene_now(), |r| r as usize);
                let next = if key == Key::Right {
                    self.scenes().find(|r| *r > from).unwrap_or(0)
                } else {
                    let last = self.scenes().next_back().unwrap_or(0);
                    self.scenes().rev().find(|r| *r < from).unwrap_or(last)
                } as u8;
                if self.look.playing {
                    self.going = Some(next);
                    self.orders.push(Order::Act(Act::Go(next)));
                } else {
                    self.start = next;
                }
            }
            Key::Char('v') if self.look.playing => {
                self.staying ^= true;
                self.orders.push(Order::Act(Act::Stay(self.staying)));
            }
            Key::Char('v') => self.say = "Play first. Then v stays in a scene.".into(),
            Key::Char('b') => self.trick(Trick::Drop),
            Key::Char('n') => self.trick(Trick::Stutter),
            Key::Char('m') => self.trick(Trick::Throw),
            Key::Char('z') => self.trick(Trick::Fill),
            Key::Char('x') if self.song.show.is_some() => {
                self.orders.push(Order::Perform);
                self.look.playing = true;
            }
            Key::Char('x') => self.say = "No take yet. Play, do things, stop, then c.".into(),
            Key::Char('c') if self.look.playing => self.say = "Stop first. Then c keeps what you did.".into(),
            Key::Char('c') if self.fresh.is_some() => self.orders.push(Order::Keep),
            Key::Char('c') => self.say = "Nothing new to keep. Play, and do something.".into(),
            Key::Backspace if self.song.show.is_some() && !self.performing => {
                self.song.show = None;
                self.say = "Take thrown away. Comma brings it back.".into();
                self.commit(None);
            }
            _ => {}
        }
    }

    fn trick(&mut self, t: Trick) {
        if self.look.playing {
            self.orders.push(Order::Act(Act::Trick(t as u8)));
        } else {
            self.say = "Space plays the song. Then these do something.".into();
        }
    }

    pub(super) fn perform(&mut self, e: &mut Engine) {
        if self.were_mutes.is_none() {
            self.were_mutes = Some(self.mutes);
        }
        e.perform();
    }

    pub(super) fn keep_take(&mut self, e: &mut Engine) {
        if let Some(show) = e.keep() {
            self.song.show = Some(Arc::new(show));
            self.say = "Kept with the song. x plays it.".into();
            self.commit(None);
        }
    }

    /// What the engine is doing on stage. A take plays with its own silent tracks.
    pub(super) fn watch_stage(&mut self, e: &Engine) {
        self.performing = e.performing();
        (self.going, self.staying, self.fresh) = (e.going(), e.staying(), e.taken());
        if self.performing {
            (self.mutes, self.were, self.only) = (e.mutes, e.mutes, None);
            self.sweep = e.sweeping();
        } else if let Some(m) = self.were_mutes.take() {
            // Over: as it was before. Taken over by hand: as it is.
            if !e.playing() {
                (self.mutes, self.were) = (m, m);
                self.orders.push(Order::Act(Act::Mutes(m)));
            }
        }
        if !e.playing() {
            self.sweep = 0;
        }
    }
}
