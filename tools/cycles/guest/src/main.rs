//! Runs on the counting machine: plays songs, and says when each block starts.
#![no_std]
#![no_main]
extern crate alloc;

use core::alloc::{GlobalAlloc, Layout};
use core::arch::{asm, global_asm};
use core::cell::UnsafeCell;

use studio_core::engine::{Engine, From};
use studio_core::song::*;
use studio_core::songs::SONGS;

global_asm!(".globl _start", ".section .text.start,\"ax\"", "_start:", "la sp, 0x80800000", "call run");

/// Memory is handed out and never taken back, except by `reset`.
struct Bump(UnsafeCell<usize>);
unsafe impl Sync for Bump {}
const HEAP: usize = 0x8040_0000;
unsafe impl GlobalAlloc for Bump {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = self.0.get();
        let at = (*p + l.align() - 1) & !(l.align() - 1);
        *p = at + l.size();
        at as *mut u8
    }
    unsafe fn dealloc(&self, _: *mut u8, _: Layout) {}
}
#[global_allocator]
static HEAP_USE: Bump = Bump(UnsafeCell::new(HEAP));

fn tell(what: u32, value: u32) {
    // safety: the counting machine takes the two numbers and changes nothing.
    unsafe { asm!("ecall", in("a0") what, in("a1") value) }
}

/// Blocks of 256 samples in each round, four seconds.
const BLOCKS: usize = 125;

/// Every sound at its most expensive, all eight at once, nothing ever quiet.
fn worst(machine: Machine) -> Song {
    let mut s = Song::blank("worst");
    (s.head.room, s.head.tape) = (100, 100);
    for p in &mut s.head.patches {
        *p = Patch::new(machine, [58, 60, 60, 60, 60, 60, 70, 50, 0, 100, 100, 100, 60, 60, 60, 80]);
    }
    for line in &mut s.patterns[0].tracks {
        line[0] = Step { note: 60, loud: 100, long: 64, chord: 4, roll: 4, ..Step::EMPTY };
        line[8] = line[0];
    }
    if machine == Machine::Tape(0) {
        s.set_tape(0, Some(alloc::sync::Arc::new(studio_core::tapes::given(4))));
        s.head.patches.iter_mut().for_each(|p| p.knobs[..4].copy_from_slice(&[10, 90, 0, 66]));
    }
    s
}

#[no_mangle]
extern "C" fn run() -> ! {
    for i in 0..SONGS.len() + Machine::ALL.len() + 1 {
        // safety: nothing from the last round is used again.
        unsafe { *HEAP_USE.0.get() = HEAP };
        let song = if i < SONGS.len() { SONGS[i].song() } else { worst(Machine::ALL.get(i - SONGS.len()).copied().unwrap_or(Machine::Tape(0))) };
        tell(1, i as u32);
        let mut e = Engine::new(&song);
        tell(2, unsafe { *HEAP_USE.0.get() - HEAP } as u32);
        e.play(From::Row(if i < SONGS.len() { song.head.row_count / 2 } else { 0 }));
        e.sweep(50);
        let mut b = [0; 256];
        for _ in 0..BLOCKS {
            tell(3, 0);
            e.render(&mut b);
            tell(4, b[7] as u32);
        }
    }
    tell(0, 0);
    loop {}
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    tell(9, 0);
    loop {}
}
