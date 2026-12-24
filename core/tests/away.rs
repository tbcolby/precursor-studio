//! Taking a song away and bringing it back: packed, in letters, as square codes.
mod common;

use common::{wild, Dice};
use studio_core::pack::*;
use studio_core::qr;
use studio_core::song::Song;
use studio_core::songs::SONGS;

#[test]
fn what_is_packed_comes_out_again() {
    for s in &SONGS {
        let b = s.song().to_bytes();
        let p = pack(&b);
        println!("{}: {} bytes, {} packed", s.name, b.len(), p.len());
        assert!(p.len() * 10 < b.len() * 6);
        assert_eq!(unpack(&p).unwrap(), b);
    }
    for seed in 0..60 {
        let mut d = Dice(seed);
        // Songs, noise, one byte over and over, and nothing much.
        let b = match seed % 4 {
            0 => wild(&mut d).to_bytes(),
            1 => (0..d.up_to(3000)).map(|_| d.below(256) as u8).collect(),
            2 => vec![d.below(256) as u8; d.up_to(6000)],
            _ => vec![255; seed as usize / 4],
        };
        let p = pack(&b);
        assert_eq!(unpack(&p).unwrap(), b, "{seed}");
        assert!(p.len() <= b.len() + 2, "{seed}: {} from {}", p.len(), b.len());
        for most in [30, 100, 1352] {
            let mut t = to_text(&p, most);
            if t.len() > 99 {
                continue;
            }
            assert!(t.iter().all(|t| t.len() <= most && qr::code_with(t, 0).is_some()));
            t.reverse();
            assert_eq!(from_text(&t.join("\n")).unwrap(), p);
            assert_eq!(from_text(&format!("Look at this: \"{}\" and more", t.join("\" and\n \"").to_lowercase())).unwrap(), p);
        }
    }
}

/// Whatever is lost or changed is noticed, and nothing breaks.
#[test]
fn damage_is_noticed() {
    let song = SONGS[0].song();
    let p = pack(&song.to_bytes());
    let t = to_text(&p, 300);
    assert!(t.len() > 4);
    assert_eq!(from_text("nothing here"), Err(Wrong::None));
    assert_eq!(from_text(&[&t[..2], &t[4..]].concat().join(" ")), Err(Wrong::Missing(vec![3, 4], t.len())));
    let other = to_text(&pack(&SONGS[1].song().to_bytes()), 300);
    assert_eq!(from_text(&format!("{} {}", t[0], other[1])), Err(Wrong::Spoiled));
    let mut d = Dice(9);
    for _ in 0..3000 {
        let mut all = t.join("\n").into_bytes();
        for _ in 0..1 + d.up_to(3) {
            let i = d.up_to(all.len());
            match d.below(3) {
                0 => drop(all.remove(i)),
                1 => all[i] = b"09AZ/ \n:"[d.up_to(8)],
                _ => all.insert(i, b"09AZ/ \n:"[d.up_to(8)]),
            }
        }
        if let Ok(b) = from_text(&String::from_utf8(all).unwrap()) {
            // Only if it made no difference.
            assert_eq!(b, p);
        }
    }
    for _ in 0..300 {
        let b: Vec<u8> = (0..d.up_to(400)).map(|_| d.below(256) as u8).collect();
        if let Some(s) = unpack(&b) {
            assert!(Song::from_bytes(&s).is_err());
        }
    }
}

/// Dot for dot what somebody else's maker draws, in all sizes and with all masks.
#[test]
fn square_codes_are_right() {
    use qrcode::{types::Color, EcLevel, QrCode, Version};
    let mut d = Dice(4);
    let signs = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";
    for size in 1..=qr::LARGEST {
        // A sign in front that isn't a digit, so that the other one sees one kind of text.
        for n in [qr::room(size), qr::room(size) - 1] {
            let text: String = (0..n).map(|_| signs[10 + d.up_to(35)] as char).collect();
            let theirs = QrCode::with_version(&text, Version::Normal(size as i16), EcLevel::L).unwrap().to_colors();
            let same = (0..8).filter(|m| {
                let q = qr::code_with(&text, *m).unwrap();
                assert_eq!(q.wide, 17 + 4 * size);
                (0..q.wide * q.wide).all(|i| q.dark(i % q.wide, i / q.wide) == (theirs[i] == Color::Dark))
            });
            assert_eq!(same.count(), 1, "size {size}");
        }
    }
    assert_eq!(qr::room(qr::LARGEST), 1352);
    assert!(qr::code("lower case").is_none() && qr::code(&"A".repeat(1353)).is_none());
}

// ---- The sound file and the door ----

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use studio_core::away::{self, Goods, House, Line, News, Print};
use studio_core::engine::{Engine, From, Trick};
use studio_core::show::Act;

fn file(e: &mut Engine, song: &Song, take: bool) -> Vec<u8> {
    let mut p = Print::new(e, song, take);
    let (mut all, mut part) = (vec![], vec![]);
    let len = p.len();
    loop {
        p.next(e, &mut part);
        if part.is_empty() {
            break;
        }
        all.extend(&part);
    }
    assert_eq!(p.done(), 100);
    p.end(e);
    assert_eq!(all.len(), len);
    all
}

fn samples(file: &[u8]) -> Vec<i16> { file[44..].chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect() }

/// The file is the song, all of it and once, whatever the engine did before.
#[test]
fn the_sound_file_is_the_song() {
    for (i, s) in SONGS.iter().enumerate() {
        let song = s.song();
        let mut e = Engine::new(&SONGS[(i + 3) % SONGS.len()].song());
        // In the middle of something, with tricks and mutes.
        e.set_volume(37);
        e.mutes = 5;
        e.play(From::Row(1));
        e.trick(Trick::Throw);
        e.render(&mut vec![0; 30_000 + i * 7]);
        let f = file(&mut e, &song, false);
        assert_eq!(&f[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(f[4..8].try_into().unwrap()) as usize, f.len() - 8);
        assert_eq!(u32::from_le_bytes(f[40..44].try_into().unwrap()) as usize, f.len() - 44);
        let got = samples(&f);
        // What a loudspeaker would have had.
        let mut plain = Engine::new(&song);
        plain.play(From::Row(0));
        let mut want = vec![0; got.len() - away::TAIL];
        plain.render(&mut want);
        plain.stop();
        want.resize(got.len(), 0);
        let n = got.len();
        plain.render(&mut want[n - away::TAIL..]);
        for i in 0..8000 {
            want[n - 1 - i] = (want[n - 1 - i] as i32 * (i as i32 + 1) / 8000) as i16;
        }
        assert!(got == want, "{}", s.name);
        let exact = song.bars() as f64 * 240.0 / song.head.tempo as f64;
        assert!(((n - away::TAIL) as f64 / 8000.0 - exact).abs() < 0.02, "{}: {} for {exact}", s.name, n - away::TAIL);
        // It has rung out, and the engine is as it was left.
        assert!(got[n - 100..].iter().all(|v| v.abs() < 20), "{}", s.name);
        assert!(!e.playing() && e.mutes == 5);
        e.play(From::Row(0));
        let mut a = vec![0; 8000];
        e.render(&mut a);
        let mut other = Engine::new(&song);
        other.set_volume(37);
        other.mutes = 5;
        other.play(From::Row(0));
        let mut b = vec![0; 8000];
        other.render(&mut b);
        assert!(a == b, "{}", s.name);
    }
}

fn with_take() -> Song {
    let mut song = SONGS[4].song();
    let mut e = Engine::new(&song);
    e.play(From::Row(2));
    for i in 0..9 {
        e.render(&mut vec![0; 9_000 + i * 1111]);
        e.act([Act::Mutes(3 * i as u8), Act::Trick(i as u8 % 4), Act::Sweep(i as i8 * 9)][i % 3]);
    }
    e.render(&mut [0; 5000]);
    e.stop();
    song.show = Some(std::sync::Arc::new(e.keep().unwrap()));
    song
}

#[test]
fn the_take_goes_out_too() {
    let song = with_take();
    let mut e = Engine::new(&song);
    let got = samples(&file(&mut e, &song, true));
    let mut plain = Engine::new(&song);
    plain.perform();
    let mut want = vec![0; got.len()];
    // To its very end, and not a block longer.
    let n = got.len() - away::TAIL;
    plain.render(&mut want[..n]);
    assert!(plain.playing());
    plain.render(&mut want[n..]);
    assert!(!plain.playing());
    let same = got.len() - 8000;
    assert!(got[..same] == want[..same]);
    // As text it comes along if there is room for it.
    let t = away::to_text(&song);
    assert!(!t.no_take);
    let back = away::from_text(&t.pieces.join(" ")).unwrap();
    assert!(back == song);
}

struct Wire(TcpStream);

impl Line for Wire {
    fn read(&mut self, into: &mut [u8]) -> Option<usize> { self.0.read(into).ok() }
    fn write(&mut self, b: &[u8]) -> bool { self.0.write_all(b).is_ok() }
}

struct Home {
    e: Engine,
    lent: Vec<bool>,
    news: Vec<News>,
}

impl House for Home {
    fn lend(&mut self, on: bool) { self.lent.push(on); }
    fn with(&mut self, f: &mut dyn FnMut(&mut Engine)) { f(&mut self.e); }
    fn tell(&mut self, n: News) { self.news.push(n); }
}

/// Each of these comes in on a real connection to this computer, and what is answered.
fn call(goods: &Goods, home: &mut Home, ask: &[u8]) -> Vec<u8> {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = l.local_addr().unwrap();
    let ask = ask.to_vec();
    let caller = std::thread::spawn(move || {
        let mut s = TcpStream::connect(at).unwrap();
        // In small parts, as networks do.
        for part in ask.chunks(700) {
            s.write_all(part).ok();
        }
        s.shutdown(std::net::Shutdown::Write).ok();
        let mut got = vec![];
        s.read_to_end(&mut got).ok();
        got
    });
    let s = l.accept().unwrap().0;
    s.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
    goods.serve(&mut Wire(s), home);
    caller.join().unwrap()
}

fn parts(answer: &[u8]) -> (String, &[u8]) {
    let i = answer.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8(answer[..i].to_vec()).unwrap();
    let body = &answer[i + 4..];
    let n = head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).unwrap().parse::<usize>().unwrap();
    assert!(body.is_empty() || body.len() == n, "{head}");
    (head, body)
}

#[test]
fn the_door_gives_and_takes() {
    let mut song = with_take();
    song.head.name = studio_core::song::Name::new("<b>\"Low\" & I");
    let goods = Goods::new(song.clone(), "K7QM2XA".into());
    let mut home = Home { e: Engine::new(&song), lent: vec![], news: vec![] };
    let get = |home: &mut Home, path: &str| call(&goods, home, format!("GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes());

    // Without the word there is nothing, not even a hint.
    for path in ["/", "/song.wav", "/K7QM2X", "/K7QM2XB/song.wav", "/favicon.ico", "", "/../K7QM2XA"] {
        let a = get(&mut home, path);
        let (head, body) = parts(&a);
        assert!(head.starts_with("HTTP/1.1 404"), "{path}: {head}");
        assert!(!String::from_utf8_lossy(body).contains("Low"));
    }
    assert!(home.news.is_empty() && home.lent.is_empty());

    let a = get(&mut home, "/k7qm2xa");
    let page = String::from_utf8(parts(&a).1.to_vec()).unwrap();
    assert!(page.contains("&lt;b&gt;&quot;Low&quot; &amp; I") && !page.contains("<b>\"Low"));
    assert!(matches!(home.news[..], [News::Seen]));
    // Every link on it leads somewhere.
    let links: Vec<&str> = page.split("href=\"").skip(1).map(|l| l.split('"').next().unwrap()).collect();
    assert_eq!(links.len(), 3);
    for l in &links {
        assert!(parts(&get(&mut home, l)).0.starts_with("HTTP/1.1 200"), "{l}");
    }

    let a = get(&mut home, "/K7QM2XA/song.wav");
    let (head, body) = parts(&a);
    assert!(head.contains("filename=\"b--low----i.wav\"") && head.contains("audio/wav"), "{head}");
    assert!(body == file(&mut Engine::new(&song), &song, false));
    assert!(matches!(home.news.last(), Some(News::Fetched)));
    assert!(home.lent.chunks(2).all(|l| l == [true, false]));
    let sent: Vec<u8> = home.news.iter().rev().skip(1).map_while(|n| if let News::Sent(p) = n { Some(*p) } else { None }).collect();
    assert!(sent.len() > 90 && sent.windows(2).all(|w| w[0] > w[1]) && sent[0] == 100);

    // Only the head: nobody has to wait for the music.
    let a = call(&goods, &mut home, b"HEAD /K7QM2XA/song.wav HTTP/1.1\r\n\r\n");
    assert!(parts(&a).1.is_empty());

    // The text goes out and comes back.
    let a = get(&mut home, "/K7QM2XA/song.txt");
    let text = String::from_utf8(parts(&a).1.to_vec()).unwrap();
    let post = |home: &mut Home, body: &str| call(&goods, home, format!("POST /K7QM2XA HTTP/1.1\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes());
    home.news.clear();
    let a = post(&mut home, &format!("t={text}\r\n"));
    assert!(parts(&a).0.starts_with("HTTP/1.1 200"));
    let [News::Came(got)] = &home.news[..] else { panic!("{:?}", home.news.len()) };
    assert!(**got == song);

    // What is no song is refused, in words.
    home.news.clear();
    for (body, why) in [("t=hello", "no song"), (&text[..text.len() / 3], "missing"), ("", "no song")] {
        let a = post(&mut home, body);
        let (head, page) = parts(&a);
        assert!(head.starts_with("HTTP/1.1 400") && String::from_utf8_lossy(page).contains(why), "{body}");
    }
    assert!(home.news.is_empty());
    for (ask, status) in [
        ("POST /K7QM2XA HTTP/1.1\r\nContent-Length: 99999999\r\n\r\nx", "413"),
        ("POST /K7QM2XA HTTP/1.1\r\n\r\nx", "411"),
        ("DELETE /K7QM2XA HTTP/1.1\r\n\r\n", "405"),
        ("GET /K7QM2XA/other HTTP/1.1\r\n\r\n", "404"),
    ] {
        assert!(call(&goods, &mut home, ask.as_bytes()).starts_with(format!("HTTP/1.1 {status}").as_bytes()), "{ask}");
    }
    let long = format!("GET /{} HTTP/1.1", "a".repeat(20_000));
    call(&goods, &mut home, long.as_bytes());
    // Noise, and somebody who goes in the middle of a word.
    let mut d = Dice(5);
    for _ in 0..100 {
        let ask: Vec<u8> = (0..d.up_to(300)).map(|_| d.below(256) as u8).collect();
        call(&goods, &mut home, &ask);
    }
    assert!(call(&goods, &mut home, b"POST /K7QM2XA HTTP/1.1\r\nContent-Length: 50\r\n\r\nSTUDIO/1").is_empty());
    assert!(home.news.is_empty());
}

/// Somebody hangs up in the middle of the sound: the engine comes back.
#[test]
fn hanging_up_gives_the_engine_back() {
    struct Short(usize);
    impl Line for Short {
        fn read(&mut self, into: &mut [u8]) -> Option<usize> {
            let ask = b"GET /AAAAAAA/song.wav HTTP/1.1\r\n\r\n";
            into[..ask.len()].copy_from_slice(ask);
            Some(ask.len())
        }
        fn write(&mut self, _: &[u8]) -> bool {
            self.0 -= 1;
            self.0 > 0
        }
    }
    let song = SONGS[2].song();
    let mut home = Home { e: Engine::new(&song), lent: vec![], news: vec![] };
    home.e.mutes = 9;
    Goods::new(song, away::word([0; 7])).serve(&mut Short(20), &mut home);
    assert_eq!(home.lent, [true, false]);
    assert!(home.e.quiet() && home.e.mutes == 9);
    assert!(!home.news.iter().any(|n| matches!(n, News::Fetched)));
}

/// Recordings are too big for text, and it says so.
#[test]
fn recordings_stay_behind() {
    let mut song = SONGS[0].song();
    song.set_tape(1, Some(std::sync::Arc::new(studio_core::tapes::given(2))));
    let t = away::to_text(&song);
    assert!(t.no_tapes);
    let back = away::from_text(&t.pieces.join("\n")).unwrap();
    assert!(back.head.tapes == [0; 4] && back.tapes.iter().all(Option::is_none));
    song.set_tape(1, None);
    assert!(back == song);
}
