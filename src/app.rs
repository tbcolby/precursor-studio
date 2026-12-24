//! Glue between keys, `studio-core`, the PDDB, the sound and the screen.

use precursor_appkit::keys::Key;
use precursor_appkit::pump::Pump;
use precursor_appkit::screen::Screen;
use precursor_appkit::store::Store;
use studio_core::away::News;
use studio_core::desk::{Desk, Refused, Shelf, TICK_MS};
use studio_core::engine::Engine;
use studio_core::picture::Picture;
use studio_core::studio::Action;

use crate::door::{Door, Network};
use crate::player::{Player, Sound};

/// PDDB dictionary: `song.00` and on, and `open`.
pub const DICT: &str = "studio.songs";
/// 8000 samples a second.
const TICK_SAMPLES: usize = 8 * TICK_MS;
/// Ticks without anybody taking samples before the music goes on in silence.
const PATIENCE: u32 = 4;

/// Songs in the PDDB.
struct Songs(Store);

impl Shelf for Songs {
    fn keys(&self) -> Result<Vec<String>, Refused> { self.0.keys().map_err(|e| {
            log::warn!("keys: {:?}", e);
            Refused
        }) }

    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, Refused> { self.0.read_bytes(key).map_err(|e| {
            log::warn!("read: {:?}", e);
            Refused
        }) }

    fn write(&mut self, key: &str, bytes: &[u8]) -> Result<(), Refused> {
        self.0.write_bytes(key, bytes).map_err(|e| {
            log::error!("write: {:?}", e);
            Refused
        })
    }

    fn delete(&mut self, key: &str) -> Result<(), Refused> { self.0.delete(key).map_err(|e| {
            log::error!("delete: {:?}", e);
            Refused
        }) }
}

pub struct App {
    screen: Screen,
    desk: Desk<Songs>,
    player: Player,
    sound: Option<Sound>,
    pump: Option<Pump>,
    /// Open while others on the network may fetch and bring songs.
    door: Option<Door>,
    network: Network,
    /// The next picture, and what is on the glass.
    next: Picture,
    shown: Picture,
    /// The time, for tapping a tempo.
    clock: Option<ticktimer_server::Ticktimer>,
    /// The player's count of feedings, and ticks since it last changed.
    fed: u32,
    unfed: u32,
}

impl App {
    pub fn new(screen: Screen, store: Store) -> Self {
        let size = screen.size();
        let (w, h) = (size.x as i32, size.y as i32);
        let desk = Desk::new(Songs(store));
        let player = Player::new(Engine::new(&desk.studio.song));
        let (next, shown) = (Picture::new(w, h), Picture::new(w, h));
        let mut app = Self { screen, desk, player, sound: None, pump: None, door: None, network: Default::default(), next, shown, clock: ticktimer_server::Ticktimer::new().ok(), fed: 0, unfed: 0 };
        app.invalidate();
        app.draw();
        app
    }

    pub fn screen(&self) -> &Screen { &self.screen }

    /// What a loudspeaker takes its samples from.
    pub fn player(&self) -> Player { self.player.clone() }

    pub fn attach(&mut self, pump: Pump, sound: Sound) { (self.pump, self.sound) = (Some(pump), Some(sound)); }

    /// The next samples, 8000 a second in one channel. Whoever has a loudspeaker
    /// calls this and the music follows; if nobody does, `tick` calls it and
    /// throws them away.
    pub fn render(&self, out: &mut [i16]) { self.player.render(out); }

    /// Whether [`tick`](Self::tick) is needed.
    pub fn playing(&self) -> bool { self.desk.busy() }

    pub fn on_key(&mut self, key: Key) -> Action {
        self.desk.studio.now = self.clock.as_ref().map_or(0, |c| c.elapsed_ms() as u32);
        let action = self.desk.on_key(key);
        self.follow();
        action
    }

    /// Give the engine its orders, look at it, and see that sound and ticks run if needed.
    fn follow(&mut self) {
        let late = self.player.late();
        self.see_to_the_door();
        // While a sound file is made the engine isn't ours.
        let quiet = self.player.lent() || {
            let e = &mut self.player.engine();
            self.desk.studio.conduct(e);
            self.desk.studio.watch(e, late);
            e.quiet()
        };
        self.desk.studio.silent = self.player.silent();
        // It comes with the codec; a page has neither.
        self.desk.studio.microphone = self.sound.is_some() && !self.player.silent();
        self.desk.studio.report = Some(self.player.report());
        if let (Some(s), false) = (&self.sound, quiet) {
            s.wake();
        }
        if let Some(p) = &self.pump {
            if self.playing() { p.run() } else { p.stop() }
        }
    }

    /// Open or shut the door as the screen says, and hear what goes on there.
    fn see_to_the_door(&mut self) {
        let wanted = self.desk.studio.door_wanted();
        if !wanted {
            self.door = None;
        } else if self.door.is_none() {
            // The engine's song may have to stop for a file: it gets its own copy.
            let opened = Door::open(&mut self.network, self.desk.studio.song.clone(), self.player.clone());
            let (door, at) = match opened {
                Ok((d, at)) => (Some(d), Ok(at)),
                Err(e) => (None, Err(e)),
            };
            self.door = door;
            self.desk.studio.door_is(at);
        }
        while let Some(n) = self.door.as_ref().and_then(Door::news) {
            match n {
                News::Came(song) => {
                    self.door = None;
                    self.desk.studio.shut_door();
                    if let Err(e) = self.give(*song) {
                        self.desk.studio.say = e;
                    }
                }
                n => self.desk.studio.door_news(&n),
            }
        }
    }

    /// A song from somewhere else, `studio_core::away::from_text` for one that is
    /// text. Err: why it can't be kept.
    pub fn give(&mut self, song: studio_core::song::Song) -> Result<(), String> {
        let r = self.desk.receive(song);
        self.follow();
        r
    }

    /// Every [`TICK_MS`] while [`playing`](Self::playing). True if there is something new to draw.
    pub fn tick(&mut self) -> bool {
        let fed = self.player.fed();
        let quiet = self.player.quiet();
        // Only count while there is something to take.
        self.unfed = if fed == self.fed && !quiet { self.unfed + 1 } else { 0 };
        self.fed = fed;
        if self.unfed >= PATIENCE || (self.player.silent() && !quiet) {
            let mut thrown_away = [0; TICK_SAMPLES];
            self.render(&mut thrown_away);
            self.fed = self.player.fed();
        }
        let late = self.player.late();
        let moved = if self.player.lent() { true } else { self.desk.tick(&mut self.player.engine(), late) };
        // The engine is free again: the sound goes on while the flash is written.
        let said = self.desk.save_if_due();
        self.follow();
        moved || said || self.door.is_some()
    }

    /// The app is left: let the sound ring out, and save.
    pub fn on_background(&mut self) {
        self.desk.studio.shut_door();
        self.door = None;
        self.desk.studio.end_check();
        self.desk.studio.end_tools();
        self.desk.studio.forget_making();
        self.desk.studio.conduct(&mut self.player.engine());
        self.player.engine().stop();
        self.desk.close();
        if let Some(s) = &self.sound {
            s.rest();
        }
    }

    pub fn on_foreground(&mut self) {
        self.screen.refresh_size();
        let size = self.screen.size();
        if (size.x as i32, size.y as i32) != self.next.size() {
            self.next = Picture::new(size.x as i32, size.y as i32);
            self.shown = self.next.clone();
        }
        self.invalidate();
        self.follow();
        self.draw();
    }

    /// The set of open bases changed.
    pub fn reload(&mut self) {
        self.desk.reload();
        self.follow();
    }

    /// Something else may be on the glass: paint everything next time.
    pub fn invalidate(&mut self) {
        self.next.clear();
        studio_core::screens::draw(&self.desk.studio, &mut self.next);
        self.shown.spoil(&self.next);
    }

    pub fn draw(&mut self) {
        studio_core::screens::draw(&self.desk.studio, &mut self.next);
        // Only what changed; first what gets lighter, then what gets darker.
        let mut boxes = [Vec::new(), Vec::new()];
        self.next.changes(&mut self.shown, |a, dark| {
            boxes[dark as usize].push((gam::Point::new(a.x0 as isize, a.y0 as isize), gam::Point::new(a.x1 as isize - 1, a.y1 as isize - 1)));
        });
        let [light, dark] = boxes;
        if light.is_empty() && dark.is_empty() {
            return;
        }
        self.screen.fill_rects(light, gam::PixelColor::Light);
        self.screen.fill_rects(dark, gam::PixelColor::Dark);
        self.screen.flush();
    }
}
