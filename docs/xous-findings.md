# Two things seen in Xous

Found while checking Studio's sound path. Neither is in Studio, and neither has been reported to anyone. Both were seen in an emulator only: a private copy of the house emulator, with a model of the audio chip added, running a real image of xous-core at `31fbe23` with its real codec server. They may look different on a device.

## 1. The play queue starts empty

**Where:** `services/codec/src/backend/tlv320aic3100.rs`, `audio_i2s_start`, lines 587 to 592.

```rust
let volatile_audio = self.fifo.as_mut_ptr() as *mut u32;
for _ in 0..FIFO_DEPTH * 2 {
    unsafe {
        (volatile_audio).write(ZERO_PCM as u32 | (ZERO_PCM as u32) << 16);
    } // prefill TX fifo with zero's
}
```

The pointer is called volatile, the write is not. All 512 writes go to one address, so the compiler may keep only the last one, and does. The interrupt handler at line 62 of the same file uses `write_volatile` for the same address.

**How to see it:** disassemble the release build of the codec service and look at what comes before the four register writes that start the chip (offsets 4, 8, 12 and 24). There is one store and no loop:

```
1f9d0:  lw  a0, 376(s2)
1f9d4:  sw  zero, 0(a0)      <- all of the prefill
1f9d8:  lw  a0, 384(s2)
1f9dc:  li  a1, 1
1f9de:  sw  a1, 4(a0)        <- EV_PENDING
```

**What it does:** the chip should start with 512 samples in hand, 64 ms. It starts with one. From then on the queue holds only what the last interrupt brought, and if an interrupt comes one sample late there is nothing to play. In runs of 30 to 40 seconds, compared sample for sample with what Studio had worked out, 0 to 2 single zero samples were put in between. That the empty start is the reason is what I think, not what I proved: I have not tried it with the change below.

**What I would try (not tried):** `write_volatile` in that loop.

## 2. The kernel stops when the codec can't keep up

**Where:** `kernel/src/arch/riscv/irq.rs`, line 221, the message "maybe ran out of kernel stack?".

```
PANIC in PID 17: panicked at kernel/src/arch/riscv/irq.rs:221:9:
KERNEL(17): RISC-V fault: Store page fault of 0x60001000 at 0xffd0f3f4 - maybe ran out of kernel stack?
!!! KERNEL FAILURE !!!: CPU Exception on PID 17: Load page fault of 0xff7ff2c0 at 0xffd089a4
```

PID 17 is the codec service.

**How to see it:** run the emulator at 40 million instructions a second instead of 100, open Studio and play. The sound runs out over and over, and then the kernel panics. There are logs of five such runs that got as far as playing, three builds of Studio between them, and all five ended this way, 14 to 32 seconds after the sound began. It was never seen at 60 or at 100, where the sound doesn't run out.

**What I know:** `pc 0xffd0f3f4` is the store in the kernel's `memset`. So the kernel was clearing memory at 0x60001000 for the codec process, and that page couldn't be written. 0x60001000 doesn't look like the kernel's stack, so I don't believe the guess in the message.

**The cause is a guess, nothing here proves it:** the audio interrupt handler does a lot for an interrupt: it copies 256 samples both ways, keeps a buffer of 1 KB on its stack and sends a message. When it takes most of the time there is, it may come in the middle of the codec's own request for memory. I have not looked further.

**Does it matter?** Only if something makes the device miss its sound for many seconds. Studio needs about a third of the processor in the same emulator, by its own count.
