//! The engine without threads: a token is good for one round only, a new mode
//! starts with the next round, the Cartographer gets one state per round, and
//! a simple game replays exactly.

#![allow(clippy::unnecessary_wraps, clippy::too_many_lines, clippy::decimal_bitwise_operands)]

mod fake;

use admiralty::engine::{Engine, Outgoing};
use admiralty::protocol::{
    Action, AdmiraltyToCartographer, AdmiraltyToShip, Event, Letter, Rejection, ShipToAdmiralty, TurnMode,
};
use admiralty::record::replay;
use common::shared::{ShipId, TurnToken};
use fake::{FakeChart, params};

type E = Engine<FakeChart>;

fn engine(seed: u64, cap: u32, mode: TurnMode) -> E {
    E::start(seed, &params(cap, 50), mode).unwrap()
}

/// Opens the round for every afloat Ship with nonce = 100 + id.
fn open_all(e: &mut E) -> Vec<ShipId> {
    let order = e.begin_round();
    for &s in &order {
        assert!(e.open_for(s, 50, 100 + u64::from(s.0)).is_some());
    }
    order
}

fn submit(e: &E, s: ShipId, action: Action, outbox: Vec<Letter>) -> Option<ShipToAdmiralty> {
    Some(ShipToAdmiralty::Submit {
        round: e.round().unwrap(),
        token: TurnToken::new(100 + u64::from(s.0)),
        action,
        outbox,
    })
}

fn letter(to: u8, text: &str) -> Letter {
    Letter {
        to: ShipId(to),
        clues: Vec::new(),
        text: text.into(),
    }
}

/// The rejections carried by the `RoundResult`s in `out` (WG: inside the result).
fn rejections(out: &[Outgoing]) -> Vec<(ShipId, Rejection)> {
    out.iter()
        .filter_map(|o| match o {
            Outgoing::Ship(
                s,
                AdmiraltyToShip::RoundResult {
                    rejected: Some(reason), ..
                },
            ) => Some((*s, *reason)),
            _ => None,
        })
        .collect()
}

/// Round and events of a `Dump`.
fn dumped(e: &E) -> (u32, Vec<Event>) {
    let AdmiraltyToCartographer::State { round, events, .. } = e.dump();
    (round, events)
}

#[test]
fn a_token_is_valid_for_one_round_only() {
    let mut e = engine(8, 5, TurnMode::Simultaneous);
    open_all(&mut e);
    for s in ShipId::ALL {
        e.submit(s, None);
    }
    e.finish_round();
    let order = e.begin_round();
    for &s in &order {
        assert!(e.open_for(s, 50, 200 + u64::from(s.0)).is_some());
    }
    // Same round number, but the token of round 1.
    let old = submit(&e, ShipId(0), Action::Declare, Vec::new());
    e.submit(ShipId(0), old);
    assert_eq!(e.chart().log.last(), Some(&(2, ShipId(0), Action::Hold)));
    let out = e.finish_round();
    assert_eq!(rejections(&out), vec![(ShipId(0), Rejection::RoundError)]);
}

#[test]
fn a_new_mode_starts_with_the_next_round() {
    let mut e = engine(6, 5, TurnMode::Simultaneous);
    for mode in [TurnMode::Sequential, TurnMode::Simultaneous] {
        let order = open_all(&mut e);
        e.set_mode(mode);
        assert_eq!(e.mode(), mode);
        for &s in &order {
            e.submit(s, None);
        }
        e.finish_round();
    }
    let modes: Vec<TurnMode> = e.record().rounds.iter().map(|r| r.mode).collect();
    assert_eq!(modes, vec![TurnMode::Simultaneous, TurnMode::Sequential]);
}

#[test]
fn the_cartographer_gets_one_state_per_round_and_dump_shows_the_round_so_far() {
    let mut e = engine(13, 5, TurnMode::Simultaneous);
    let order = open_all(&mut e);
    let first = order[0];
    let target = ShipId((first.0 + 1) % 6);
    let sub = submit(&e, first, Action::Bombard { target }, vec![letter(target.0, "boom")]);
    e.submit(first, sub);
    let (round, events) = dumped(&e);
    assert_eq!(round, 1);
    assert!(events.is_empty(), "WG Chart: the events come out of advance_round");
    let AdmiraltyToCartographer::State { letters, .. } = e.dump();
    assert_eq!(letters.len(), 1, "letters accepted so far are in the dump");
    for &s in &order[1..] {
        e.submit(s, None);
    }
    let out = e.finish_round();
    let states: Vec<usize> = out
        .iter()
        .enumerate()
        .filter(|(_, o)| matches!(o, Outgoing::Cartographer(_)))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(states.len(), 1);
    let Some(Outgoing::Cartographer(AdmiraltyToCartographer::State {
        letters, mode, events, ..
    })) = out.get(states[0])
    else {
        panic!()
    };
    assert_eq!(*mode, TurnMode::Simultaneous);
    assert_eq!(events[0], Event::Fired { by: first, target });
    assert_eq!(letters.len(), 1);
    assert_eq!((letters[0].from, letters[0].to, letters[0].round), (first, target, 1));
    assert_eq!(letters[0].text, "boom");
    let (_, events) = dumped(&e);
    assert!(events.is_empty(), "no round in progress");
}

#[test]
fn a_simple_game_replays_exactly() {
    let mut e = engine(21, 4, TurnMode::Sequential);
    while !e.is_over() {
        let order = e.begin_round();
        for &s in &order {
            if e.open_for(s, 50, 100 + u64::from(s.0)).is_some() {
                let target = ShipId((s.0 + 1) % 6);
                let sub = submit(&e, s, Action::Bombard { target }, Vec::new());
                e.submit(s, sub);
            }
        }
        e.finish_round();
    }
    assert!(
        e.history()
            .iter()
            .flatten()
            .any(|r| matches!(r.event, Event::Sunk { .. }))
    );
    let again = replay::<FakeChart>(e.record()).unwrap();
    assert_eq!(&again[..], e.history());
}
