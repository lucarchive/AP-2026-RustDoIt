//! Integration tests: whole games with our Chart (with the group's Islands)
//! and real Ships on their own threads, 10 fixed seeds in both turn modes.
//!
//! Every game must end without a panic, within the round cap, and with an
//! outcome; something must really happen in it (not only `Hold`); and its
//! record must replay to exactly the reports the game produced.
//!
//! Two fleets: six of our Ships, and five of ours with one `mailer` that sends
//! a letter with a Clue every round, so the Chart's `learn` is replayed too
//! (our Ships send no letters). The bought Ships join as a third fleet once
//! they are in the workspace: see `fleets`.

use std::sync::Once;
use std::sync::atomic::{AtomicUsize, Ordering};

use admiralty::protocol::{
    Action, AdmiraltyToShip, Chart as _, Letter, Outcome, ShipToAdmiralty, TurnMode, WelcomeMap,
};
use admiralty::record::replay;
use admiralty::{ShipMain, play, ship_main};
use common::clues::Clue;
use common::geometry::Cell;
use common::messages::harness_prelude::{CommsOutcome, ShipMessageManager};
use common::shared::{Params, Seed, ShipId};
use rustdoit_chart::{Chart, GroupRoster};
use rustdoit_ship::RustDoItShip;

type RealChart = Chart<GroupRoster>;

/// Builds the six Ships of a fleet, in `ShipId` order.
type Fleet = fn() -> Vec<ShipMain<WelcomeMap>>;

/// The 10 fixed seeds; each is played in both turn modes.
const SEEDS: [Seed; 10] = [1, 2, 3, 5, 8, 13, 21, 34, 55, 89];

/// Panics seen on any thread of this test binary, Ship threads included.
static PANICS: AtomicUsize = AtomicUsize::new(0);

/// Counts every panic, then prints it as usual. A Ship thread that panics
/// only makes its Ship hold, so without this the game would still pass.
fn count_panics() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let default = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            PANICS.fetch_add(1, Ordering::SeqCst);
            default(info);
        }));
    });
}

/// One of our Ships.
fn ours() -> ShipMain<WelcomeMap> {
    ship_main::<WelcomeMap, RustDoItShip<WelcomeMap>>()
}

/// Holds every round and sends the next Ship a letter with a Clue.
fn mailer() -> ShipMain<WelcomeMap> {
    Box::new(|ch| {
        let mut me = ShipId(0);
        loop {
            match ch.receive_from_admiralty() {
                CommsOutcome::Success(Some(AdmiraltyToShip::Welcome { ship, .. })) => me = ship,
                CommsOutcome::Success(Some(AdmiraltyToShip::RoundOpen { round, token, .. })) => {
                    let letter = Letter {
                        to: ShipId((me.0 + 1) % 6),
                        clues: vec![Clue::Within {
                            centre: Cell { q: 0, r: 0 },
                            radius: 3,
                        }],
                        text: format!("round {round}: look near the centre"),
                    };
                    let _ = ch.send_to_admiralty(ShipToAdmiralty::Submit {
                        round,
                        token,
                        action: Action::Hold,
                        outbox: vec![letter],
                    });
                }
                CommsOutcome::Success(Some(AdmiraltyToShip::GameOver { .. })) | CommsOutcome::NonExistent => {
                    return;
                }
                _ => {}
            }
        }
    })
}

/// The fleets every seed is played with: a name and a way to build six Ships.
///
/// When the bought Ships are in the workspace, add their fleet here, for
/// example `("bought", bought_ships::bought_ships)`.
fn fleets() -> Vec<(&'static str, Fleet)> {
    vec![
        ("ours", || (0..6).map(|_| ours()).collect()),
        ("ours + mailer", || {
            let mut ships = vec![mailer()];
            ships.extend((1..6).map(|_| ours()));
            ships
        }),
    ]
}

/// Plays one game and checks everything a finished game must satisfy.
fn check_game(seed: Seed, mode: TurnMode, fleet: &str, ships: Vec<ShipMain<WelcomeMap>>) {
    let at = format!("seed {seed}, {mode:?}, fleet {fleet}");
    let params = Params::default();
    let e = play::<RealChart>(seed, &params, mode, ships, None).unwrap_or_else(|err| panic!("{at}: {err:?}"));
    let record = e.record();

    let rounds = u32::try_from(record.rounds.len()).unwrap();
    assert!(rounds >= 1, "{at}: no round was played");
    assert!(
        rounds <= params.round_cap,
        "{at}: {rounds} rounds, cap {}",
        params.round_cap
    );
    let outcome = e.chart().outcome();
    assert!(
        matches!(outcome, Some(Outcome::Declared { .. } | Outcome::RoundCap { .. })),
        "{at}: the game ended without an outcome: {outcome:?}"
    );

    let moved = record
        .rounds
        .iter()
        .flat_map(|r| &r.applied)
        .any(|a| a.action != Action::Hold);
    assert!(moved, "{at}: nobody did anything but Hold");
    if fleet.contains("mailer") {
        assert!(
            record.rounds.iter().any(|r| !r.letters.is_empty()),
            "{at}: the mailer's letters are not in the record"
        );
    }

    let again = replay::<RealChart>(record).unwrap_or_else(|err| panic!("{at}: replay failed: {err:?}"));
    assert_eq!(
        again.len(),
        e.history().len(),
        "{at}: replay has a different number of rounds"
    );
    for (i, (a, b)) in again.iter().zip(e.history()).enumerate() {
        assert_eq!(a, b, "{at}: replay differs at round {}", i + 1);
    }
}

/// Plays every seed of `SEEDS` in `mode` with every fleet.
fn play_all(mode: TurnMode) {
    count_panics();
    for (name, build) in fleets() {
        for seed in SEEDS {
            check_game(seed, mode, name, build());
        }
    }
    assert_eq!(PANICS.load(Ordering::SeqCst), 0, "a thread panicked during the games");
}

#[test]
fn ten_simultaneous_games_end_and_replay() {
    play_all(TurnMode::Simultaneous);
}

#[test]
fn ten_sequential_games_end_and_replay() {
    play_all(TurnMode::Sequential);
}

#[test]
fn the_same_seed_gives_the_same_game() {
    // Our Ships answer long before the deadline, so the threads cannot change
    // what is played: the same seed must give the same record.
    for mode in [TurnMode::Simultaneous, TurnMode::Sequential] {
        let first = play::<RealChart>(4, &Params::default(), mode, (0..6).map(|_| ours()).collect(), None).unwrap();
        let second = play::<RealChart>(4, &Params::default(), mode, (0..6).map(|_| ours()).collect(), None).unwrap();
        assert_eq!(first.record(), second.record(), "{mode:?}");
        assert_eq!(first.history(), second.history(), "{mode:?}");
    }
}
