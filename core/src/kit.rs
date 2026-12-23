//! Sounds to begin with, and the ones the songs use.

use crate::song::{Machine::*, Patch, TRACKS};

const fn p(machine: crate::song::Machine, own: [u8; 4], filter: [u8; 4], envelope: [u8; 4], rest: [u8; 4]) -> Patch {
    let mut k = [0; 16];
    let mut i = 0;
    while i < 4 {
        k[i] = own[i];
        k[4 + i] = filter[i];
        k[8 + i] = envelope[i];
        k[12 + i] = rest[i];
        i += 1;
    }
    Patch::new(machine, k)
}

//                         own              cut peak sweep kind   att dec sus rel      wobble speed echo level
// A level of 100 is as loud as a wave can be, times two; 88 is a wave as it is.
pub const KICK: Patch = p(Drum, [42, 60, 30, 0], [100, 0, 50, 0], [0, 46, 0, 20], [50, 30, 0, 80]);
pub const DEEP: Patch = p(Drum, [38, 66, 36, 0], [100, 0, 50, 0], [0, 48, 0, 20], [50, 30, 0, 80]);
pub const SOFT_KICK: Patch = p(Drum, [36, 40, 26, 0], [80, 0, 50, 0], [0, 46, 0, 20], [50, 30, 0, 78]);
pub const SNARE: Patch = p(Drum, [61, 22, 26, 62], [100, 0, 50, 0], [0, 56, 0, 20], [50, 30, 8, 84]);
pub const BRUSH: Patch = p(Drum, [58, 10, 20, 86], [44, 0, 50, 100], [6, 54, 0, 20], [50, 30, 14, 80]);
pub const RIM: Patch = p(Drum, [84, 30, 8, 18], [38, 20, 50, 100], [0, 36, 0, 20], [50, 30, 20, 84]);
pub const TOM: Patch = p(Drum, [64, 22, 50, 4], [100, 0, 50, 0], [0, 62, 0, 20], [50, 30, 20, 76]);
pub const CLAP: Patch = p(Noise, [40, 0, 76, 22], [66, 34, 50, 50], [0, 58, 0, 20], [50, 30, 18, 82]);
pub const HAT: Patch = p(Noise, [70, 42, 0, 0], [80, 10, 50, 100], [0, 40, 0, 20], [50, 30, 0, 84]);
pub const SHAKER: Patch = p(Noise, [70, 0, 0, 0], [84, 20, 50, 100], [22, 40, 0, 20], [50, 30, 0, 84]);
pub const RIDE: Patch = p(Noise, [82, 80, 0, 0], [70, 0, 50, 100], [0, 72, 0, 20], [50, 30, 10, 76]);
pub const BLOCK: Patch = p(Fm, [38, 40, 90, 0], [30, 0, 50, 100], [0, 40, 0, 30], [50, 30, 26, 78]);

// Real drums: a skin, a stick, and wires below it.
pub const BIG_DRUM: Patch = p(Skin, [34, 12, 40, 0], [100, 0, 50, 0], [0, 48, 0, 20], [50, 30, 0, 84]);
pub const WIRES: Patch = p(Skin, [58, 46, 50, 44], [100, 0, 50, 0], [0, 48, 0, 20], [50, 30, 0, 80]);
pub const FLOOR_TOM: Patch = p(Skin, [46, 50, 34, 0], [100, 0, 50, 0], [0, 62, 0, 20], [50, 30, 0, 80]);
pub const CONGA: Patch = p(Skin, [66, 66, 46, 0], [100, 0, 50, 0], [0, 50, 0, 20], [50, 30, 0, 80]);
pub const BONGO: Patch = p(Skin, [82, 58, 70, 0], [100, 0, 50, 0], [0, 42, 0, 20], [50, 30, 0, 80]);
pub const KETTLE: Patch = p(Skin, [44, 88, 16, 0], [100, 0, 50, 0], [0, 80, 0, 20], [50, 30, 10, 82]);

pub const BASS: Patch = p(Wave, [38, 10, 62, 0], [52, 30, 66, 0], [2, 58, 40, 28], [50, 30, 0, 76]);
pub const ACID: Patch = p(Wave, [33, 0, 30, 0], [42, 72, 80, 0], [0, 52, 12, 24], [50, 30, 12, 88]);
pub const ROUND_BASS: Patch = p(Fm, [8, 48, 60, 0], [100, 0, 50, 0], [2, 72, 50, 30], [50, 30, 0, 74]);
pub const UPRIGHT: Patch = p(String, [56, 62, 24, 0], [78, 0, 50, 0], [0, 80, 90, 42], [50, 30, 0, 90]);
pub const PLUCK: Patch = p(String, [78, 74, 40, 0], [100, 0, 50, 0], [0, 80, 90, 60], [50, 30, 34, 88]);
pub const SOFT_LEAD: Patch = p(Wave, [17, 12, 0, 4], [78, 10, 54, 0], [26, 60, 72, 48], [58, 62, 40, 80]);
pub const REED: Patch = p(Wave, [62, 16, 0, 0], [66, 20, 58, 0], [18, 60, 70, 40], [58, 60, 34, 88]);
pub const BELL: Patch = p(Fm, [54, 46, 46, 0], [100, 0, 50, 0], [0, 76, 0, 66], [50, 30, 44, 76]);
pub const KEYS: Patch = p(Fm, [8, 36, 44, 6], [100, 0, 50, 0], [2, 76, 30, 50], [54, 54, 22, 80]);
pub const PAD: Patch = p(Wave, [33, 60, 0, 0], [54, 10, 56, 0], [56, 70, 76, 70], [44, 20, 36, 88]);
pub const ORGAN: Patch = p(Wave, [83, 14, 0, 0], [80, 0, 50, 0], [10, 50, 90, 36], [54, 60, 20, 82]);
pub const STAB: Patch = p(Wave, [33, 40, 0, 0], [58, 30, 74, 0], [0, 52, 0, 40], [50, 30, 46, 94]);
pub const CHOIR: Patch = p(Wave, [100, 50, 0, 6], [74, 0, 50, 0], [58, 70, 80, 68], [54, 52, 40, 88]);
pub const FLUTE: Patch = p(String, [30, 20, 0, 60], [70, 0, 50, 0], [40, 60, 90, 44], [50, 30, 44, 86]);

pub const CHAPEL: Patch = p(Organ, [75, 46, 0, 0], [100, 0, 50, 0], [18, 60, 100, 44], [50, 30, 0, 80]);
pub const SMOKE: Patch = p(Organ, [25, 50, 70, 74], [100, 0, 50, 0], [2, 60, 100, 20], [50, 30, 0, 82]);
pub const FULL_ORGAN: Patch = p(Organ, [100, 60, 0, 40], [100, 0, 50, 0], [4, 60, 100, 24], [50, 30, 10, 80]);
pub const SINGER: Patch = p(Sing, [50, 25, 44, 8], [100, 0, 50, 0], [20, 60, 90, 36], [60, 56, 14, 84]);
pub const CHILD: Patch = p(Sing, [100, 62, 12, 6], [100, 0, 50, 0], [14, 60, 90, 32], [58, 60, 14, 84]);
pub const GIANT: Patch = p(Sing, [25, 0, 92, 10], [100, 0, 50, 0], [26, 60, 100, 44], [54, 46, 10, 88]);
pub const WAH: Patch = p(Sing, [58, 0, 50, 0], [100, 0, 50, 0], [4, 56, 40, 24], [50, 30, 14, 86]);
pub const NYLON: Patch = p(Guitar, [52, 66, 60, 18], [100, 0, 50, 0], [0, 80, 100, 40], [50, 30, 0, 88]);
pub const STEEL: Patch = p(Guitar, [94, 84, 34, 34], [100, 0, 50, 0], [0, 80, 100, 50], [50, 30, 6, 88]);
pub const HARP: Patch = p(Guitar, [66, 92, 16, 100], [100, 0, 50, 0], [0, 80, 100, 74], [50, 30, 18, 88]);

/// A recording, as it is.
pub const fn tape(i: u8, slices: u8, way: u8) -> Patch { p(Tape(i), [0, 100, slices, way], [100, 0, 50, 0], [0, 60, 100, 30], [50, 30, 0, 84]) }

/// What a new song starts with.
pub const START: [Patch; TRACKS] = [KICK, SNARE, HAT, CLAP, BASS, SOFT_LEAD, PLUCK, KEYS];

/// Every ready-made sound and its name.
pub const ALL: [(&str, Patch); 42] = [
    ("Kick", KICK),
    ("Deep", DEEP),
    ("Soft kick", SOFT_KICK),
    ("Snare", SNARE),
    ("Brush", BRUSH),
    ("Rim", RIM),
    ("Tom", TOM),
    ("Clap", CLAP),
    ("Hat", HAT),
    ("Shaker", SHAKER),
    ("Ride", RIDE),
    ("Block", BLOCK),
    ("Big drum", BIG_DRUM),
    ("Wires", WIRES),
    ("Floor tom", FLOOR_TOM),
    ("Conga", CONGA),
    ("Bongo", BONGO),
    ("Kettle", KETTLE),
    ("Bass", BASS),
    ("Acid", ACID),
    ("Round bass", ROUND_BASS),
    ("Upright", UPRIGHT),
    ("Pluck", PLUCK),
    ("Soft lead", SOFT_LEAD),
    ("Reed", REED),
    ("Bell", BELL),
    ("Keys", KEYS),
    ("Pad", PAD),
    ("Organ", ORGAN),
    ("Stab", STAB),
    ("Choir", CHOIR),
    ("Flute", FLUTE),
    ("Chapel", CHAPEL),
    ("Smoke", SMOKE),
    ("Full organ", FULL_ORGAN),
    ("Singer", SINGER),
    ("Child", CHILD),
    ("Giant", GIANT),
    ("Wah", WAH),
    ("Nylon", NYLON),
    ("Steel", STEEL),
    ("Harp", HARP),
];
