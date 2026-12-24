//! Songs leave and arrive: as text, as square codes, and through a small web
//! page that this device shows to others on its network while the door is open.
//! Nothing here knows of sockets: whoever has one brings a [`Line`].

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::engine::{Engine, From};
use crate::pack::{self, Wrong};
use crate::qr;
use crate::song::{Song, Trouble, TAPES};

/// Where the web page is found.
pub const PORT: u16 = 7891;
/// Squares there may be before the take is left out.
const FEW: usize = 4;
/// Longest letter that is read. The largest song fits twice.
const LETTER: usize = 60_000;

/// A song as pieces of text, each of which fits into a square code.
#[derive(Clone, Debug, Default)]
pub struct Text {
    pub pieces: Vec<String>,
    /// What had to stay behind.
    pub no_tapes: bool,
    pub no_take: bool,
}

pub fn to_text(song: &Song) -> Text {
    let mut s = song.clone();
    let no_tapes = s.head.tapes.iter().any(|t| *t != 0);
    (0..TAPES).for_each(|i| s.set_tape(i, None));
    let most = qr::room(qr::LARGEST);
    let mut pieces = pack::to_text(&pack::pack(&s.to_bytes()), most);
    let no_take = s.show.is_some() && pieces.len() > FEW;
    if no_take {
        s.show = None;
        pieces = pack::to_text(&pack::pack(&s.to_bytes()), most);
    }
    Text { pieces, no_tapes, no_take }
}

/// The song in a text, or what is wrong with it, in words.
pub fn from_text(text: &str) -> Result<Song, String> {
    let bytes = pack::from_text(text).map_err(|w| match w {
        Wrong::None => "There is no song in that text.".to_string(),
        Wrong::Missing(which, n) => {
            let all: Vec<String> = which.iter().map(|i| i.to_string()).collect();
            format!("Square {} of {n} is missing.", all.join(", "))
        }
        Wrong::Spoiled => "That text was changed on its way.".to_string(),
    })?;
    let bytes = pack::unpack(&bytes).ok_or("That text was changed on its way.")?;
    let mut song = Song::from_bytes(&bytes).map_err(|t| match t {
        Trouble::Newer => "That song needs a newer Studio.",
        Trouble::Damaged => "That song is damaged.",
    })?;
    // Nobody can bring recordings this way.
    (0..TAPES).for_each(|i| song.set_tape(i, None));
    Ok(song)
}

// ---- The sound file ----

/// Samples for the last note to ring out: five seconds.
pub const TAIL: usize = 5 * 8000;
/// Over the last of these the sound fades to nothing: some echoes never end.
const FADE: usize = 8000;

/// A song on its way into a sound file. The engine is somebody else's: it is
/// used, and put back as it was.
pub struct Print {
    ear: (i32, u8),
    /// Samples of the music, then of the tail.
    left: usize,
    tail: usize,
    all: usize,
    head: Option<[u8; 44]>,
}

impl Print {
    pub fn new(e: &mut Engine, song: &Song, take: bool) -> Self {
        let ear = e.ear();
        e.clear();
        e.sync(song);
        e.mutes = 0;
        e.set_volume(100);
        let left = e.length_of(take);
        if take && song.show.is_some() { e.perform() } else { e.play(From::Row(0)) }
        let all = left + TAIL;
        let bytes = all as u32 * 2;
        let mut head = [0; 44];
        head[..4].copy_from_slice(b"RIFF");
        head[4..8].copy_from_slice(&(36 + bytes).to_le_bytes());
        head[8..24].copy_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        head[24..28].copy_from_slice(&8000u32.to_le_bytes());
        head[28..32].copy_from_slice(&16000u32.to_le_bytes());
        head[32..40].copy_from_slice(b"\x02\0\x10\0data");
        head[40..].copy_from_slice(&bytes.to_le_bytes());
        Print { ear, left, tail: TAIL, all, head: Some(head) }
    }

    /// Bytes of the whole file.
    pub fn len(&self) -> usize { 44 + self.all * 2 }

    pub fn is_empty(&self) -> bool { false }

    /// Out of 100.
    pub fn done(&self) -> u8 { ((self.all - self.left - self.tail) * 100 / self.all) as u8 }

    /// The next part of the file. Empty at its end.
    pub fn next(&mut self, e: &mut Engine, out: &mut Vec<u8>) {
        out.clear();
        if let Some(h) = self.head.take() {
            out.extend(h);
        }
        let mut sound = [0i16; 512];
        let left = if self.left > 0 { &mut self.left } else { &mut self.tail };
        let n = (*left).min(sound.len());
        *left -= n;
        e.render(&mut sound[..n]);
        if self.left == 0 {
            // The music's last samples come through here too, with all of the tail before them.
            let ahead = self.tail + n;
            for (i, v) in sound[..n].iter_mut().enumerate().filter(|_| self.tail < FADE) {
                *v = (*v as i32 * (ahead - i).min(FADE) as i32 / FADE as i32) as i16;
            }
        }
        out.extend(sound[..n].iter().flat_map(|v| v.to_le_bytes()));
        if n > 0 && self.left == 0 && self.tail == TAIL {
            e.stop();
        }
    }

    /// Give the engine back. Also when the file was not wanted to its end.
    pub fn end(self, e: &mut Engine) {
        e.clear();
        e.set_ear(self.ear);
    }
}

// ---- The door ----

/// What the thread at the door tells the app.
#[derive(Debug)]
pub enum News {
    /// Somebody looked at the page.
    Seen,
    /// The sound file is this far, out of 100.
    Sent(u8),
    /// All of it is gone out.
    Fetched,
    /// A song came in.
    Came(Box<Song>),
}

/// Somebody at the other end.
pub trait Line {
    /// How much was read. None if there is nothing more, or it took too long.
    fn read(&mut self, into: &mut [u8]) -> Option<usize>;
    /// False if nobody listens any more.
    fn write(&mut self, bytes: &[u8]) -> bool;
}

/// The app, seen from the door.
pub trait House {
    /// Lend out the engine, or take it back. Nobody else uses it meanwhile.
    fn lend(&mut self, on: bool);
    fn with(&mut self, f: &mut dyn FnMut(&mut Engine));
    fn tell(&mut self, n: News);
}

/// What the door has to give.
pub struct Goods {
    /// The word in the address. Whoever doesn't know it gets nothing.
    pub word: String,
    pub song: Song,
    text: Text,
}

/// Letters and digits that nobody mixes up, thirty-two of them.
const SOUND_LETTERS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Seven letters from chance: 34 thousand million words.
pub fn word(chance: [u8; 7]) -> String { chance.iter().map(|b| SOUND_LETTERS[*b as usize % 32] as char).collect() }

/// The address in capitals: a square code stays small that way.
pub fn address(ip: [u8; 4], word: &str) -> String { format!("HTTP://{}.{}.{}.{}:{PORT}/{word}", ip[0], ip[1], ip[2], ip[3]) }

struct Request {
    post: bool,
    /// Only what comes before the body is wanted.
    head: bool,
    path: String,
    body: Vec<u8>,
}

/// Err: what to answer with, if anything.
fn read(line: &mut dyn Line) -> Result<Request, &'static str> {
    let mut got = Vec::new();
    let mut buf = vec![0; 1024];
    let end = loop {
        let from = got.len().saturating_sub(3);
        let n = line.read(&mut buf).filter(|n| *n > 0).ok_or("")?;
        got.extend(&buf[..n]);
        if let Some(i) = got[from..].windows(4).position(|w| w == b"\r\n\r\n") {
            break from + i + 4;
        }
        if got.len() > 8000 {
            return Err("431 Too much");
        }
    };
    let head = String::from_utf8_lossy(&got[..end]).into_owned();
    let mut first = head.lines().next().unwrap_or("").split(' ');
    let (how, path) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
    let field = |name: &str| head.lines().skip(1).filter_map(|l| l.split_once(':')).find(|l| l.0.eq_ignore_ascii_case(name)).map(|l| l.1.trim());
    let mut body = got[end..].to_vec();
    if how == "POST" {
        let n: usize = field("content-length").and_then(|n| n.parse().ok()).ok_or("411 How long is it?")?;
        if n > LETTER {
            return Err("413 Too long for a song");
        }
        if field("expect").is_some() && body.is_empty() && !line.write(b"HTTP/1.1 100 Continue\r\n\r\n") {
            return Err("");
        }
        while body.len() < n {
            let m = line.read(&mut buf).filter(|n| *n > 0).ok_or("")?;
            body.extend(&buf[..m]);
        }
        body.truncate(n);
    } else if how != "GET" && how != "HEAD" {
        return Err("405 Not here");
    }
    Ok(Request { post: how == "POST", head: how == "HEAD", path: path.into(), body })
}

fn answer(line: &mut dyn Line, status: &str, kind: &str, file: Option<&str>, len: usize) -> bool {
    let file = file.map_or(String::new(), |f| format!("Content-Disposition: attachment; filename=\"{f}\"\r\n"));
    line.write(
        format!(
            "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {len}\r\n{file}Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n"
        )
        .as_bytes(),
    )
}

fn safe(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '<' => out += "&lt;",
            '>' => out += "&gt;",
            '&' => out += "&amp;",
            '"' => out += "&quot;",
            c => out.push(c),
        }
    }
    out
}

/// A name for a file, from the name of a song.
fn file_name(s: &str) -> String {
    let n: String = s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let n = n.trim_matches('-');
    if n.is_empty() { "song".into() } else { n.into() }
}

const STYLE: &str = "<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><title>Studio</title><style>body{font:18px/1.45 system-ui,sans-serif;max-width:32em;margin:2em auto;padding:0 1em;color:#111;background:#fff}a.b,button{display:block;box-sizing:border-box;width:100%;margin:.5em 0;padding:.8em 1em;border:0;border-radius:.6em;background:#111;color:#fff;font:inherit;text-align:left;text-decoration:none}textarea{width:100%;box-sizing:border-box;height:7em;font:14px monospace}h1{margin-bottom:0}small{color:#555}</style>";

impl Goods {
    pub fn new(song: Song, word: String) -> Self {
        let text = to_text(&song);
        Goods { word, song, text }
    }

    fn page(&self) -> String {
        let h = &self.song.head;
        let long = |s: u32| format!("{}:{:02}", s / 60, s % 60);
        let take = self.song.show.as_ref().map_or(String::new(), |s| {
            format!("<a class=b href=\"/{}/take.wav\">Your take from the stage, {}</a>", self.word, long(s.seconds(h.tempo)))
        });
        let mut left = String::new();
        if self.text.no_tapes {
            left += " Its recordings are only in the sound file.";
        }
        if self.text.no_take {
            left += " The take from the stage is only in the sound file.";
        }
        format!(
            "{STYLE}<h1>{}</h1><p>{}, {} beats a minute. From Studio on a Precursor.<p><a class=b href=\"/{w}/song.wav\">Sound file (.wav)</a>{take}<small>The Precursor plays it into the file while you wait.</small><a class=b href=\"/{w}/song.txt\">The song as text</a><small>Paste it into any Studio, here or on another Precursor.{left}</small><h2>Send a song to the Precursor</h2><form method=post action=\"/{w}\" enctype=\"text/plain\"><textarea name=t required placeholder=\"STUDIO/1/...\"></textarea><button>Send it</button></form><small>This page is gone when the door on the Precursor is shut.</small>",
            safe(h.name.as_str()),
            long(self.song.seconds()),
            h.tempo,
            w = self.word,
        )
    }

    /// One request, one answer.
    pub fn serve(&self, line: &mut dyn Line, house: &mut dyn House) {
        const HTML: &str = "text/html; charset=utf-8";
        let r = match read(line) {
            Ok(r) => r,
            Err("") => return,
            Err(e) => {
                answer(line, e, "text/plain", None, 0);
                return;
            }
        };
        let say = |line: &mut dyn Line, status: &str, kind: &str, file: Option<&str>, body: &str| {
            if answer(line, status, kind, file, body.len()) && !r.head {
                line.write(body.as_bytes());
            }
        };
        let path = r.path.trim_start_matches('/').split('?').next().unwrap_or("");
        let (word, what) = path.split_once('/').unwrap_or((path, ""));
        if !word.eq_ignore_ascii_case(&self.word) {
            return say(line, "404 Not found", "text/plain", None, "There is nothing here. Is the address right?\n");
        }
        let name = file_name(self.song.head.name.as_str());
        match (r.post, what) {
            (true, "") => {
                let back = format!("<p><a href=\"/{}\">Back</a>", self.word);
                match from_text(&String::from_utf8_lossy(&r.body)) {
                    Ok(song) => {
                        let page = format!("{STYLE}<h1>It is there</h1><p>{} is open on the Precursor now. That shut the door.", safe(song.head.name.as_str()));
                        say(line, "200 OK", HTML, None, &page);
                        house.tell(News::Came(Box::new(song)));
                    }
                    Err(e) => say(line, "400 Not a song", HTML, None, &format!("{STYLE}<h1>That didn't work</h1><p>{e}{back}")),
                }
            }
            (false, "") => {
                house.tell(News::Seen);
                say(line, "200 OK", HTML, None, &self.page());
            }
            (false, "song.txt") => say(line, "200 OK", "text/plain; charset=utf-8", Some(&format!("{name}.txt")), &(self.text.pieces.join("\n") + "\n")),
            (false, "song.wav") => self.sound(line, house, false, r.head, &format!("{name}.wav")),
            (false, "take.wav") if self.song.show.is_some() => self.sound(line, house, true, r.head, &format!("{name}-take.wav")),
            _ => say(line, "404 Not found", "text/plain", None, "There is nothing here.\n"),
        }
    }

    fn sound(&self, line: &mut dyn Line, house: &mut dyn House, take: bool, head: bool, file: &str) {
        house.lend(true);
        let mut print = None;
        house.with(&mut |e| print = Some(Print::new(e, &self.song, take)));
        if let Some(mut print) = print {
            let mut on = answer(line, "200 OK", "audio/wav", Some(file), print.len()) && !head;
            let mut out = Vec::with_capacity(1100);
            let mut told = None;
            while on {
                house.with(&mut |e| print.next(e, &mut out));
                if out.is_empty() {
                    house.tell(News::Fetched);
                    break;
                }
                on = line.write(&out);
                if told != Some(print.done()) {
                    told = Some(print.done());
                    house.tell(News::Sent(print.done()));
                }
            }
            let mut print = Some(print);
            house.with(&mut |e| {
                if let Some(p) = print.take() {
                    p.end(e);
                }
            });
        }
        house.lend(false);
    }
}
