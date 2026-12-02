//! Mesiano Island - lucarchive
//! Like Mesiano this island is supposed to be passed through to get to other islands.
//! Concretely: this island tends to give strong Clues and does the bare mininum on ship repair.

#![deny(unsafe_code)]
#![warn(missing_docs)]

use std::collections::BTreeMap;
use common::islandtrait::island::MoorResponse;
use common::shared::ShipId;
//importiamo tutte le librerie shared dovute
use ap_2026_common_code::clues::{Bound, Clue};
use ap_2026_common_code::geometry::Cell;
use ap_2026_common_code::islandtrait::island::{
    Island, IslandInit, IslandResponse, MoorResponse, RepairHullResponse,
};
use ap_2026_common_code::islandtrait::types::{Round, ShipId};

// only one to create tension if multiple ships want its services
const BERTH_SLOTS: usize = 1;

// if the island
const WAIT_TIME: u32 = 1;

// bare-minimum repairs
const REPAIR_HP: u32 = 1;
// AI Q: I've just realized that they all are 1. Maybe we could change WAIT_TIME to make room for interesting confrontations around the island?

pub struct MesianoIsland {
    clue: Clue,
    mooredShips: BTreeMap<ShipId, bool>,  // using a collection to reause this code later
}

impl Island for MesianoIsland {
    fn new(init: IslandInit) -> Self { Self {clue: init.clue, mooredShips: BTreeMap::new() } }

    fn moor(&mut self, ship: ShipId){
        //TODO history
        self.mooredShips.entry(ship) = true;
    }

    fn can_moor(&self, _shiè: ShipId) -> MoorResponse {}

    fn is_moored(&self, ship: ShipId) -> bool {}

    fn leave_berth(&mut self, ship: ShipId) {}

    fn ask_clue(&mut self, ship: ShipId) -> IslandResponse {}

    fn remaining_wait(&self, ship: ShipId) -> Option<u32> {}

    fn has_more_to_offer(&self, ship: ShipId) -> bool {}

    fn round_advance(&mut self, _round: Round) {}

    fn repair_hull(&mut self, _ship: ShipId) -> Option<RepairHullResponse> {}

}

#[cfg(test)]
mod tests {}

