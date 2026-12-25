//! Record and replay on real games: our Chart, with the group's Islands, and
//! six of our Ships, in both turn modes.
//!
//! The fake Chart of the other tests decides every situation by hand; here
//! nothing is scripted, so these games reach states the fake never builds.
//! Replaying the record of a game must give exactly the reports the game
//! produced, round by round.

use admiralty::protocol::{TurnMode, WelcomeMap};
use admiralty::record::replay;
use admiralty::{ShipMain, play, ship_main};
use common::shared::{Params, Seed};
use rustdoit_chart::{Chart, GroupRoster};
use rustdoit_ship::RustDoItShip;

type RealChart = Chart<GroupRoster>;

/// Six of our Ships, each on its own thread.
fn our_ships() -> Vec<ShipMain<WelcomeMap>> {
    (0..6)
        .map(|_| ship_main::<WelcomeMap, RustDoItShip<WelcomeMap>>())
        .collect()
}

/// The default parameters with a short round cap, so a test stays quick.
fn params() -> Params {
    Params::default().with_round_cap(60)
}

#[test]
fn replaying_a_real_game_gives_the_same_reports() {
    for seed in [1, 2, 3] as [Seed; 3] {
        for mode in [TurnMode::Simultaneous, TurnMode::Sequential] {
            let e = play::<RealChart>(seed, &params(), mode, our_ships(), None).unwrap();
            assert!(e.is_over(), "seed {seed}, {mode:?}: the game ends");
            assert_eq!(
                e.record().rounds.len(),
                e.history().len(),
                "seed {seed}, {mode:?}: one record entry per round"
            );
            let again = replay::<RealChart>(e.record()).unwrap();
            assert_eq!(&again[..], e.history(), "seed {seed}, {mode:?}: replay differs");
        }
    }
}

#[test]
fn replaying_twice_gives_the_same_reports() {
    let e = play::<RealChart>(7, &params(), TurnMode::Simultaneous, our_ships(), None).unwrap();
    let first = replay::<RealChart>(e.record()).unwrap();
    let second = replay::<RealChart>(e.record()).unwrap();
    assert_eq!(first, second);
}
