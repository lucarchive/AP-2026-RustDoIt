//! Black-box tests of `IslaDeMuerta` against the `Island` contract of the Common Code.

use std::collections::{BTreeMap, BTreeSet};

use common::clues::{Axis, Bound, Clue};
use common::geometry::Cell;
use common::islandtrait::island::{Island, IslandInit, IslandResponse, MoorResponse, OptionalServiceResponse};
use common::islandtrait::types::{Params, Round, Seed, ShipId};
use proptest::prelude::*;
use rustdoit_lucarchive_island2::IslaDeMuerta;

const SHIP_A: ShipId = ShipId(0);
const SHIP_B: ShipId = ShipId(1);
const SHIP_C: ShipId = ShipId(2);

const ORIGIN: Cell = Cell { q: 0, r: 0 };
const ORIGINAL: Clue = Clue::Within {
    centre: ORIGIN,
    radius: 3,
};

fn cell(q: i32, r: i32) -> Cell {
    Cell { q, r }
}

fn island_with(clue: Clue, seed: Seed) -> IslaDeMuerta {
    IslaDeMuerta::new(IslandInit {
        clue,
        seed,
        params: Params::default(),
    })
}

// calls round_advance for every round in from..=to
fn pass_rounds(island: &mut IslaDeMuerta, from: Round, to: Round) {
    for round in from..=to {
        island.round_advance(round);
    }
}

fn clue_of(response: IslandResponse) -> Clue {
    match response {
        IslandResponse::Respond(clue) => clue,
        other => panic!("expected a clue, got {other:?}"),
    }
}

// moors `ship` at round 2, waits the first four rounds and returns the first clue (at round 6)
fn first_clue(island: &mut IslaDeMuerta, ship: ShipId) -> Clue {
    island.round_advance(2);
    island.moor(ship);
    pass_rounds(island, 3, 6);
    clue_of(island.ask_clue(ship))
}

fn map_cells() -> Vec<Cell> {
    ORIGIN.disc(Params::default().archipelago_radius).collect()
}

// ---- berths ----

#[test]
fn all_six_ships_can_moor_together() {
    let mut island = island_with(ORIGINAL, 1);
    island.round_advance(2);
    for ship in ShipId::ALL {
        assert_eq!(island.can_moor(ship), MoorResponse::Accepted);
        island.moor(ship);
    }
    for ship in ShipId::ALL {
        assert!(island.is_moored(ship));
    }
}

#[test]
fn a_moored_ship_is_refused_a_second_mooring() {
    let mut island = island_with(ORIGINAL, 1);
    island.round_advance(2);
    island.moor(SHIP_A);
    assert_eq!(island.can_moor(SHIP_A), MoorResponse::Refused);
}

#[test]
fn a_second_moor_call_is_ignored() {
    let mut island = island_with(ORIGINAL, 1);
    island.round_advance(2);
    island.moor(SHIP_A);
    pass_rounds(&mut island, 3, 5);
    island.moor(SHIP_A); // refused by can_moor, so it must not add a visit
    island.moor(SHIP_B);
    let expected = BTreeMap::from([(SHIP_A, vec![2])]);
    assert_eq!(island.ask_history(SHIP_B), OptionalServiceResponse::Accepted(expected));
}

#[test]
fn a_ship_with_the_full_clue_can_moor_again() {
    let mut island = island_with(ORIGINAL, 1);
    first_clue(&mut island, SHIP_A); // weakened clue at round 6
    pass_rounds(&mut island, 7, 14);
    assert_eq!(island.ask_clue(SHIP_A), IslandResponse::Respond(ORIGINAL));
    island.leave_berth(SHIP_A);
    island.round_advance(15);
    assert_eq!(island.can_moor(SHIP_A), MoorResponse::Accepted);
    island.moor(SHIP_A);
    assert!(island.is_moored(SHIP_A));
    assert_eq!(island.ask_clue(SHIP_A), IslandResponse::NothingMore);
}

// ---- repairs ----

#[test]
fn every_moored_ship_is_repaired_one_hull_point_per_call() {
    let mut island = island_with(ORIGINAL, 1);
    island.round_advance(2);
    for ship in ShipId::ALL {
        island.moor(ship);
    }
    for _ in 0..3 {
        for ship in ShipId::ALL {
            assert_eq!(island.repair_hull(ship), OptionalServiceResponse::Accepted(1));
        }
    }
}

#[test]
fn a_ship_that_is_not_moored_is_not_repaired() {
    let mut island = island_with(ORIGINAL, 1);
    assert_eq!(island.repair_hull(SHIP_A), OptionalServiceResponse::Refused);
}

// ---- clue waiting ----

#[test]
fn the_first_ask_waits_four_rounds() {
    let mut island = island_with(ORIGINAL, 1);
    island.round_advance(2);
    island.moor(SHIP_A);
    assert_eq!(island.ask_clue(SHIP_A), IslandResponse::Wait(4));
}

#[test]
fn after_three_rounds_the_wait_is_one() {
    let mut island = island_with(ORIGINAL, 1);
    island.round_advance(2);
    island.moor(SHIP_A);
    pass_rounds(&mut island, 3, 5);
    assert_eq!(island.ask_clue(SHIP_A), IslandResponse::Wait(1));
}

#[test]
fn the_weakened_clue_arrives_after_four_rounds() {
    let mut island = island_with(ORIGINAL, 1);
    let first = first_clue(&mut island, SHIP_A);
    assert_ne!(first, ORIGINAL);
}

#[test]
fn the_full_clue_costs_eight_more_rounds() {
    let mut island = island_with(ORIGINAL, 1);
    first_clue(&mut island, SHIP_A); // weakened clue at round 6
    assert_eq!(island.ask_clue(SHIP_A), IslandResponse::Wait(8));
    pass_rounds(&mut island, 7, 13);
    assert_eq!(island.ask_clue(SHIP_A), IslandResponse::Wait(1));
    island.round_advance(14);
    assert_eq!(island.ask_clue(SHIP_A), IslandResponse::Respond(ORIGINAL));
}

#[test]
fn after_the_full_clue_nothing_more_is_left() {
    let mut island = island_with(ORIGINAL, 1);
    first_clue(&mut island, SHIP_A);
    pass_rounds(&mut island, 7, 14);
    assert_eq!(island.ask_clue(SHIP_A), IslandResponse::Respond(ORIGINAL));
    assert_eq!(island.ask_clue(SHIP_A), IslandResponse::NothingMore);
    assert!(!island.has_more_to_offer(SHIP_A));
    assert_eq!(island.remaining_wait(SHIP_A), None);
}

#[test]
fn asking_while_not_moored_is_refused() {
    let mut island = island_with(ORIGINAL, 1);
    assert_eq!(island.ask_clue(SHIP_A), IslandResponse::Refused);
}

#[test]
fn every_ship_eventually_gets_the_original_clue() {
    let mut island = island_with(ORIGINAL, 7);
    island.round_advance(2);
    for ship in ShipId::ALL {
        island.moor(ship);
    }
    let mut got_original = BTreeSet::new();
    for round in 3..=40 {
        island.round_advance(round);
        for ship in ShipId::ALL {
            if island.ask_clue(ship) == IslandResponse::Respond(ORIGINAL) {
                got_original.insert(ship);
            }
        }
    }
    assert_eq!(got_original.len(), ShipId::ALL.len());
}

#[test]
fn a_clue_that_cannot_be_weakened_is_given_at_full_strength_after_four_rounds() {
    let nearer = Clue::Nearer {
        a: cell(0, 0),
        b: cell(8, 0),
    };
    let mut island = island_with(nearer, 3);
    let first = first_clue(&mut island, SHIP_A);
    assert_eq!(first, nearer);
    assert!(!island.has_more_to_offer(SHIP_A));
}

// ---- weakening from the seed ----

#[test]
fn the_first_clue_of_a_within_three_has_radius_five_six_or_seven() {
    for seed in 0..200 {
        match first_clue(&mut island_with(ORIGINAL, seed), SHIP_A) {
            Clue::Within { centre, radius } => {
                assert_eq!(centre, ORIGIN);
                assert!((5..=7).contains(&radius), "seed {seed} gave radius {radius}");
            }
            other => panic!("seed {seed} gave {other:?}"),
        }
    }
}

#[test]
fn the_same_seed_gives_the_same_first_clue() {
    for seed in [0, 1, 42, u64::MAX] {
        let first = first_clue(&mut island_with(ORIGINAL, seed), SHIP_A);
        let again = first_clue(&mut island_with(ORIGINAL, seed), SHIP_A);
        assert_eq!(first, again);
    }
}

#[test]
fn every_weakening_value_appears_over_enough_seeds() {
    let radii: BTreeSet<u32> = (0..200)
        .filter_map(|seed| match first_clue(&mut island_with(ORIGINAL, seed), SHIP_A) {
            Clue::Within { radius, .. } => Some(radius),
            _ => None,
        })
        .collect();
    assert_eq!(radii, BTreeSet::from([5, 6, 7]));
}

#[test]
fn all_ships_of_one_island_get_the_same_first_clue() {
    let mut island = island_with(ORIGINAL, 9);
    island.round_advance(2);
    for ship in ShipId::ALL {
        island.moor(ship);
    }
    pass_rounds(&mut island, 3, 6);
    let clues: Vec<Clue> = ShipId::ALL.iter().map(|&ship| clue_of(island.ask_clue(ship))).collect();
    assert!(clues.windows(2).all(|pair| pair[0] == pair[1]));
}

#[test]
fn a_nearer_clue_is_weakened_less_when_a_weaker_one_would_leave_the_map() {
    // times 3 and 4 put b at (15,0) and (20,0), outside radius 12: only times 2 fits
    let nearer = Clue::Nearer {
        a: ORIGIN,
        b: cell(5, 0),
    };
    for seed in 0..20 {
        let first = first_clue(&mut island_with(nearer, seed), SHIP_A);
        assert_eq!(
            first,
            Clue::Nearer {
                a: ORIGIN,
                b: cell(10, 0)
            }
        );
    }
}

// ---- leaving ----

#[test]
fn leaving_during_a_wait_resets_it() {
    let mut island = island_with(ORIGINAL, 1);
    island.round_advance(2);
    island.moor(SHIP_A);
    pass_rounds(&mut island, 3, 4);
    island.leave_berth(SHIP_A);
    island.moor(SHIP_A);
    assert_eq!(island.ask_clue(SHIP_A), IslandResponse::Wait(4));
}

#[test]
fn rounds_spent_away_do_not_count() {
    let mut island = island_with(ORIGINAL, 1);
    island.round_advance(2);
    island.moor(SHIP_A);
    island.leave_berth(SHIP_A);
    pass_rounds(&mut island, 3, 10);
    island.moor(SHIP_A);
    assert_eq!(island.ask_clue(SHIP_A), IslandResponse::Wait(4));
}

#[test]
fn the_weakened_clue_is_kept_but_the_full_clue_costs_eight_rounds_after_returning() {
    let mut island = island_with(ORIGINAL, 1);
    first_clue(&mut island, SHIP_A); // weakened clue at round 6
    island.leave_berth(SHIP_A);
    pass_rounds(&mut island, 7, 10);
    island.moor(SHIP_A);
    assert_eq!(island.ask_clue(SHIP_A), IslandResponse::Wait(8));
    pass_rounds(&mut island, 11, 18);
    assert_eq!(island.ask_clue(SHIP_A), IslandResponse::Respond(ORIGINAL));
}

// ---- read-only methods and history ----

#[test]
fn read_only_methods_do_not_change_later_answers() {
    let mut plain = island_with(ORIGINAL, 5);
    let mut probed = island_with(ORIGINAL, 5);
    plain.round_advance(2);
    probed.round_advance(2);
    plain.moor(SHIP_A);
    probed.moor(SHIP_A);
    for round in 3..=8 {
        assert_eq!(probed.can_moor(SHIP_B), MoorResponse::Accepted);
        assert!(probed.is_moored(SHIP_A));
        assert_eq!(probed.remaining_wait(SHIP_A), plain.remaining_wait(SHIP_A));
        assert_eq!(probed.has_more_to_offer(SHIP_A), plain.has_more_to_offer(SHIP_A));
        plain.round_advance(round);
        probed.round_advance(round);
        assert_eq!(probed.ask_clue(SHIP_A), plain.ask_clue(SHIP_A));
    }
}

#[test]
fn ask_history_is_refused_when_not_moored() {
    let mut island = island_with(ORIGINAL, 1);
    island.round_advance(2);
    island.moor(SHIP_B);
    assert_eq!(island.ask_history(SHIP_A), OptionalServiceResponse::Refused);
}

#[test]
fn ask_history_lists_the_rivals_visits_without_the_requester() {
    let mut island = island_with(ORIGINAL, 1);
    island.round_advance(2);
    island.moor(SHIP_A);
    island.round_advance(3);
    island.moor(SHIP_B);
    island.round_advance(4);
    island.moor(SHIP_C);
    island.round_advance(5);
    island.leave_berth(SHIP_A);
    island.leave_berth(SHIP_B);
    island.round_advance(6);
    island.moor(SHIP_A);
    island.round_advance(7);
    island.moor(SHIP_B);
    let expected = BTreeMap::from([(SHIP_B, vec![3, 7]), (SHIP_C, vec![4])]);
    assert_eq!(island.ask_history(SHIP_A), OptionalServiceResponse::Accepted(expected));
}

// ---- determinism ----

#[derive(Clone, Copy, Debug)]
enum Action {
    Advance,
    Moor(u8),
    Leave(u8),
    Ask(u8),
    Repair(u8),
    History(u8),
}

fn ship(index: u8) -> ShipId {
    ShipId::ALL[usize::from(index % 6)]
}

// plays the actions on a fresh island and logs every answer; calls that need a moored ship are skipped otherwise
fn run(seed: Seed, actions: &[Action]) -> Vec<String> {
    let mut island = island_with(ORIGINAL, seed);
    let mut round: Round = 1;
    let mut log = Vec::new();
    for action in actions {
        match *action {
            Action::Advance => {
                round += 1;
                island.round_advance(round);
                log.push(format!("round {round}"));
            }
            Action::Moor(i) => {
                let ship = ship(i);
                log.push(format!("can_moor {:?}", island.can_moor(ship)));
                island.moor(ship);
            }
            Action::Leave(i) => {
                let ship = ship(i);
                if island.is_moored(ship) {
                    island.leave_berth(ship);
                    log.push("left".to_string());
                }
            }
            Action::Ask(i) => {
                let ship = ship(i);
                if island.is_moored(ship) {
                    log.push(format!("{:?}", island.ask_clue(ship)));
                }
            }
            Action::Repair(i) => log.push(format!("{:?}", island.repair_hull(ship(i)))),
            Action::History(i) => {
                let ship = ship(i);
                if island.is_moored(ship) {
                    log.push(format!("{:?}", island.ask_history(ship)));
                }
            }
        }
    }
    log
}

#[test]
fn two_islands_with_the_same_init_and_calls_answer_the_same() {
    let actions = [
        Action::Moor(0),
        Action::Moor(1),
        Action::Repair(0),
        Action::Advance,
        Action::Ask(0),
        Action::Advance,
        Action::Advance,
        Action::Advance,
        Action::Ask(0),
        Action::History(1),
        Action::Leave(1),
        Action::Advance,
        Action::Moor(1),
        Action::Ask(0),
        Action::Ask(1),
    ];
    assert_eq!(run(11, &actions), run(11, &actions));
}

// ---- property tests ----

fn action_strategy() -> impl Strategy<Value = Action> {
    prop_oneof![
        3 => Just(Action::Advance),
        1 => (0u8..6).prop_map(Action::Moor),
        1 => (0u8..6).prop_map(Action::Leave),
        1 => (0u8..6).prop_map(Action::Ask),
        1 => (0u8..6).prop_map(Action::Repair),
        1 => (0u8..6).prop_map(Action::History),
    ]
}

fn map_clue_strategy() -> impl Strategy<Value = Clue> {
    let map = map_cells();
    let radius = Params::default().archipelago_radius;
    let cell = proptest::sample::select(map);
    let axis = prop_oneof![Just(Axis::Q), Just(Axis::R), Just(Axis::S)];
    prop_oneof![
        (cell.clone(), 0..=radius).prop_map(|(centre, radius)| Clue::Within { centre, radius }),
        (cell.clone(), 0..=radius).prop_map(|(centre, radius)| Clue::Beyond { centre, radius }),
        (axis, -12i32..=12, any::<bool>()).prop_map(|(axis, n, at_least)| Clue::HalfPlane {
            axis,
            bound: if at_least { Bound::AtLeast(n) } else { Bound::AtMost(n) },
        }),
        (cell.clone(), cell).prop_map(|(a, b)| Clue::Nearer { a, b }),
    ]
}

proptest! {
    #[test]
    fn the_first_clue_is_a_valid_weakening_for_every_seed_and_map_clue(
        seed in any::<u64>(),
        clue in map_clue_strategy(),
    ) {
        let mut island = island_with(clue, seed);
        let first = first_clue(&mut island, SHIP_A);
        prop_assert_eq!(std::mem::discriminant(&first), std::mem::discriminant(&clue));
        for cell in map_cells() {
            if clue.holds(cell) {
                prop_assert!(first.holds(cell), "{first:?} lost {cell:?} from {clue:?}");
            }
        }
    }

    #[test]
    fn random_action_sequences_are_deterministic(
        seed in any::<u64>(),
        actions in proptest::collection::vec(action_strategy(), 0..200),
    ) {
        prop_assert_eq!(run(seed, &actions), run(seed, &actions));
    }
}
