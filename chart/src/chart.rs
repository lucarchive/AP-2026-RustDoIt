//! The Chart: the component that owns the truth of a game.

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

use common::clues::Clue;
use common::geometry::{Cell, DefaultMap, Map, visible};
use common::islandtrait::island::IslandInit;
use common::messages::messages::info_types::{Action, Outcome};
use common::shared::{Params, Round, Seed, ShipId};
use common::views::Report;

use crate::generation::World;
use crate::roster::{BasicRoster, Roster, pick_builder};
use crate::state::{IslandSlot, ROSTER, SHIP_COUNT, ShipState, slot};

/// The log target of every Chart message.
pub(crate) const LOG_TARGET: &str = "chart";

/// An action that [`Chart::validate`](ChartTrait::validate) found legal.
///
/// It can only be obtained from `validate`, and it is consumed by `apply`.
/// If the state changed in between (another action was applied first), `apply`
/// checks it again and drops it if it is no longer legal.
#[derive(Debug)]
pub struct ValidatedAction {
    pub(crate) ship: ShipId,
    pub(crate) action: Action,
}

/// The Chart of the `RustDoIt` group.
///
/// `R` decides which Island implementations are placed; see [`Roster`].
pub struct Chart<R: Roster = BasicRoster> {
    pub(crate) params: Params,
    pub(crate) map: DefaultMap,
    pub(crate) treasure: Cell,
    pub(crate) weather_seed: Seed,
    pub(crate) round: Round,
    pub(crate) islands: Vec<IslandSlot>,
    pub(crate) issued: BTreeSet<Clue>,
    pub(crate) ships: [ShipState; SHIP_COUNT],
    pub(crate) pending: Vec<Report>,
    pub(crate) last_events: Vec<Report>,
    pub(crate) outcome: Option<Outcome>,
    roster: PhantomData<fn() -> R>,
}

impl<R: Roster> std::fmt::Debug for Chart<R> {
    /// Never prints the Treasure's cell nor the Clues issued to the Islands.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Chart")
            .field("params", &self.params)
            .field("round", &self.round)
            .field("ships", &self.ships)
            .field("outcome", &self.outcome.is_some())
            .finish_non_exhaustive()
    }
}

impl<R: Roster> Chart<R> {
    /// Builds a Chart from a generated (or, in tests, hand-made) world.
    pub(crate) fn from_world(world: World, params: Params) -> Self {
        let World {
            map,
            treasure,
            mut islands,
            weather_seed,
        } = world;
        islands.sort_by_key(|spec| spec.id);
        let issued = islands.iter().map(|spec| spec.clue).collect();
        let islands = islands
            .into_iter()
            .map(|spec| {
                let build = pick_builder::<R>(spec.seed);
                IslandSlot {
                    id: spec.id,
                    island: build(IslandInit {
                        clue: spec.clue,
                        seed: spec.seed,
                        params,
                    }),
                    footprint: spec.footprint,
                    visits: BTreeMap::new(),
                }
            })
            .collect();
        let corners = map.corners();
        Self {
            params,
            treasure,
            weather_seed,
            round: 1,
            islands,
            issued,
            ships: std::array::from_fn(|i| ShipState::new(corners[i], params.hull_strength)),
            pending: Vec::new(),
            last_events: Vec::new(),
            outcome: None,
            roster: PhantomData,
            map,
        }
    }

    /// The state of an afloat Ship, if `ship` is on the roster and still afloat.
    pub(crate) fn afloat(&self, ship: ShipId) -> Option<&ShipState> {
        slot(ship).map(|i| &self.ships[i]).filter(|s| s.is_afloat())
    }

    /// Whether `viewer`, from its own cell, can see `cell`.
    pub(crate) fn sees(&self, viewer: &ShipState, cell: Cell) -> bool {
        viewer
            .afloat_at()
            .is_some_and(|from| visible(&self.map, from, cell, self.params.vision_range))
    }

    /// Every afloat Ship that can see `cell` from its own position.
    pub(crate) fn watchers(&self, cell: Cell) -> BTreeSet<ShipId> {
        ROSTER
            .into_iter()
            .zip(&self.ships)
            .filter(|(_, s)| self.sees(s, cell))
            .map(|(id, _)| id)
            .collect()
    }

    /// Every afloat Ship.
    pub(crate) fn afloat_ids(&self) -> BTreeSet<ShipId> {
        ROSTER
            .into_iter()
            .zip(&self.ships)
            .filter(|(_, s)| s.is_afloat())
            .map(|(id, _)| id)
            .collect()
    }

    /// Queues an event for the end of the round.
    pub(crate) fn report(&mut self, to: BTreeSet<ShipId>, event: common::views::Event) {
        self.pending.push(Report { to, event });
    }

    /// How many of the Clues issued to the Islands `clues` holds, exactly as issued.
    pub(crate) fn full_strength(&self, clues: &BTreeSet<Clue>) -> usize {
        clues.intersection(&self.issued).count()
    }
}
