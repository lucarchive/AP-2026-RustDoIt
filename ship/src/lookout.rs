//! The lookout: the only module that writes into memory

use common::geometry::Map;
use common::islandtrait::island::IslandResponse;
use common::messages::messages::info_types::{Action, Delivered};
use common::shared::Round;
use common::views::{Event, Rejection, ShipStatus, ShipView};

use crate::memory::Memory;
use crate::memory::beliefs::ClueSource;
use crate::memory::state::{PendingWait, Sighting};

/// Updates the memory with the round view
pub fn on_round_open<T: Map>(mem: &mut Memory<T>, round: Round, view: &ShipView) {
    if round < mem.state.round {
        return;
    }
    let me = mem.sea_map.me();
    let state = &mut mem.state;
    state.round = round;
    match &view.ship_status {
        ShipStatus::Afloat {
            position,
            hull,
            moored,
            ally,
            ..
        } => {
            state.position = *position;
            state.hull = *hull;
            state.moored = *moored;
            state.ally = *ally;
            if !moored {
                state.mooring = None;
                state.wait = None;
            }
        }
        ShipStatus::Sunk { .. } => state.sunk = true,
    }
    state.visible = view
        .ship_position
        .iter()
        .filter_map(|(id, cell)| cell.filter(|_| id != me).map(|c| (id, c)))
        .collect();
    for &(id, cell) in &state.visible {
        state.sightings.insert(id, Sighting { cell, round });
    }
}

/// Saves events, mail and rejection of the round
pub fn on_round_result<T: Map>(
    mem: &mut Memory<T>,
    round: Round,
    events: &[Event],
    mail: &[Delivered],
    rejection: Option<Rejection>,
) {
    for event in events {
        event_received(mem, round, event);
    }
    for letter in mail {
        for clue in &letter.clues {
            mem.beliefs
                .record_external(ClueSource::Letter(letter.from, letter.round), *clue);
        }
    }
    let state = &mut mem.state;
    match rejection {
        Some(Rejection::NoBerth | Rejection::IslandRefused) => {
            if let Some(Action::Moor { island }) = state.last_action {
                let island = state.islands.entry(island).or_default();
                island.refusals += 1;
                // usually it is only for a short time
                island.retry_from = round.saturating_add(mem.tuning.mooring_pause);
            }
        }
        Some(Rejection::NotMoored) => {
            state.mooring = None;
            state.wait = None;
        }
        // TODO logbook: warn on AgainstTheWind (our wind is wrong)
        _ => {}
    }
    state.last_rejection = rejection;
}

fn event_received<T: Map>(mem: &mut Memory<T>, round: Round, event: &Event) {
    let me = mem.sea_map.me();
    let pause_after_refusal = mem.tuning.pause_after_refusal;
    let state = &mut mem.state;
    match event {
        Event::Answered { island, answer } => match answer {
            IslandResponse::Respond(clue) => {
                state.wait = None;
                // TODO logbook: warn if this returns false
                mem.beliefs.add_island_clue(&mem.sea_map, *island, *clue);
            }
            IslandResponse::Wait(n) => {
                state.wait = Some(PendingWait {
                    island: *island,
                    ask_from_round: round.saturating_add(*n),
                });
                state.islands.entry(*island).or_default().waits.push(*n);
            }
            IslandResponse::NothingMore => {
                state.wait = None;
                mem.beliefs.mark_full(*island);
            }
            IslandResponse::Refused => {
                let island = state.islands.entry(*island).or_default();
                island.refusals += 1;
                island.retry_from = round.saturating_add(pause_after_refusal);
            }
            _ => {}
        },
        Event::Moored { island } => {
            state.mooring = Some(*island);
            state.islands.entry(*island).or_default().moorings += 1;
        }
        Event::Declared { cell, .. } => {
            if let Some(i) = mem.sea_map.index(*cell) {
                mem.beliefs.exclude(i);
            }
        }
        Event::Fired { by, target } if *target == me => state.hit_by = Some((*by, round)),
        Event::Sunk { ship, .. } => {
            state.sunk_ships.insert(*ship);
            state.sightings.remove(ship);
            if *ship == me {
                state.sunk = true;
            }
        }
        Event::Inherited { from, clues } => {
            for clue in clues {
                mem.beliefs.record_external(ClueSource::Loot(*from), *clue);
            }
        }
        Event::Fired { .. }
        | Event::Hit { .. }
        | Event::StruckRock { .. }
        | Event::Missed { .. }
        | Event::Repaired { .. }
        | Event::Visitors { .. }
        | Event::AllianceFormed { .. }
        | Event::AllianceBroken { .. } => {}
    }
}
