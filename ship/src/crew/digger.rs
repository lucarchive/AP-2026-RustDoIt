//! The digger: declaring and digging

//! The digger: declaring and digging

use std::collections::BTreeSet;

use common::geometry::Map;
use common::messages::harness_prelude::Action;

use super::{Context, Proposal, Reason, Rule, towards};
use crate::compute::digging::best_order;
use crate::compute::routes::{Arrivals, arrivals};
use crate::memory::Memory;
use crate::memory::sea_map::Ci;

/// Declares the treasure or digs the last few cells
#[derive(Debug, Default)]
pub struct Digger {}

impl Digger {
    /// At most one proposal
    // TODO: move into `Pirate` once it takes `mem` and `ctx.arrivals`
    pub fn propose<T: Map>(&mut self, mem: &Memory<T>, ctx: &Context<'_>, arrivals: &Arrivals) -> Vec<Proposal> {
        let n = mem.beliefs.n();
        let proposal = if let Some(treasure) = mem.beliefs.single() {
            sprint(mem, arrivals, treasure)
        } else if (2..=mem.tuning.dig_max).contains(&n) {
            dig(mem, ctx, arrivals)
        } else {
            None
        };
        proposal.into_iter().collect()
    }
}

// go to the treasure, declare when we are on it
fn sprint<T: Map>(mem: &Memory<T>, routes: &Arrivals, treasure: Ci) -> Option<Proposal> {
    if mem.here() == Some(treasure) {
        return Some(Proposal {
            action: Action::Declare,
            rule: Rule::Declare,
            cost: 0,
            reason: Reason::TreasureCertain,
        });
    }
    let round = routes.time(treasure)?;
    Some(Proposal {
        action: towards(mem, routes, treasure)?,
        rule: Rule::Sprint,
        cost: round,
        reason: Reason::ToTreasure { round },
    })
}

// few cells left: try them in the fastest order
fn dig<T: Map>(mem: &Memory<T>, ctx: &Context<'_>, routes: &Arrivals) -> Option<Proposal> {
    let candidates = mem.beliefs.candidates();
    let mut from_here = Vec::new();
    for c in candidates {
        from_here.push(routes.time(*c).unwrap_or(u32::MAX));
    }
    if from_here.iter().all(|t| *t == u32::MAX) {
        return None;
    }

    // time between every pair of candidates
    let no_ships = BTreeSet::new();
    let rocks_ok = !mem.tuning.rocks_forbidden;
    let mut between = Vec::new();
    for &from in candidates {
        let route = arrivals(&mem.sea_map, from, ctx.round, mem.horizon(), &no_ships, rocks_ok);
        let mut row = Vec::new();
        for c in candidates {
            row.push(route.time(*c).unwrap_or(u32::MAX));
        }
        between.push(row);
    }

    let (order, sum) = best_order(&from_here, &between);
    if sum == u32::MAX {
        return None;
    }
    let k = u32::try_from(candidates.len()).ok()?;
    let cost = sum.div_ceil(k);
    let first_cell = *candidates.get(*order.first()?)?;

    let (action, reason) = if mem.here() == Some(first_cell) {
        (
            Action::Declare,
            Reason::TryCell {
                candidates: candidates.len(),
            },
        )
    } else {
        (
            towards(mem, routes, first_cell)?,
            Reason::ToDig {
                candidates: candidates.len(),
            },
        )
    };
    Some(Proposal {
        action,
        rule: Rule::Dig,
        cost,
        reason,
    })
}
