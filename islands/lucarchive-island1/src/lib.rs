//! Mesiano Island - lucarchive
//! Like Mesiano this island is supposed to be passed through to get to other islands.
//! Concretely: this island tends to give strong Clues and does the bare mininum on ship repair.

#![deny(unsafe_code)]
#![warn(missing_docs)]

use std::collections::BTreeSet;

//importiamo tutte le librerie shared dovute
use common::clues::{Bound, Clue};
use common::geometry::Cell;
use common::islandtrait::island::{HistoryResponse, Island, IslandInit, IslandResponse, MoorResponse, RepairHullResponse};
use common::islandtrait::types::{Round, ShipId};

// only one to create tension if multiple ships want its services
const BERTH_SLOTS: usize = 1;

// if the island
const WAIT_TIME: u32 = 5;

// bare-minimum repairs
const REPAIR_HP: u32 = 1;
// AI Q: Are those stats too gimmicky?


pub struct MesianoIsland {
    clue: Clue,
    mooredShips: BTreeSet<ShipId>,  // using a collection to reuse this code later
}

impl Island for MesianoIsland {
    fn new(init: IslandInit) -> Self { Self {clue: init.clue, mooredShips: BTreeMap::new() } }

    fn moor(&mut self, ship: ShipId){
        //TODO history
        self.mooredShips.insert(ship);
    }

    fn can_moor(&self, _ship: ShipId) -> MoorResponse {
        if (self.mooredShips.len() >= BERTH_SLOTS){
            MoorResponse::NoBerth
        }
        else {MoorResponse::Accepted}
    }

    fn is_moored(&self, ship: ShipId) -> bool {
        self.mooredShips.contains(&ship)
    }

    fn leave_berth(&mut self, ship: ShipId) {
        self.mooredShips.remove(&ship);
    }

    fn ask_clue(&mut self, ship: ShipId) -> IslandResponse {
        //TODO
        IslandResponse::Refused
    }

    fn remaining_wait(&self, ship: ShipId) -> Option<u32> {
        //TODO
        None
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

#[cfg(test)]
mod tests {}

