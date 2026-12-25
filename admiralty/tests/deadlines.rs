//! Deadlines and turn modes, with real threads and channels: a Simultaneous
//! round lasts one deadline, late answers are `Hold`, Sequential opens one Ship
//! at a time in the round's order, and 200 rounds in both modes replay exactly.

#![allow(clippy::too_many_lines)]

mod fake;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use admiralty::conflict_order::{base_order, round_order};
use admiralty::protocol::{Action, TurnMode};
use admiralty::record::replay;
use admiralty::{ShipMain, play};
use common::geometry::DefaultMap;
use common::shared::ShipId;
use crossbeam_channel::{Receiver, unbounded};
use fake::{FakeChart, Seen, holder, params, scripted, silent};

type Seen6 = BTreeMap<ShipId, Vec<Seen>>;

/// Waits a moment for the Ship threads to report, then groups what each saw.
fn seen(log: &Receiver<(ShipId, Seen)>) -> Seen6 {
    std::thread::sleep(Duration::from_millis(100));
    let mut m: Seen6 = BTreeMap::new();
    while let Ok((s, x)) = log.try_recv() {
        m.entry(s).or_default().push(x);
    }
    m
}

#[test]
fn a_simultaneous_round_lasts_one_deadline_not_six() {
    let (tx, _rx) = unbounded();
    let ships: Vec<ShipMain<DefaultMap>> = (0..6).map(|_| silent(tx.clone())).collect();
    let start = Instant::now();
    play::<FakeChart>(2, &params(3, 150), TurnMode::Simultaneous, ships, None).unwrap();
    let took = start.elapsed();
    // 3 rounds × 150 ms; six deadlines per round would be 2.7 s.
    assert!(took >= Duration::from_millis(450), "rounds ended early: {took:?}");
    assert!(took < Duration::from_millis(1500), "waited once per Ship: {took:?}");
}

#[test]
fn deadline_takes_on_time_answers_and_holds_late_ones() {
    let (tx, rx) = unbounded();
    let late = scripted(tx.clone(), Duration::from_millis(400), |_, r| {
        Some((r, Action::Declare))
    });
    let quick = scripted(tx.clone(), Duration::from_millis(5), |_, r| Some((r, Action::Declare)));
    let mut ships: Vec<ShipMain<DefaultMap>> = vec![late, quick];
    for _ in 2..6 {
        ships.push(holder(tx.clone()));
    }
    let e = play::<FakeChart>(4, &params(2, 100), TurnMode::Simultaneous, ships, None).unwrap();
    let r1: Vec<_> = e.chart().log.iter().filter(|l| l.0 == 1).collect();
    assert!(
        r1.iter().any(|l| l.1 == ShipId(1) && l.2 == Action::Declare),
        "on-time answer applied"
    );
    assert!(
        r1.iter().any(|l| l.1 == ShipId(0) && l.2 == Action::Hold),
        "late answer is Hold"
    );
    drop(seen(&rx));
}

#[test]
fn two_hundred_rounds_both_modes_and_identical_replay() {
    for mode in [TurnMode::Simultaneous, TurnMode::Sequential] {
        let (tx, _rx) = unbounded();
        let ships: Vec<ShipMain<DefaultMap>> = (0..6).map(|_| holder(tx.clone())).collect();
        let start = Instant::now();
        let e = play::<FakeChart>(99, &params(200, 200), mode, ships, None).unwrap();
        assert!(start.elapsed() < Duration::from_secs(20));
        assert_eq!(e.record().rounds.len(), 200);
        assert!(e.record().rounds.iter().all(|r| r.mode == mode));
        let again = replay::<FakeChart>(e.record()).unwrap();
        assert_eq!(&again[..], e.history());
        // Application order is the conflict order in every round.
        for r in &e.record().rounds {
            let got: Vec<ShipId> = r.applied.iter().map(|a| a.ship).collect();
            let want: Vec<ShipId> = round_order(base_order(99), r.round, |_| true).map(ShipId).collect();
            assert_eq!(got, want, "round {}", r.round);
        }
    }
}

#[test]
fn sequential_opens_one_ship_at_a_time_in_order() {
    let (tx, rx) = unbounded();
    let ships: Vec<ShipMain<DefaultMap>> = (0..6).map(|_| holder(tx.clone())).collect();
    play::<FakeChart>(5, &params(1, 200), TurnMode::Sequential, ships, None).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let opens: Vec<ShipId> = std::iter::from_fn(|| rx.try_recv().ok())
        .filter(|(_, x)| *x == Seen::Open(1))
        .map(|(s, _)| s)
        .collect();
    let want: Vec<ShipId> = round_order(base_order(5), 1, |_| true).map(ShipId).collect();
    assert_eq!(opens, want);
}
