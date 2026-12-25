# Plan: review the complete Admiralty tests

Scope: the 9 files of `admiralty/tests/` on branch `test/admiralty-complete`
(`3ab4ec2`): broken_ships, cartographer, conflict_order, deadlines, mail_limits,
real_chart, record_replay, rounds, turns. `admiralty/src/` is not changed.

1. Check that the uploaded files are the ones on the branch.
2. Build and run every test file, timing each one.
3. Run `cargo fmt --check`, stable clippy and a newer clippy (nightly), because
   the CI clippy is newer than the local one.
4. Read each test against `admiralty/src` and the Protocol: tests that cannot
   fail, races, misleading names, missing cases, duplicated helpers, slow tests.
5. Mutation check: break one line of `src/transport.rs` at a time (Pause,
   Step, Sequential mode), run the tests, restore the file.
6. Count what real games exercise (actions, letters) for `real_chart.rs`.
7. Fix only what breaks the CI (`record_replay.rs`); write the rest as remarks.
