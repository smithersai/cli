# TOON rendering

Run `cargo bench --bench toon` at the repository root. The benchmark renders
20 and 500 issues with nested authors, labels, nulls and quoted titles.
It checks every output byte against independently constructed lines before
timing and in each iteration. Each of nine samples reports nanoseconds per
list over 20 renders. Fixture creation, compilation and console output are
outside the timer.

Compare the median and sample range on one machine with the same Rust
toolchain and dependency lock. Linux also reports the process peak resident
memory (VmHWM) when procfs exposes it. This includes fixtures for both cases.
