//! Mesiano Island - Rust Do It / lucarchive
//! Like Mesiano this island is supposed to be passed through to get to other islands.
//! Concretely: this island gives strong Clues and does the bare minimun on ship repair.
//! Clues Strat: after 3 rounds a rather strong Clue and after other 3 rounds the max Clue.
//! Repair Strat: repairs only 1 hp on the first turn moored of a certain Ship (if hull is maxed then it is wasted)

#![deny(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::pedantic)]

use std::collections::{BTreeMap, BTreeSet};

// importiamo tutte le librerie shared dovute
use common::clues::{Bound, Clue};
//use common::geometry::Cell;
use common::islandtrait::island::{HistoryResponse, Island, IslandInit, IslandResponse, MoorResponse, OptionalServiceResponse, RepairHullResponse};
use common::islandtrait::types::{Round, ShipId};

// only one to create tension if multiple ships in the vicinity want its services
const BERTH_SLOTS: usize = 1;

// waiting time to get the next Clue
const WAIT_TIME: u32 = 3;

// bare-minimum repair
const REPAIR_HP: u32 = 1;

// set amount to weaken the first clue given
pub const FIRST_ANSWER_WEAKENING: u32 = 2;
// AI Q: Are those stats too gimmicky?

pub struct MesianoIsland {
    clue: Clue,    // given Clue
    ships: BTreeSet<ShipId>,  // using a collection to reuse this code later
    history: BTreeMap<ShipId, Vec<Round>>,  // history of previous moorings
    servedShips: BTreeSet<ShipId>,
    waited: BTreeMap<ShipId, u32>,
    repairedShips: BTreeSet<ShipId>,
    weakened_given: BTreeSet<ShipId>,
    first_answer: Clue,
    round: Round,
}

impl Island for MesianoIsland {
    fn new(init: IslandInit) -> Self { Self {
        clue: init.clue, ships: BTreeSet::new(),
        ships: BTreeSet::new(),
        history: BTreeMap::new(),
        servedShips: BTreeSet::new(),
        waited: BTreeMap::new(),
        repairedShips: BTreeSet::new(),
        first_answer: weaken_first_answer(init.clue, init.params.archipelago_radius),
        weakened_given: BTreeSet::new(),
        round: 1,
    } }

    fn moor(&mut self, ship: ShipId){
        //TODO history
        self.ships.insert(ship);
    }

    fn can_moor(&self, ship: ShipId) -> MoorResponse {
        if self.ships.contains(&ship) {
            MoorResponse::Refused
        } else if self.ships.len() >= BERTH_SLOTS {
            MoorResponse::NoBerth
        } else {
            MoorResponse::Accepted
        }
    }

    fn is_moored(&self, ship: ShipId) -> bool {
        self.ships.contains(&ship)
    }

    fn leave_berth(&mut self, ship: ShipId) {
        self.ships.remove(&ship);
    }

    fn ask_clue(&mut self, ship: ShipId) -> IslandResponse {

        if !self.is_moored(ship) {
            return IslandResponse::Refused;
        }
        if self.servedShips.contains(&ship) {
            return IslandResponse::NothingMore;
        }
        let left = self.rounds_left(ship);
        if left > 0 {
            return IslandResponse::Wait(left);
        }
        if self.weakened_given.contains(&ship) || self.first_answer == self.clue {
            self.weakened_given.remove(&ship);
            self.servedShips.insert(ship);
            IslandResponse::Respond(self.clue)
        } else {
            self.weakened_given.insert(ship);
            self.waited.insert(ship, 0); // the full Clue costs another WAIT_TIME rounds
            IslandResponse::Respond(self.first_answer)
        }
    }

    fn remaining_wait(&self, ship: ShipId) -> Option<u32> {
        // gives round_left(ship) if there's stronger Clues to be given
        if self.servedShips.contains(&ship) {
            None
        } else {
            Some(self.rounds_left(ship))
        }
    }

    fn has_more_to_offer(&self, ship: ShipId) -> bool {
        ! self.servedShips.contains(&ship)
    }

    fn round_advance(&mut self, round: Round) {
        self.round = round; // increases internal round counter
        for &ship in &self.ships {
            if !self.servedShips.contains(&ship) {
                let waited = self.waited.entry(ship).or_insert(0);
                *waited = waited.saturating_add(1);
            }
        }
    }

    fn repair_hull(&mut self, ship: ShipId) -> RepairHullResponse {
        if self.is_moored(ship) && self.repairedShips.insert(ship) {
            OptionalServiceResponse::Accepted(REPAIR_HP)
        } else {
            OptionalServiceResponse::Refused
        }
    }

    fn ask_history(&mut self, requester: ShipId) -> HistoryResponse {
        if !self.is_moored(requester) {
            return OptionalServiceResponse::Refused;
        }
        let it = self
            .history
            .iter();
        let rivals = it.
            filter(|(ship, _)| **ship != requester)
            .map(|(ship, rounds)| (*ship, rounds.clone()))
            .collect();
        OptionalServiceResponse::Accepted(rivals)
    }

}

impl MesianoIsland {
    fn rounds_left(&self, ship: ShipId) -> u32 {
        let waited = self.waited.get(&ship).copied().unwrap_or(0);
        WAIT_TIME - waited
    }
}

fn weaken_first_answer(clue: Clue, map_radius: u32) -> Clue {
    clue.weaken(map_radius, FIRST_ANSWER_WEAKENING).unwrap_or(clue)
}

#[cfg(test)]
mod tests {}

