//! Is it in tune, does it click, does it whistle?
mod common;
use common::*;
use studio_core::kit;
use studio_core::song::*;
use studio_core::voice::Note;

fn plain(machine: Machine, own: [u8; 4]) -> Patch {
    let mut k = [0; 16];
    k[..4].copy_from_slice(&own);
    (k[4], k[6], k[10], k[11], k[12], k[15]) = (100, 50, 100, 30, 50, 100);
    (k[8], k[9]) = (5, 90);
    Patch::new(machine, k)
}

const FIRST: u8 = 33; // A1, 55 Hz
const LAST: u8 = 93; // A6, 1760 Hz: five octaves

fn cents_off(lab: &Lab, p: &Patch, n: u8) -> f64 {
    let x = lab.play(p, note(n, 3000), 12000);
    1200.0 * (measure(&x[2400..12000], hz(n as f64)) / hz(n as f64)).log2()
}

/// Within three cents over five octaves, every note, every machine that plays notes.
#[test]
fn in_tune() {
    let lab = Lab::new();
    let sounds = [
        ("sine", plain(Machine::Wave, [0, 0, 0, 0])),
        ("saw", plain(Machine::Wave, [33, 0, 0, 0])),
        ("bell", plain(Machine::Fm, [54, 40, 0, 30])),
        ("bright string", plain(Machine::String, [100, 90, 20, 0])),
        ("dull string", plain(Machine::String, [20, 90, 20, 0])),
        ("organ", plain(Machine::Organ, [75, 50, 0, 0])),
        ("voice", plain(Machine::Sing, [50, 50, 50, 0])),
        ("guitar", plain(Machine::Guitar, [60, 90, 50, 0])),
    ];
    for (name, p) in sounds {
        let worst = (FIRST..=LAST).map(|n| (cents_off(&lab, &p, n), n)).max_by(|a, b| a.0.abs().total_cmp(&b.0.abs())).unwrap();
        println!("{name}: worst {:+.2} cents at note {}", worst.0, worst.1);
        assert!(worst.0.abs() < 3.0, "{name}: {worst:?}");
    }
}

/// Nothing but the note's own overtones: what folds back at 4 kHz whistles.
#[test]
fn no_whistles() {
    let lab = Lab::new();
    let mut list = vec![];
    for shape in [0, 17, 33, 50, 67, 83, 100, 25, 58] {
        list.push((format!("wave {shape}"), plain(Machine::Wave, [shape, 0, 0, 0]), 1.0));
    }
    // Ratios 1, 2 and 7: side tones are whole overtones of the note. For 1/2 they are halves.
    for (r, part) in [(8, 1.0), (24, 1.0), (54, 1.0), (77, 1.0), (0, 0.5)] {
        for deep in [30, 60, 100] {
            for rough in [0, 50, 100] {
                list.push((format!("bell {} {deep} {rough}", studio_core::voice::ratio(r).1), plain(Machine::Fm, [r, deep, 0, rough]), part));
            }
        }
    }
    for pipes in [0, 25, 60, 100] {
        list.push((format!("organ {pipes}"), plain(Machine::Organ, [pipes, 100, 0, 0]), 0.5));
    }
    for vowel in [0, 50, 100] {
        list.push((format!("voice {vowel}"), plain(Machine::Sing, [vowel, vowel, 0, 0]), 1.0));
    }
    let mut bad = vec![];
    for (name, p, part) in &list {
        let mut worst = (-200.0, 0);
        for n in (FIRST..=LAST).step_by(3) {
            let x = lab.play(p, note(n, 3000), 4096 + 8192);
            let s = spectrum(&x[4096..].iter().map(|v| *v as f64).collect::<Vec<_>>());
            let f0 = hz(n as f64) * part;
            let (mut own, mut other) = (0.0, 0.0);
            for (i, v) in s.iter().enumerate().skip(12) {
                let k = i as f64 * 8000.0 / 8192.0 / f0;
                // Within six bins of an overtone.
                if (k - k.round()).abs() * f0 < 6.0 { own += v } else { other += v }
            }
            let d = db(other / own);
            if d > worst.0 {
                worst = (d, n);
            }
        }
        println!("{name}: {:.0} dB at note {}", worst.0, worst.1);
        if worst.0 > -45.0 {
            bad.push(format!("{name} {worst:?}"));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

fn jump(x: &[i32]) -> i32 { x.windows(2).map(|w| (w[1] - w[0]).abs()).max().unwrap_or(0) }

/// Starting, starting again in the middle, and letting go: never a bigger jump
/// from one sample to the next than these notes have while they go on, give
/// or take a thirtieth of full loudness.
#[test]
fn no_clicks() {
    let lab = Lab::new();
    for (name, p) in [("sine", plain(Machine::Wave, [0, 0, 0, 0])), ("triangle", plain(Machine::Wave, [17, 0, 0, 0])), ("bell", plain(Machine::Fm, [8, 20, 0, 0]))] {
        for n in [33, 40, 45, 52, 57, 64] {
            for quick in [0, 100] {
                let mut p = p;
                p.knobs[8] = 0;
                p.knobs[11] = quick / 2;
                let mut v = studio_core::voice::Voice::new(1);
                v.start(&note(n, 100_000), &p, 1);
                let start = lab.go_on(&mut v, &p, 1600);
                let steady = lab.go_on(&mut v, &p, 1600);
                let mut worst = jump(&start);
                for wait in 0..40 {
                    // Cut off at all sorts of places in the wave.
                    let mut last = *lab.go_on(&mut v, &p, 160 + wait * 16).last().unwrap();
                    v.start(&note(n + (wait % 5) as u8, 100_000), &p, 1);
                    let again = lab.go_on(&mut v, &p, 800);
                    worst = worst.max((again[0] - last).abs()).max(jump(&again));
                    last = *again.last().unwrap();
                    v.release();
                    let end = lab.go_on(&mut v, &p, 8000);
                    worst = worst.max((end[0] - last).abs()).max(jump(&end));
                    assert!(!v.on() || quick > 0, "still on");
                    v.start(&note(n, 100_000), &p, 1);
                }
                // Notes up to four higher were played too, and they move faster.
                let own = (0..5).map(|up| jump(&lab.play(&p, note(n + up, 100_000), 3200)[1600..])).max().unwrap().max(jump(&steady));
                assert!(worst <= own + 1000, "{name} note {n} release {quick}: {worst} against {own}");
            }
        }
    }
}

/// Every sound in the kit is about as loud as it should be: none lost, none shouting.
#[test]
fn kit_levels() {
    let lab = Lab::new();
    for (name, p, n) in [
        ("kick", kit::KICK, 60), ("deep", kit::DEEP, 60), ("soft kick", kit::SOFT_KICK, 60), ("snare", kit::SNARE, 60), ("brush", kit::BRUSH, 60),
        ("rim", kit::RIM, 60), ("tom", kit::TOM, 60), ("clap", kit::CLAP, 60), ("hat", kit::HAT, 60), ("shaker", kit::SHAKER, 60),
        ("ride", kit::RIDE, 60), ("block", kit::BLOCK, 72), ("bass", kit::BASS, 36), ("acid", kit::ACID, 36), ("round bass", kit::ROUND_BASS, 36),
        ("upright", kit::UPRIGHT, 36), ("pluck", kit::PLUCK, 64), ("soft lead", kit::SOFT_LEAD, 72), ("reed", kit::REED, 72), ("bell", kit::BELL, 72),
        ("keys", kit::KEYS, 60), ("pad", kit::PAD, 60), ("organ", kit::ORGAN, 60), ("stab", kit::STAB, 60), ("choir", kit::CHOIR, 60), ("flute", kit::FLUTE, 72),
        ("big drum", kit::BIG_DRUM, 60), ("wires", kit::WIRES, 60), ("floor tom", kit::FLOOR_TOM, 60), ("conga", kit::CONGA, 60), ("bongo", kit::BONGO, 60),
        ("kettle", kit::KETTLE, 60), ("chapel", kit::CHAPEL, 60), ("smoke", kit::SMOKE, 60), ("full organ", kit::FULL_ORGAN, 60), ("singer", kit::SINGER, 67),
        ("child", kit::CHILD, 72), ("giant", kit::GIANT, 40), ("wah", kit::WAH, 60), ("nylon", kit::NYLON, 60), ("steel", kit::STEEL, 60), ("harp", kit::HARP, 60),
    ] {
        let x = lab.play(&p, note(n, 500), 4000);
        let peak = x.iter().map(|v| v.abs()).max().unwrap();
        let loud = x.chunks(400).map(|c| (c.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / 400.0).sqrt()).fold(0.0, f64::max);
        println!("{name:10} peak {peak:6}  loudest 50 ms {:6.1} dB", 20.0 * (loud / 32768.0).log10());
        assert!((2400..30000).contains(&peak), "{name}: {peak}");
    }
}

/// How strong a stretch of sound is between two frequencies.
fn between(x: &[i32], low: f64, high: f64) -> f64 {
    let s = spectrum(&x.iter().map(|v| *v as f64).collect::<Vec<_>>());
    let bin = |hz: f64| (hz * x.len() as f64 / 8000.0) as usize;
    db(s[bin(low)..bin(high)].iter().sum::<f64>())
}

/// Each vowel has its humps where a mouth has them, whatever the note is.
#[test]
fn vowels_are_vowels() {
    let lab = Lab::new();
    // The two lowest humps of each vowel, from tables of measured voices.
    let humps = [(325.0, 700.0), (450.0, 800.0), (700.0, 1100.0), (430.0, 1750.0), (290.0, 2000.0)];
    for (i, (one, two)) in humps.into_iter().enumerate() {
        let knob = i as u8 * 25;
        let p = plain(Machine::Sing, [knob, knob, 50, 100]);
        for n in [45, 52] {
            let x = lab.play(&p, note(n, 4000), 4000 + 16384);
            let near = |f: f64| between(&x[4000..], f * 0.87, f * 1.15) - db(f * 0.28);
            let (a, b) = (near(one), near(two));
            // The valley above the second one, or between them if they are apart.
            let valley = if two / one > 3.0 { near((one * two).sqrt()) } else { near(two * 1.5) };
            println!("{} at {n}: {a:.0} {b:.0}, valley {valley:.0}", studio_core::voice::VOWEL_NAMES[i]);
            assert!(a > valley + 6.0 && b > valley + 3.0);
        }
    }
    // "Before" is heard at the start and gone after a third of a second.
    let (oo, ee) = (plain(Machine::Sing, [0, 0, 50, 0]), plain(Machine::Sing, [100, 100, 50, 0]));
    let weee = plain(Machine::Sing, [100, 0, 50, 0]);
    let bright = |x: &[i32]| between(x, 1700.0, 2400.0) - between(x, 200.0, 800.0);
    let play = |p: &Patch| lab.play(p, note(45, 4000), 8000);
    let (oo, ee, weee) = (play(&oo), play(&ee), play(&weee));
    assert!(bright(&weee[64..576]) < bright(&ee[64..576]) - 6.0);
    assert!((bright(&weee[3000..3000 + 4096]) - bright(&ee[3000..3000 + 4096])).abs() < 1.0);
    assert!(bright(&oo[3000..3000 + 4096]) < bright(&ee[3000..3000 + 4096]) - 10.0);
}

/// A skin rings with its own tones, the lowest longest; wires hiss over it; the
/// place that is hit decides which tones there are.
#[test]
fn skins_are_skins() {
    let lab = Lab::new();
    let play = |k: [u8; 4]| {
        let mut p = kit::FLOOR_TOM;
        p.knobs[..4].copy_from_slice(&k);
        lab.play(&p, note(60, 100), 8192)
    };
    let base = hz(24.0 + 46.0 * 0.48);
    let (middle, edge, wires) = (play([46, 0, 20, 0]), play([46, 100, 20, 0]), play([46, 0, 20, 80]));
    let tone = |x: &[i32], ratio: f64| between(x, base * ratio * 0.94, base * ratio * 1.06);
    assert!(tone(&edge[..4096], 1.593) > tone(&middle[..4096], 1.593) + 12.0);
    // Late in the note only the lowest one is left.
    let late = tone(&edge[4096..], 1.0) - tone(&edge[4096..], 2.65);
    let early = tone(&edge[..4096], 1.0) - tone(&edge[..4096], 2.65);
    assert!(late > early + 6.0, "{early} {late}");
    assert!(between(&wires[..4096], 2000.0, 3900.0) > between(&middle[..4096], 2000.0, 3900.0) + 12.0);
}

/// Strummed, the strings of a guitar start one after another, down and then up.
#[test]
fn a_guitar_is_strummed() {
    let lab = Lab::new();
    let chord = |p: &Patch, seed| {
        let mut v = studio_core::voice::Voice::new(4);
        v.start(&Note { above: &[0, 4, 7, 12], ..note(48, 1000) }, p, seed);
        lab.go_on(&mut v, p, 8192)
    };
    let mut p = kit::HARP;
    p.knobs[2] = 0;
    let (down, up) = (chord(&p, 2), chord(&p, 3));
    let first = |x: &[i32], n: f64| between(&x[..512], hz(n) * 0.95, hz(n) * 1.05);
    assert!(first(&down, 48.0) > first(&up, 48.0) + 10.0);
    p.knobs[3] = 0;
    let together = chord(&p, 2);
    assert!(first(&together, 55.0) > first(&down, 55.0) + 10.0);
}
