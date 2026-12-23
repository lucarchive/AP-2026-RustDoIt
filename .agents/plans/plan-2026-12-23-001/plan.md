# Plan: black-box tests for `IslaDeMuerta`

## Scope

- Crate directory: `islands/lucarchive-isla-de-muerta`.
- Package name (from its `Cargo.toml`): `rustdoit-lucarchive-island2`. All `cargo -p` commands use it.
- Files touched:
  - `islands/lucarchive-isla-de-muerta/tests/isla_de_muerta.rs` (new).
  - `islands/lucarchive-isla-de-muerta/Cargo.toml`: add `[dev-dependencies] proptest.workspace = true`.
  - `Cargo.lock`: only the hunk that adds `proptest` to this package (see Risks).
  - `.agents/plans/plan-2026-12-23-001/`.
- Not touched: `src/lib.rs`, `admiralty`, other islands.
- Authorship: the crate was copied from `lucarchive-island2`, whose commits are all by `lucarchive`. The git user is `lucarchive`.
- Contract source: Common Code rev `275f3b6`, `src/islandtrait/src/island.rs`. The tests check the island against that contract, not only against the current code.
- Public API used by the tests: `IslaDeMuerta::new(IslandInit)`, the `Island` trait methods, and `Round` values from 2 upwards.
- Common Code types, via `common::`: `clues::Clue`, `geometry::Cell` (`distance`, `disc`), `shared::Params` (default archipelago radius 12), `islandtrait::types::{Seed, Round, ShipId}`.

## Test file layout

`tests/isla_de_muerta.rs`, in four groups. Each test checks one behaviour.

Constants: `SHIP_A` … `SHIP_F` (`ShipId(0)`..`ShipId(5)`), `ORIGINAL` (the Within clue used by most tests, `Within { centre: (0,0), radius: 3 }`).

Helpers:
- `island_with(clue, seed) -> IslaDeMuerta`: builds an island with `Params::default()`.
- `pass_rounds(island, from, to)`: calls `round_advance` for each round in `from..=to`.
- `first_clue(island, ship) -> Clue`: moors the ship, passes 4 rounds, returns the `Respond` clue.

### Berths and mooring
1. `all_six_ships_can_moor_together`: all `ShipId::ALL` get `Accepted` and `is_moored` is true for each.
2. `a_moored_ship_is_refused_a_second_mooring`: `can_moor` returns `Refused`.
3. `a_second_moor_call_is_ignored`: moor A at round 2, call moor again at round 5. A rival's `ask_history` shows A only at `[2]`.
4. `a_ship_with_the_full_clue_can_moor_again`: after the full clue, leave and moor again → `Accepted`, then `NothingMore`.

### Repairs
5. `every_moored_ship_is_repaired_one_hull_point_per_call`: `repair_hull` → `Accepted(1)` for each moored ship, repeated over several calls.
6. `a_ship_not_moored_is_not_repaired`: `Refused`.

### Clue waiting
7. `the_first_ask_waits_four_rounds`: `Wait(4)` right after mooring.
8. `after_three_rounds_the_wait_is_one`: `Wait(1)`.
9. `the_weakened_clue_arrives_after_four_rounds`: `Respond` at round 6 with a clue different from the original (unless the seed cannot weaken it).
10. `the_full_clue_costs_eight_more_rounds`: after the weakened clue at round 6, `Wait(8)` and `Wait(1)` after 7 rounds, then `Respond(ORIGINAL)` after 8.
11. `after_the_full_clue_nothing_more_is_left`: `NothingMore`, `has_more_to_offer == false`, `remaining_wait == None`.
12. `asking_while_not_moored_is_refused`: `Refused`.
13. `every_ship_eventually_gets_the_original_clue`: all six ships, each waits as long as asked → original clue.
14. `a_clue_that_cannot_be_weakened_is_given_at_full_strength_after_four_rounds`: Nearer `(0,0)`/`(8,0)` on radius 12; the first answer equals the original, `has_more_to_offer == false` at round 6.

### Seeded weakening
15. `the_first_clue_of_a_within_three_has_radius_five_six_or_seven`: for a range of seeds.
16. `the_same_seed_gives_the_same_first_clue`.
17. `every_weakening_value_appears_over_enough_seeds`: over seeds `0..200`, radii `{5, 6, 7}` all appear.
18. `all_ships_of_one_island_get_the_same_first_clue`.
19. `a_nearer_clue_is_weakened_less_when_the_weaker_one_would_leave_the_map`: Nearer `(0,0)`/`(5,0)` on radius 12. Times 3 and 4 leave the map, so the first answer is `Nearer { a: (0,0), b: (10,0) }` for every seed.

### Leaving
20. `leaving_during_a_wait_resets_it`: moor at 2, leave at 4, moor again at 4 → `Wait(4)`.
21. `rounds_spent_away_do_not_count`: leave at 2, return at 10 → `Wait(4)`.
22. `the_weakened_clue_is_kept_but_the_full_clue_costs_eight_rounds_after_returning`: get the weakened clue, leave, return → `Wait(8)`, then original after 8 rounds.

### Read-only methods and history
23. `read_only_methods_do_not_change_later_answers`: two islands get the same script. One of them gets extra calls to `can_moor`, `is_moored`, `remaining_wait`, `has_more_to_offer` between steps. Their `ask_clue` answers must match.
24. `ask_history_is_refused_when_not_moored`.
25. `ask_history_lists_the_rivals_visits_in_ascending_order_without_the_requester`: A at 2, B at 3, C at 4, A leaves at 5 and returns at 6, B leaves at 5 and returns at 7. A's history must be `{B: [3, 7], C: [4]}`. Keys in ascending order and no A.

### Determinism
26. `two_islands_with_the_same_init_and_calls_answer_the_same`: one fixed script, run twice.

### Property tests (proptest, in the same file)
27. `the_first_clue_is_a_valid_weakening_for_every_seed_and_map_clue`: random seed (`any::<u64>()`) and a random valid clue on the map (Within, Beyond, HalfPlane, Nearer; all cells taken from `Cell{0,0}.disc(12)`). Checks:
    - same variant as the original;
    - for every map cell where the original holds, the first clue also holds (`Clue::holds`).
    Map cells come from `Cell::disc`. No hand-written hex arithmetic.
28. `random_action_sequences_are_deterministic`: a random sequence of actions (moor, leave, ask, repair, history, advance round) is run on two islands with the same init. All answers must match. The run also checks that no call panics.

## Risks and open points

- **`Cargo.lock` already has unrelated uncommitted changes** (removal of the `proptest` line from `rustodit-lucarchive-island1`, removal of the `ap-2026-common-code` line from `rustdoit-harness`). Committing the whole file would commit those too. Proposed: commit only the hunk for this crate, or ask first.
- **Package name vs folder.** The folder is `lucarchive-isla-de-muerta`, but the package is still `rustdoit-lucarchive-island2`. I will use the package name as it is. Renaming it would change `Cargo.lock` and is outside this task.
- **Possible bug in Common Code `Clue::weaken` for `Nearer` on hex cells.** The contract says every cell that satisfies the original must satisfy the weakened clue. Proptest may find a counterexample. If so, I will not change `src/lib.rs` (it is not mine to fix here). I will report the seed and clue in `result.md`, and ask what to do (for example `#[ignore]` with a note, or keep the test failing).
- **Clippy pedantic on tests.** `-W clippy::pedantic -D warnings` also applies to test code. Some small fixes may be needed.
- **Clippy version.** The workspace clippy lint for `admiralty` needs clippy 0.1.97 or newer. Local clippy is 0.1.100, so it should pass. If it fails, I will report it in `result.md` and not touch `admiralty`.

## Commits (branch `fix/lucarchive-islands`, no push)

1. `build(isla-de-muerta): add proptest dev-dependency`: `Cargo.toml` and the `Cargo.lock` hunk.
2. `test(isla-de-muerta): cover the Island contract with black-box tests`: `tests/isla_de_muerta.rs`.
3. `docs(plans): record the Isla de Muerta test plan and result`: the `.agents/plans/plan-2026-12-23-001/` folder.

Before each commit: `cargo fmt --all --check` must pass. The latest commit (`7543751`) is by `TommasoCattelan`, not by `lucarchive`, so the `style: format code` fallback applies only if fmt fails.

## Verification

- `cargo test -p rustdoit-lucarchive-island2`
- `cargo clippy -p rustdoit-lucarchive-island2 --all-targets -- -W clippy::pedantic -D warnings`
- `cargo fmt --all --check`
- `cargo check --workspace --all-targets`
- `cargo clippy --version` (recorded in `result.md`)
