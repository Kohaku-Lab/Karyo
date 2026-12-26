# The same dice for every kernel

`kernels.txt` has a line for each seed: how many lines the trace of that course has, the CRC-32 of the trace, and that of all
rows that its session has kept at the end (0 without a session). Every `Kernel` has to come to the same: Rust in
`rust/src/creature/kernel/tests/dice.rs`, Python in `python/tests/test_dice.py`, TypeScript in `wasm/tests/dice.test.ts`. The three are the
same program, line for line. A change of one is a change of all, and of this file.

`KARYO_TRACE=17` prints the trace of seed 17. `KARYO_RECORD=1` with the Python test writes `kernels.txt` anew: only after a
change of behaviour that is wanted.
