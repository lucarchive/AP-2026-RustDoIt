# Result: black-box tests for `IslaDeMuerta`

## Changes

Commits on `fix/lucarchive-islands` (not pushed), author `lucarchive`:

1. `a0b9229` `build(isla-de-muerta): add the crate with a proptest dev-dependency`
   - `islands/lucarchive-isla-de-muerta/Cargo.toml`: new `[dev-dependencies] proptest.workspace = true`.
   - `islands/lucarchive-isla-de-muerta/src/lib.rs`: committed **unchanged**. The crate was still untracked in git, and a `Cargo.toml` alone would not build on a clean checkout.
   - `Cargo.lock`: only the `"proptest"` line under `rustdoit-lucarchive-island2`. The other pending lock changes (removed `proptest` from `rustodit-lucarchive-island1`, removed `ap-2026-common-code` from `rustdoit-harness`) were **not** committed and are still in the working tree.
2. `28eee87` `test(isla-de-muerta): cover the Island contract with black-box tests`
   - `islands/lucarchive-isla-de-muerta/tests/isla_de_muerta.rs` (new): 26 `#[test]` and 2 `proptest!` properties.
3. `docs(plans)` commit: this folder (`initial-prompt.md`, `plan.md`, `result.md`).

`src/lib.rs` was not modified.

### Test coverage
- Berths: all six ships moor; a moored ship is refused; `moor` ignores a refused call; a ship with the full clue can moor again.
- Repairs: `Accepted(1)` per call for each moored ship; `Refused` when not moored.
- Clue waits: `Wait(4)`, `Wait(1)` after three rounds, weakened clue after four, `Wait(8)` then the original after eight more, then `NothingMore` / `has_more_to_offer == false` / `remaining_wait == None`; `Refused` when not moored; every ship eventually gets the original; a `Nearer` that cannot be weakened is given at full strength.
- Seeded weakening: radius in {5, 6, 7} for `Within` radius 3 over seeds 0..200 (all three values appear); same seed → same clue; all ships of one island get the same first clue; a `Nearer` that would leave the map is weakened to `b = (10,0)` (times = 2).
- Leaving: leaving resets the wait; rounds spent away do not count; the weakened clue is kept, so return costs eight rounds.
- Read-only methods do not change later answers.
- `ask_history`: `Refused` when not moored; rivals only, ascending visits, requester excluded.
- Determinism: a fixed script on two islands gives the same answers; plus a proptest on random action sequences.
- Proptest: for any seed and any valid map clue (Within, Beyond, HalfPlane, Nearer; cells from `Cell::disc(12)`), the first clue has the same variant and `holds` on every map cell where the original holds.

Helpers: `island_with`, `pass_rounds`, `clue_of`, `first_clue`, `map_cells`, `run`. Constants: `SHIP_A`, `SHIP_B`, `SHIP_C`, `ORIGIN`, `ORIGINAL`.

Package name used for all commands: `rustdoit-lucarchive-island2` (from `Cargo.toml`).

## Validation

| Command | Result |
|---|---|
| `cargo test -p rustdoit-lucarchive-island2` | ok, 28 passed (26 unit + 2 proptest), 0 failed |
| `PROPTEST_CASES=20000 cargo test -p rustdoit-lucarchive-island2 --test isla_de_muerta -- the_first_clue_is_a_valid random_action` | ok, 2 passed (about 97 s) |
| `cargo clippy -p rustdoit-lucarchive-island2 --all-targets -- -W clippy::pedantic -D warnings` | exit 0, no warnings |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0, no warnings |
| `cargo fmt --all --check` | exit 0 (before the test commit and after) |
| `cargo check --workspace --all-targets` | ok (`cartographer`, `rustdoit-chart`, and the rest checked) |

Tool versions: `cargo 1.100.1`, `clippy 0.1.100`. This is newer than the 0.1.97 needed for the `admiralty` lint, so nothing was reported there and `admiralty` was not touched.

`cargo fmt -p rustdoit-lucarchive-island2` was run once on the new test file before the first test run. It only reformatted my own file.

## Bugs found

- **No failing test.** Nothing in `src/lib.rs` was found to break the contract in the tested cases, including 20,000 proptest cases of the weakening property.
- The `Nearer` hex-geometry risk from the plan did not show up. `Clue::weaken` for `Nearer` kept every original cell inside the weakened clue in all generated cases.
- Not a test failure, but a naming issue to decide on: the package is `rustdoit-lucarchive-island2` while the folder is `lucarchive-isla-de-muerta`. Not changed.

## Questions and answers in this conversation

- **Q (user, Italian):** Generate the tests for Isla de Muerta following AGENTS.md; show the plan before implementing.
  **A:** Plan written in `plan.md` (28 tests across berths, repairs, waits, seeded weakening, leaving, read-only methods, `ask_history`, determinism, and 2 proptests). Three questions raised:
  1. Use the package name `rustdoit-lucarchive-island2` from `Cargo.toml` as is?
  2. `Cargo.lock` has unrelated uncommitted hunks: commit only the `proptest` hunk?
  3. If proptest finds a bug in `Clue::weaken`, what to do?
- **Q (user):** "sì, procedi con il piano" (yes, go ahead with the plan).
  **A:** Taken as yes to all three proposals: package name as is; only the `proptest` lock hunk committed; no `src/lib.rs` change (not needed, no bug found).
- **Open point raised during implementation:** the crate was untracked, so `src/lib.rs` was committed unchanged with the dev-dependency. Confirm that you are fine with that, or tell me whether you prefer a separate commit for the crate source.
