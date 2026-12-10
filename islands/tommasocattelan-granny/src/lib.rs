//! # Granny - Tommaso Cattelan
//!
//! Granny tells you her Clue with a long story.
//! Ask early and you get a vague hint and the longer you listen  the better
//! it gets. If you leave, she remembers where she left telling yout he story and goes on from there next time.
//! She also fixes your hull while you visit her.
#![deny(unsafe_code)]
#![deny(clippy::pedantic)]

use std::collections::{BTreeMap, BTreeSet};

use common::islandtrait::island::{Island, IslandInit, IslandResponse, MoorResponse};
use common::islandtrait::types::{Clue, Round, ShipId};

/// granny can have all the ships on her island
const BERTHS: usize = 6;

const STORY_LENGTH: u32 = 20;

/// The Granny Island.
pub struct Granny {
    /// clue form the chart ( full strength )
    clue: Clue,
    /// rounds that a ship has to wait
    wait: u32,
    /// ships on the berth
    moored: BTreeMap<ShipId, u32>,
    /// ships that already have the clue
    served: BTreeSet<ShipId>,
}

impl Island for Granny {
    fn new(init: IslandInit) -> Self {
        Self {
            clue: init.clue,
            // adapting the story lenght to the number of rounds of the game
            wait: (init.params.round_cap / STORY_LENGTH).max(1),
            moored: BTreeMap::new(),
            served: BTreeSet::new(),
        }
    }

    fn moor(&mut self, ship: ShipId) {
        // if the ship is already moored the wait doesn't start again
        if self.moored.contains_key(&ship) {
            return;
        }
        self.moored.insert(ship, self.wait);
    }

    fn can_moor(&self, ship: ShipId) -> MoorResponse {
        // if all the berths are taken and the ship is not already moored there is no berth
        if self.moored.len() >= BERTHS && !self.moored.contains_key(&ship) {
            return MoorResponse::NoBerth;
        }
        MoorResponse::Accepted
    }

    fn is_moored(&self, ship: ShipId) -> bool {
        self.moored.contains_key(&ship)
    }

    fn leave_berth(&mut self, ship: ShipId) {
        self.moored.remove(&ship);
    }

    fn ask_clue(&mut self, ship: ShipId) -> IslandResponse {
        // if the clue has been already given in full to the ship
        if self.served.contains(&ship) {
            return IslandResponse::NothingMore;
        }
        if let Some(&left) = self.moored.get(&ship) {
            if left > 0 {
                return IslandResponse::Wait(left);
            }
        } else {
            return IslandResponse::Refused;
        }

        // if the remaning wait is zero then granny gives the clue to the ship
        self.served.insert(ship);
        IslandResponse::Respond(self.clue)
    }

    fn remaining_wait(&self, ship: ShipId) -> Option<u32> {
        if self.served.contains(&ship) {
            return None;
        }
        // if the ship is moored the rounds it still has to wait
        if let Some(left) = self.moored.get(&ship) {
            return Some(*left);
        }
        // if the ship isn't moored then the full price of a new visit
        Some(self.wait)
    }

    fn has_more_to_offer(&self, ship: ShipId) -> bool {
        !self.served.contains(&ship)
    }

    // param round not used yet
    fn round_advance(&mut self, _round: Round) {
        for left in self.moored.values_mut() {
            *left = left.saturating_sub(1);
        }
    }
}
