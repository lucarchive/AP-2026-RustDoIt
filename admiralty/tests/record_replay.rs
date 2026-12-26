//! `GameRecord` and `replay`: what a record keeps, and that replaying it on
//! the fake Chart gives the same reports, in the same order, every time.

mod fake;

use std::collections::BTreeSet;

use admiralty::protocol::{Action, Event, Letter, Report, TurnMode};
use admiralty::record::{Applied, GameRecord, RoundRecord, replay};
use common::clues::Clue;
use common::geometry::Cell;
use common::shared::{Params, Round, Seed, ShipId};
use fake::{FakeChart, TREASURE};

const ORIGIN: Cell = Cell { q: 0, r: 0 };

fn clue() -> Clue {
    Clue::Within {
        centre: ORIGIN,
        radius: 1,
    }
}

fn letter(clues: usize, text: &str) -> Letter {
    Letter {
        to: ShipId(1),
        clues: vec![clue(); clues],
        text: text.to_owned(),
    }
}

fn round_of(round: Round, applied: &[(u8, Action)]) -> RoundRecord {
    RoundRecord {
        round,
        mode: TurnMode::Sequential,
        applied: applied
            .iter()
            .map(|&(s, action)| Applied {
                ship: ShipId(s),
                action,
            })
            .collect(),
        letters: Vec::new(),
    }
}

fn record(seed: Seed, rounds: Vec<RoundRecord>) -> GameRecord {
    let mut r = GameRecord::new(seed, Params::default());
    r.rounds = rounds;
    r
}

fn events(reports: &[Report]) -> Vec<Event> {
    reports.iter().map(|r| r.event.clone()).collect()
}

#[test]
fn new_record_is_empty_and_keeps_seed_and_params() {
    let p = Params::default().with_round_cap(10);
    let r = GameRecord::new(42, p);
    assert_eq!(r.rounds, vec![]);
    assert_eq!((r.seed, r.params), (42, p));
}

#[test]
fn records_compare_by_value() {
    let r = record(3, vec![round_of(1, &[(0, Action::Hold)])]);
    assert_eq!(r.clone(), r);
    assert_ne!(record(1, Vec::new()), record(2, Vec::new()));
}

#[test]
fn round_record_keeps_order_and_real_sender() {
    let mut r = round_of(1, &[(2, Action::Hold), (0, Action::Declare)]);
    r.letters.push((ShipId(4), letter(1, "x")));
    assert_eq!(r.applied[0].ship, ShipId(2));
    assert_eq!(r.applied[1].action, Action::Declare);
    assert_eq!(r.letters[0].0, ShipId(4));
}

#[test]
fn replay_of_an_empty_record_is_empty() {
    assert_eq!(
        replay::<FakeChart>(&record(1, Vec::new())).unwrap(),
        Vec::<Vec<Report>>::new()
    );
}

#[test]
fn replay_propagates_the_generation_error() {
    let r = GameRecord::new(1, Params::default().with_round_cap(0));
    assert!(replay::<FakeChart>(&r).is_err());
}

#[test]
fn replay_gives_one_list_per_round() {
    let r = record(1, vec![round_of(1, &[]), round_of(2, &[]), round_of(3, &[])]);
    assert_eq!(replay::<FakeChart>(&r).unwrap().len(), 3);
}

#[test]
fn reports_come_in_application_order_with_their_recipients() {
    let out = replay::<FakeChart>(&record(
        9,
        vec![round_of(
            1,
            &[(1, Action::Bombard { target: ShipId(2) }), (3, Action::Hold)],
        )],
    ))
    .unwrap();
    assert_eq!(
        events(&out[0]),
        [
            Event::Fired {
                by: ShipId(1),
                target: ShipId(2)
            },
            Event::Hit {
                target: ShipId(2),
                hull_left: 1
            }
        ]
    );
    assert_eq!(out[0][0].to, BTreeSet::from([ShipId(1), ShipId(2)]));
    assert_eq!(out[0][1].to, BTreeSet::from([ShipId(2)]));
}

#[test]
fn a_refused_action_is_skipped_not_panicking() {
    let out = replay::<FakeChart>(&record(
        1,
        vec![round_of(
            1,
            &[(1, Action::Bombard { target: ShipId(1) }), (2, Action::AskClue)],
        )],
    ))
    .unwrap();
    assert_eq!(out[0], vec![]);
}

// The declaration ends the game, but `replay` still calls `advance_round`,
// as the engine does: its events are the only record of the round, so the
// `Declared` event must come out of it. (This test used to be called
// `game_over_skips_advance_round`, the opposite of what it checks.)
#[test]
fn a_declaration_is_reported_by_advance_round() {
    let out = replay::<FakeChart>(&record(1, vec![round_of(1, &[(0, Action::Declare)])])).unwrap();
    assert_eq!(
        events(&out[0]),
        [Event::Declared {
            ship: ShipId(0),
            cell: TREASURE
        }]
    );
}

#[test]
fn replay_is_deterministic_and_leaves_the_record_alone() {
    let r = record(
        5,
        vec![
            round_of(1, &[(1, Action::Bombard { target: ShipId(4) })]),
            round_of(2, &[(2, Action::Bombard { target: ShipId(4) })]),
        ],
    );
    let before = r.clone();
    let a = replay::<FakeChart>(&r).unwrap();
    assert_eq!(a, replay::<FakeChart>(&r).unwrap());
    assert!(
        a[1].iter()
            .any(|rep| matches!(rep.event, Event::Sunk { ship: ShipId(4), .. }))
    );
    assert_eq!(r, before);
}

#[test]
fn letters_do_not_change_the_replay() {
    let plain = record(1, vec![round_of(1, &[(1, Action::Bombard { target: ShipId(2) })])]);
    let mut with_mail = plain.clone();
    with_mail.rounds[0].letters.push((ShipId(1), letter(1, "x")));
    assert_eq!(
        replay::<FakeChart>(&plain).unwrap(),
        replay::<FakeChart>(&with_mail).unwrap()
    );
}
