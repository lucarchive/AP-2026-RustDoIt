//! Mesiano Island - lucarchive
//! Like Mesiano this island is supposed to be passed through to get to other islands.
//! Concretely: this island tends to give strong Clues and does the bare mininum on ship repair.

#![deny(unsafe_code)]
#![warn(missing_docs)]

use common::clues::Clue;
//importiamo tutte le librerie shared dovute
use ap_2026_common_code::clues::{Bound, Clue};
use ap_2026_common_code::geometry::Cell;
use ap_2026_common_code::islandtrait::island::{
    Island, IslandInit, IslandResponse, MoorResponse, RepairHullResponse,
};
use ap_2026_common_code::islandtrait::types::{Round, ShipId};


pub struct MesianoIsland {
    clue: Clue,
    mooredShips: Vec<ShipId>,
}

impl Island for MesianoIsland {
    fn new(clue: Clue) -> Self {this.clue = clue;}
}
