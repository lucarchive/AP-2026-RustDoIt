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
use common::islandtrait::island::{HistoryResponse, Island, IslandInit, IslandResponse, MoorResponse, RepairHullResponse};
use common::islandtrait::types::{Round, ShipId};

// only one to create tension if multiple ships in the vicinity want its services
const BERTH_SLOTS: usize = 1;

// waiting time to get the next Clue
const WAIT_TIME: u32 = 3;

// bare-minimum repair
const REPAIR_HP: u32 = 1;
// AI Q: Are those stats too gimmicky?

pub struct MesianoIsland {
    clue: Clue,    // given Clue
    ships: BTreeSet<ShipId>,  // using a collection to reuse this code later
    history: BTreeMap<ShipId, Vec<Round>>,  // history of previous moorings
    servedShips: BTreeSet<ShipId>,

}

impl Island for MesianoIsland {
    fn new(init: IslandInit) -> Self { Self {
        clue: init.clue, ships: BTreeSet::new(),
        ships: BTreeSet::new(),
        history: BTreeMap::new(),
        servedShips: BTreeSet::new(),
    } }

    fn moor(&mut self, ship: ShipId){
        //TODO history
        self.ships.insert(ship);
    }

    fn can_moor(&self, _ship: ShipId) -> MoorResponse {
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

        if self.can_moor(ship) != MoorResponse::Accepted {
            return;
        }

        self.ships.insert(ship);
        self.history.entry(ship).or_default().push(self.round)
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
        //TODO
        false
    }

    fn round_advance(&mut self, _round: Round) {
        //TODO
    }

    fn repair_hull(&mut self, _ship: ShipId) -> RepairHullResponse {
        //TODO
        RepairHullResponse::Refused
    }

    fn ask_history(&mut self, _requester: ShipId) -> HistoryResponse {
        HistoryResponse::NotImplemented
    }

}

impl MesianoIsland {
    fn rounds_left(&self, ship: ShipId) -> u32 {
        //TODO
        3
    }
}

#[cfg(test)]
mod tests {}

