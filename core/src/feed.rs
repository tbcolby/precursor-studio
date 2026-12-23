//! How far ahead of the loudspeaker to work. Little is waiting at first, so that
//! a key is heard at once; whenever it nearly ran out, a little more from then on.

/// The codec plays blocks of this many samples: 32 ms.
pub const FRAME: usize = 256;
/// Blocks to keep ready, at first and at most.
const SHORT: usize = 3;
const LONG: usize = 10;
/// Milliseconds without trouble before trying with one less, at first.
const CALM: u32 = 60_000;

/// What the sound check shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Blocks waiting now, the fewest there were, and how many are wanted.
    pub ready: u8,
    pub lowest: u8,
    pub wanted: u8,
    /// How often there were none left. The chip itself has 32 ms more, so not
    /// every one of these was heard.
    pub gaps: u32,
    /// Blocks given out, and the milliseconds that working them out and playing them took.
    pub blocks: u32,
    pub work: u32,
    pub time: u32,
    /// Blocks the loudspeaker took in that time.
    pub taken: u32,
}

impl Report {
    /// Hundredths of the time spent working out sound.
    pub fn busy(&self) -> u32 { (self.work as u64 * 100 / (self.blocks as u64 * FRAME as u64 / 8).max(1)) as u32 }

    /// Samples a second, if it ran long enough to tell.
    pub fn rate(&self) -> Option<u32> { (self.time >= 3000).then(|| (self.taken as u64 * FRAME as u64 * 1000 / self.time as u64) as u32) }
}

pub struct Feed {
    report: Report,
    wanted: usize,
    /// Milliseconds without trouble before trying with one less. Doubles each time that goes wrong.
    patience: u32,
    /// Milliseconds without trouble.
    calm: u32,
    /// Blocks waiting when it was last known.
    waiting: usize,
    now: u64,
    /// The first blocks of a start don't count: nothing was there before.
    started: bool,
    /// Nothing was measured yet.
    fresh: bool,
}

impl Default for Feed {
    fn default() -> Self { Feed { report: Report::default(), wanted: SHORT, patience: CALM, calm: 0, waiting: 0, now: 0, started: false, fresh: true } }
}

impl Feed {
    /// The loudspeaker begins at `now` ms, with nothing waiting.
    pub fn begin(&mut self, now: u64) { (self.started, self.calm, self.waiting, self.now) = (false, 0, 0, now); }

    /// At `now` ms `waiting` blocks are left. Should another be worked out?
    pub fn wants(&mut self, waiting: usize, now: u64) -> bool {
        self.pass(waiting, now);
        self.waiting = waiting;
        self.report.ready = waiting as u8;
        self.report.wanted = self.wanted as u8;
        let more = waiting < self.wanted;
        self.started |= !more;
        more
    }

    /// Time went by, and blocks were taken.
    fn pass(&mut self, waiting: usize, now: u64) {
        let time = now.saturating_sub(self.now) as u32;
        self.now = now;
        if self.started {
            self.report.taken += self.waiting.saturating_sub(waiting) as u32;
            self.report.time += time;
            self.calm += time;
            self.see(waiting);
        }
    }

    /// Fewer wait than a moment ago: is that few enough to learn from it?
    fn see(&mut self, waiting: usize) {
        if waiting < self.report.lowest as usize || core::mem::take(&mut self.fresh) {
            self.report.lowest = waiting as u8;
        }
        if waiting >= self.waiting {
            return;
        }
        if waiting == 0 {
            self.report.gaps += 1;
            self.wanted = (self.wanted + 2).min(LONG);
            // A bad second is one bad thing, not thirty.
            if self.calm > 2000 {
                self.patience = (self.patience * 2).min(CALM * 16);
            }
            self.calm = 0;
        } else if waiting == 1 && self.wanted < LONG {
            // Next time it might be too late.
            self.wanted += 1;
            self.calm = 0;
        } else if self.calm > self.patience && self.wanted > SHORT {
            (self.wanted, self.calm) = (self.wanted - 1, 0);
        }
    }

    /// The block asked for is ready at `now` ms and is handed over, on top of the
    /// `waiting` that are left by then.
    pub fn gives(&mut self, waiting: usize, now: u64) {
        self.report.work += now.saturating_sub(self.now) as u32;
        self.pass(waiting, now);
        self.waiting = waiting + 1;
        self.report.ready = self.waiting as u8;
        self.report.blocks += 1;
    }

    /// Samples between working one out and hearing it.
    pub fn late(&self) -> usize { (self.waiting + 1) * FRAME }

    pub fn report(&self) -> Report { self.report }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A codec that takes one block every 32 ms and calls when fewer than six wait,
    /// and a thread that needs `work(now)` ms for a block. Gives the times when the
    /// loudspeaker had nothing.
    fn run(minutes: u64, mut work: impl FnMut(u64) -> u64) -> (Feed, Vec<u64>) {
        let mut f = Feed::default();
        // Time in ms; blocks waiting; when the next is taken; when a call came.
        let (mut now, mut waiting, mut take) = (0u64, 0usize, 32u64);
        let mut gaps = vec![];
        let go = |to: u64, now: &mut u64, waiting: &mut usize, take: &mut u64, gaps: &mut Vec<u64>| {
            while *take <= to {
                if *waiting == 0 { gaps.push(*take) } else { *waiting -= 1 }
                *take += 32;
            }
            *now = to;
        };
        while now < minutes * 60_000 {
            // A call: fill until it wants no more, then sleep until the next block is taken.
            while f.wants(waiting, now) {
                let w = work(now);
                go(now + w, &mut now, &mut waiting, &mut take, &mut gaps);
                f.gives(waiting, now);
                waiting += 1;
            }
            go(take, &mut now, &mut waiting, &mut take, &mut gaps);
        }
        (f, gaps)
    }

    #[test]
    fn a_quiet_device_answers_at_once() {
        let (f, gaps) = run(5, |_| 4);
        assert_eq!((f.report().wanted, f.report().gaps, gaps.len()), (SHORT as u8, 0, 0));
        assert!(f.late() <= 1024, "{}", f.late());
        let rate = f.report().rate().unwrap();
        assert!((7990..=8010).contains(&rate), "{rate}");
        assert!((12..14).contains(&f.report().busy()), "{}", f.report().busy());
    }

    /// Something holds it up for 100 ms every two seconds: at most a few gaps, then none.
    #[test]
    fn it_learns() {
        let mut next = 0;
        let (f, gaps) = run(10, |now| if now > next { next = now + 2000; 100 } else { 4 });
        assert!(gaps.len() <= 3 && gaps.iter().all(|t| *t < 10_000), "{gaps:?} {:?}", f.report());
    }

    /// Once a bad second is over it comes back down.
    #[test]
    fn it_calms_down() {
        let (f, _) = run(30, |now| if (60_000..61_000).contains(&now) { 40 } else { 4 });
        assert!(f.report().wanted as usize <= SHORT + 2, "{:?}", f.report());
    }

    /// Whatever goes wrong, the page never says all is well while the loudspeaker had nothing.
    #[test]
    fn it_never_hides_a_gap() {
        let mut seed = 1u32;
        let mut dice = |n: u32| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 16) % n
        };
        for round in 0..60 {
            let (often, long) = (2 + dice(60), 20 + dice(200));
            let (f, gaps) = run(1, |_| if dice(often) == 0 { dice(long) as u64 } else { 3 + dice(28) as u64 });
            // The very start doesn't count.
            let heard = gaps.iter().filter(|t| **t > 500).count() as u32;
            assert!(f.report().gaps >= heard.min(1), "round {round}: {gaps:?} {:?}", f.report());
        }
    }
}
