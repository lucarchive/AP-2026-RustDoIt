# Result: review of the complete Admiralty tests

## Changes
- `admiralty/tests/record_replay.rs`: three `assert!(x.is_empty())` replaced
  with `assert_eq!` (the newer CI clippy denies `clippy::assert_is_empty`);
  `game_over_skips_advance_round` renamed `a_declaration_is_reported_by_advance_round`,
  because `replay` always calls `advance_round` and the test checks exactly that.
- No other file changed. The remarks are in `REVISIONE-test-admiralty.md`.

## Findings
- 95 tests green, about 14 s in all; `real_chart.rs` is the slowest (7.6 s).
- Mutation check on `src/transport.rs`:
  - `Pause` ignored: every test still green (Ship 0 is silent with a 5 s
    deadline, so "no State within 200 ms" holds with or without the pause);
  - `Step` not pausing again: caught only indirectly (cartographer.rs:106);
  - Sequential played as Simultaneous: caught 7 runs out of 8.
- `deadlines.rs` brings back the fixed `sleep(100 ms)` race removed from `broken_ships.rs`.
- `real_chart.rs`: 8 real games (seeds 1, 2, 3, 7, both modes), 220–300
  non-`Hold` actions each, 0 letters: `learn` in the real replay is never run.
- `fake/mod.rs` on the branch lacks the fixes of 2026-12-20; `Cargo.lock` has
  `rustdoit-chart` and `rustdoit-ship` listed twice (cargo regenerates it).

## Validation
- `cargo fmt --all --check`: ok
- `cargo clippy -p admiralty --all-targets -- -W clippy::pedantic -D warnings` (1.97): ok
- same with clippy 0.1.102 (nightly): ok after the fix (3 errors before)
- `cargo test -p admiralty --test record_replay`: 11 passed

## Questions and answers
- Q: Check whether these tests are complete and efficient, find bugs and comment.
  A: see the findings above and `REVISIONE-test-admiralty.md`; only the
  CI-breaking file was fixed. Offered to fix `cartographer.rs` and `deadlines.rs` too.
- Q: "dammi agents". A: this plan folder.
- The review was done with the help of Claude (AI assistant).
