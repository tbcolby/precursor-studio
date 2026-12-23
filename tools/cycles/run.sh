#!/bin/bash
# Counts cycles. Needs the riscv32imac-unknown-none-elf target.
cd "$(dirname "$0")" || exit 1
T=${CARGO_TARGET_DIR:-$PWD/target}
(cd guest && RUSTFLAGS="-C link-arg=-Ttext=0x80000000 -C link-arg=--nmagic -C relocation-model=static" cargo build -q --release --target riscv32imac-unknown-none-elf --target-dir "$T/guest") &&
  cargo run -q --release -- "$T/guest/riscv32imac-unknown-none-elf/release/guest"
