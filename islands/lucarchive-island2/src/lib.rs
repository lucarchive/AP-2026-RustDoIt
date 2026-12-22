//! Isla de Muerta - Rust Do It / lucarchive
//! Inspired by the cursed island of the pirates: whoever is moored here can hardly die.
//! Concretely: this island is a harbour to camp on, not a quick source of Clues.
//! Repair Strat: repairs 1 hp every round to every moored Ship (the Chart caps it at full hull).
//! Moor Strat: 6 berths, so every Ship can camp here and attack from the anchorage; one attacker;
//! deals as much damage as the island repairs, so sinking a moored Ship needs at least two attackers.
//! So it will test how ships handle stale-mates and camping
//! Clues Strat: slow; a Clue weakened by a seeded random amount after 4 rounds, the full Clue after 8 more.
//! Leaving during a wait resets that wait (the trait's rule).

#![deny(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::pedantic)]

use std::collections::{BTreeMap, BTreeSet};

use common::clues::Clue;
use common::islandtrait::island::{
    HistoryResponse, Island, IslandInit, IslandResponse, MoorResponse, OptionalServiceResponse, RepairHullResponse,
};
use common::islandtrait::types::{Round, Seed, ShipId};

// leaves room for every Ship: so that everybody can camp (funny edge case)
const BERTH_SLOTS: usize = 6;

// repair given every round while moored
const REPAIR_HP: u32 = 1;

// waiting time to get the first Clue
const FIRST_WAIT: u32 = 4;

// waiting time to get the full Clue, after the first
const FULL_WAIT: u32 = 8;

// range of the seeded weakening of the first clue
// (from 2, because a Nearer is not weakened by 1)
const MIN_WEAKENING: u32 = 2;
const MAX_WEAKENING: u32 = 4;

/// An Island to camp on: it heals every round but sells its Clue slowly
#[derive(Clone, Debug)]
pub struct IslaDeMuerta {
    clue: Clue,                            // full-strength clue
    ships: BTreeSet<ShipId>,               // moored ships (generic to accommodate future changes)
    history: BTreeMap<ShipId, Vec<Round>>, // history of visiting ships
    served: BTreeSet<ShipId>,              // ships with full-strength clue
    waited: BTreeMap<ShipId, u32>,         // how much each ship has waited
    weakened_given: BTreeSet<ShipId>,      /* who has been given the weakened clue but not the
                                           full-strength one */
    first_answer: Clue, // same first answer for everyone
    round: Round,       // internal round
}

impl Island for IslaDeMuerta {
    fn new(init: IslandInit) -> Self {
        Self {
            clue: init.clue,
            ships: BTreeSet::new(),
            history: BTreeMap::new(),
            served: BTreeSet::new(),
            waited: BTreeMap::new(),
            weakened_given: BTreeSet::new(),
            first_answer: weaken_first_answer(init.clue, init.params.archipelago_radius, init.seed),
            round: 1,
        }
    }

    fn moor(&mut self, ship: ShipId) {
        if self.can_moor(ship) != MoorResponse::Accepted {
            return;
        }
        self.ships.insert(ship);
        self.waited.insert(ship, 0); // a new visit starts a new wait
        self.history.entry(ship).or_default().push(self.round);
    }

    fn can_moor(&self, ship: ShipId) -> MoorResponse {
        // also who already has the full clue is welcome: campers stay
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
        self.waited.remove(&ship); // the wait is lost
    }

    fn ask_clue(&mut self, ship: ShipId) -> IslandResponse {
        if !self.is_moored(ship) {
            return IslandResponse::Refused;
        }
        if self.served.contains(&ship) {
            return IslandResponse::NothingMore;
        }
        let left = self.rounds_left(ship);
        if left > 0 {
            return IslandResponse::Wait(left);
        }
        if self.weakened_given.contains(&ship) || self.first_answer == self.clue {
            self.weakened_given.remove(&ship);
            self.served.insert(ship);
            IslandResponse::Respond(self.clue)
        } else {
            self.weakened_given.insert(ship);
            self.waited.insert(ship, 0); // the full Clue costs another FULL_WAIT rounds
            IslandResponse::Respond(self.first_answer)
        }
    }

    fn remaining_wait(&self, ship: ShipId) -> Option<u32> {
        // gives rounds_left(ship) if there's stronger Clues to be given
        if self.served.contains(&ship) {
            None
        } else {
            Some(self.rounds_left(ship))
        }
    }

    fn has_more_to_offer(&self, ship: ShipId) -> bool {
        !self.served.contains(&ship)
    }

    fn round_advance(&mut self, round: Round) {
        self.round = round; // increases our internal round counter's state
        for ship in &self.ships {
            if let Some(waited) = self.waited.get_mut(ship) {
                *waited = waited.saturating_add(1);
            }
        }
    }

    fn repair_hull(&mut self, ship: ShipId) -> RepairHullResponse {
        // called by the Chart every round for every moored ship
        if self.is_moored(ship) {
            OptionalServiceResponse::Accepted(REPAIR_HP)
        } else {
            OptionalServiceResponse::Refused
        }
    }

    // open history
    fn ask_history(&mut self, requester: ShipId) -> HistoryResponse {
        if !self.is_moored(requester) {
            return OptionalServiceResponse::Refused;
        }
        let it = self.history.iter();
        let rivals = it
            .filter(|(ship, _)| **ship != requester)
            .map(|(ship, rounds)| (*ship, rounds.clone()))
            .collect();
        OptionalServiceResponse::Accepted(rivals)
    }
}

impl IslaDeMuerta {
    fn rounds_left(&self, ship: ShipId) -> u32 {
        let wait = if self.weakened_given.contains(&ship) {
            FULL_WAIT
        } else {
            FIRST_WAIT
        };
        let waited = self.waited.get(&ship).copied().unwrap_or(0);
        wait.saturating_sub(waited) // used to stop at 0 instead of underflowing
    }
}

// weakens the first clue by a random amount drawn from the seed;
// if the clue cannot be weakened that much, tries with less (as the Common Code suggests)
fn weaken_first_answer(clue: Clue, map_radius: u32, seed: Seed) -> Clue {
    let span = u64::from(MAX_WEAKENING - MIN_WEAKENING + 1);
    let pick = mix_seed(seed) % span;
    let mut times = MIN_WEAKENING + u32::try_from(pick).unwrap_or(0);
    while times > 0 {
        if let Ok(weaker) = clue.weaken(map_radius, times) {
            return weaker;
        }
        times -= 1;
    }
    clue
}

// quick deterministic scramble so the weakening step varies with the seed
fn mix_seed(seed: Seed) -> u64 {
    let mut x = seed.rotate_left(17) ^ 0x517C_C1B7_2722_0A95; // mixes bits
    x = x.wrapping_mul(0x9E37_79B9_7F4A_7C15); // spreads seed on golden ratio (fibonacci hash)
    x ^ (x >> 29) // we look at less significant bits
}
