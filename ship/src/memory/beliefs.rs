//! Beliefs: clues received and candidate cells

use std::collections::{BTreeMap, BTreeSet};

use common::clues::Clue;
use common::geometry::Map;
use common::shared::{IslandId, Round, ShipId};

use super::sea_map::{Ci, SeaMap};

/// Source of a non island clue
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClueSource {
    /// Letter from a ship
    Letter(ShipId, Round),
    /// Loot from a sunk ship
    Loot(ShipId),
}

/// Clues and candidate cells
pub struct Beliefs {
    t: Vec<Ci>,
    island_clues: BTreeMap<IslandId, Vec<Clue>>,
    full_clues: BTreeSet<IslandId>,
    externals: Vec<(ClueSource, Clue)>,
}

impl Beliefs {
    /// New beliefs
    #[must_use]
    pub fn new(adm: &[Ci]) -> Self {
        Self {
            t: adm.to_vec(),
            island_clues: BTreeMap::new(),
            full_clues: BTreeSet::new(),
            externals: Vec::new(),
        }
    }

    /// Candidate cells
    #[must_use]
    pub fn candidates(&self) -> &[Ci] {
        &self.t
    }

    /// Number of candidates
    #[must_use]
    pub fn n(&self) -> usize {
        self.t.len()
    }

    /// The only candidate
    #[must_use]
    pub fn single(&self) -> Option<Ci> {
        match self.t.as_slice() {
            [c] => Some(*c),
            _ => None,
        }
    }

    /// Is a candidate
    #[must_use]
    pub fn contains(&self, i: Ci) -> bool {
        self.t.binary_search(&i).is_ok()
    }

    /// Adds an island clue
    pub fn add_island_clue<T: Map>(&mut self, sea_map: &SeaMap<T>, island: IslandId, clue: Clue) -> bool {
        self.island_clues.entry(island).or_default().push(clue);
        let restricted: Vec<Ci> = self
            .t
            .iter()
            .copied()
            .filter(|i| sea_map.cell(*i).is_some_and(|c| clue.holds(c)))
            .collect();
        if restricted.is_empty() {
            return false;
        }
        self.t = restricted;
        true
    }

    /// Removes a cell
    pub fn exclude(&mut self, i: Ci) {
        self.t.retain(|c| *c != i);
    }

    /// Marks full clue
    pub fn mark_full(&mut self, island: IslandId) {
        self.full_clues.insert(island);
    }

    /// Has a clue
    #[must_use]
    pub fn has_clue(&self, island: IslandId) -> bool {
        self.island_clues.get(&island).is_some_and(|v| !v.is_empty())
    }

    /// Has full clue
    #[must_use]
    pub fn is_full(&self, island: IslandId) -> bool {
        self.full_clues.contains(&island)
    }

    /// Island clues
    #[must_use]
    pub fn clues(&self, island: IslandId) -> &[Clue] {
        self.island_clues.get(&island).map_or(&[], Vec::as_slice)
    }

    /// Adds a letter or loot clue
    pub fn record_external(&mut self, source: ClueSource, clue: Clue) {
        self.externals.push((source, clue));
    }

    /// Letter and loot clues
    #[must_use]
    pub fn externals(&self) -> &[(ClueSource, Clue)] {
        &self.externals
    }
}
