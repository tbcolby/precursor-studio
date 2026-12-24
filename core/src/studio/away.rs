//! The page where a song leaves, and others arrive.

use super::*;
use crate::away::{self, News, Text};
use crate::qr::{self, Qr};

/// The door for other machines on the network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Door {
    Shut,
    /// Asked for: the app opens it if it can.
    Wanted,
    /// The address, and what goes on there.
    Open { address: String, code: Qr, done: String, part: Option<u8> },
}

pub struct Away {
    pub text: Text,
    pub at: usize,
    pub code: Option<Qr>,
    pub door: Door,
}

impl Away {
    fn show(&mut self, at: usize) {
        self.at = at;
        self.code = self.text.pieces.get(at).and_then(|t| qr::code(t));
    }
}

impl Studio {
    pub(super) fn take_away(&mut self) {
        // The past needs no more room now than before; the codes come and go.
        let mut a = Away { text: away::to_text(&self.song), at: 0, code: None, door: Door::Shut };
        a.show(0);
        self.away = Some(alloc::boxed::Box::new(a));
        self.page = Page::Away;
    }

    pub(super) fn away_key(&mut self, key: Key) {
        let Some(a) = &mut self.away else { return };
        let n = a.text.pieces.len();
        match key {
            Key::Left | Key::Up => a.show(round(a.at, -1, n)),
            Key::Right | Key::Down => a.show(round(a.at, 1, n)),
            Key::Enter => {
                a.door = Door::Wanted;
                self.orders.push(Order::Stop);
            }
            Key::Backspace => self.page = Page::Song,
            _ => {}
        }
    }

    /// Whether the door should stand open.
    pub fn door_wanted(&self) -> bool { self.away.as_ref().is_some_and(|a| a.door != Door::Shut) }

    /// The app opened the door at this address, or says why it couldn't.
    pub fn door_is(&mut self, at: Result<String, String>) {
        let Some(a) = &mut self.away else { return };
        a.door = Door::Shut;
        match at {
            Ok(address) => {
                if let Some(code) = qr::code(&address) {
                    a.door = Door::Open { address, code, done: "Nobody has come yet.".into(), part: None };
                }
            }
            Err(e) => self.say = e,
        }
    }

    pub fn shut_door(&mut self) {
        if let Some(a) = self.away.as_mut().filter(|a| a.door != Door::Shut) {
            a.door = Door::Shut;
            self.say = "The door is shut.".into();
        }
    }

    /// Something happened at the door. Songs that came in are the desk's business.
    pub fn door_news(&mut self, n: &News) {
        let Some(Door::Open { done, part, .. }) = self.away.as_mut().map(|a| &mut a.door) else { return };
        (*done, *part) = match n {
            News::Seen => ("Somebody has the page open.".into(), None),
            News::Sent(n) => ("Playing it into the file:".into(), Some(*n)),
            News::Fetched => ("The sound file has gone out.".into(), None),
            News::Came(_) => return,
        };
    }
}
