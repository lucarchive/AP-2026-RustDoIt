//! The navigator: islands, mooring, defence and escape

use super::{Context, Pirate, Proposal, Reason, Rule, towards};
use crate::memory::Memory;
use crate::memory::sea_map::{Ci, DIRECTIONS};
use common::geometry::{Cell, Map, visible};
use common::messages::harness_prelude::Action;
use common::shared::{IslandId, Round, ShipId};
use std::cmp::Reverse;
use std::collections::BTreeSet;

/// Makes decisions about island touring, mooring, defending and escaping
/// Handles island tour, mooring, defence and escape
#[derive(Debug, Default)]
pub struct Navigator {
    /// The island we are sailing to.
    target: Option<IslandId>,
    /// Islands where we already sent the confirming `AskClue`.
    confirmed: BTreeSet<IslandId>,
}

impl<T: Map> Pirate<T> for Navigator {
    fn name(&self) -> &'static str {
        "Navigator"
    }

    /// Mooring defence, escape, work at the island and island tour: every valid proposal.
    fn propose(&mut self, mem: &Memory<T>, ctx: &Context<'_>) -> Vec<Proposal> {
        let Some(here) = mem.here() else {
            return Vec::new();
        };
        let mut proposals = Vec::new();
        proposals.extend(defence(mem, ctx.round, here));
        proposals.extend(escape(mem, ctx.round, here));
        proposals.extend(self.at_island(mem, ctx, here));
        proposals.extend(self.tour(mem, ctx, here));
        proposals
    }
}

impl Navigator {
    /// Work while moored: ask for the clue, wait after `Wait(n)`, then confirm once, then as a
    /// last resort ask until the clue is full. `None` for the sake of this ship means "leave": and
    /// then the tour takes over.
    fn at_island<T: Map>(&mut self, mem: &Memory<T>, ctx: &Context<'_>, here: Ci) -> Option<Proposal> {
        // reads memory
        let (state, round) = (&mem.state, ctx.round);
        let island = state.mooring.filter(|_| state.moored)?;
        if paused(mem, island, round) {
            return None;
        }
        let has_clue = mem.beliefs.has_clue(island);

        // Creates proposal for brain
        let proposal = |action, cost, reason| {
            Some(Proposal {
                action,
                rule: Rule::AtIsland,
                cost,
                reason,
            })
        };
        if let Some(wait) = state.wait.filter(|a| a.island == island) {
            let Some(left) = wait.ask_from_round.checked_sub(round).filter(|m| *m > 0) else {
                return proposal(Action::AskClue, 1, Reason::AskingClue { island });
            };
            // Casting off resets the wait (islandtrait, `leave_berth`): we leave only for something better.
            let alternative = best_new_island(mem, ctx, here, island);
            let leave = if has_clue {
                left > mem.tuning.confirm_wait_max && alternative.is_some_and(|cost| cost < left)
            } else {
                alternative.is_some_and(|cost| left > cost.saturating_mul(2))
            };
            if leave {
                return None;
            }
            return proposal(Action::Hold, left + 1, Reason::Waiting { island, left });
        }
        if !has_clue {
            return proposal(Action::AskClue, 1, Reason::AskingClue { island });
        }
        if !mem.beliefs.is_full(island) {
            let first_confirmation = self.confirmed.insert(island);
            // Last resort: no new island and T not solved yet, so we keep asking until the clue is full.
            let last_resort = mem.beliefs.n() > 1 && best_new_island(mem, ctx, here, island).is_none();
            if first_confirmation || last_resort {
                return proposal(Action::AskClue, 1, Reason::Confirm { island });
            }
        }
        None
    }

    /// The next island to visit: first those without a clue, then those not yet confirmed,
    /// then (as a last resort) those whose clue is not full. Cost = voyage + `Moor` +
    /// `AskClue` + estimated wait; the current target is kept unless another saves more than 2 rounds.
    fn tour<T: Map>(&mut self, mem: &Memory<T>, ctx: &Context<'_>, here: Ci) -> Option<Proposal> {
        let (sea_map, beliefs, state) = (&mem.sea_map, &mem.beliefs, &mem.state);
        let current = state.mooring.filter(|_| state.moored);
        let useful = |i: IslandId| Some(i) != current && !paused(mem, i, ctx.round);
        // considers the possible islands
        let mut candidates: Vec<IslandId> = sea_map
            .islands()
            .iter()
            .copied()
            .filter(|i| useful(*i) && !beliefs.has_clue(*i))
            .collect();
        if candidates.is_empty() {
            candidates = sea_map
                .islands()
                .iter()
                .copied()
                .filter(|i| useful(*i) && !beliefs.is_full(*i) && !self.confirmed.contains(i))
                .collect();
        }
        if candidates.is_empty() && beliefs.n() > 1 {
            candidates = sea_map
                .islands()
                .iter()
                .copied()
                .filter(|i| useful(*i) && !beliefs.is_full(*i))
                .collect();
        }
        // While moored we cannot `Moor` from here: so we look for another berth.
        let options: Vec<(u32, IslandId, Ci, u32)> = candidates
            .into_iter()
            .filter_map(|island| {
                let berths: Vec<Ci> = sea_map
                    .berths(island)
                    .iter()
                    .copied()
                    .filter(|a| current.is_none() || *a != here)
                    .collect();
                let (a, t) = ctx.arrivals.nearest(&berths)?;
                Some((
                    t.saturating_add(2).saturating_add(estimate_wait(mem, island)),
                    island,
                    a,
                    t,
                ))
            })
            .collect();
        let best = *options.iter().min_by_key(|(cost, island, ..)| (*cost, *island))?;
        let choice = match self.target.and_then(|o| options.iter().find(|c| c.1 == o)) {
            Some(old) if best.0.saturating_add(2) > old.0 => *old,
            _ => best,
        };
        let (cost, island, a, t) = choice;
        self.target = Some(island);
        // finally realizes what to do
        if t == 0 {
            return Some(Proposal {
                action: Action::Moor { island },
                rule: Rule::AtIsland,
                cost,
                reason: Reason::Mooring { island },
            });
        }
        Some(Proposal {
            action: towards(mem, ctx.arrivals, a)?,
            rule: Rule::IslandTour,
            cost,
            reason: Reason::ToIsland { island, round: t },
        })
    }
}

/// Leaves island when moored and was hit in the last round, unless one shooter cannot sink us
/// before the clue arrives.
fn defence<T: Map>(mem: &Memory<T>, round: Round, here: Ci) -> Option<Proposal> {
    let (state, params) = (&mem.state, mem.sea_map.params());
    // React to shots, not to nearby ships: a ship that is merely close does not necessarily fire (main §5.5).
    let hit = state.hit_by.is_some_and(|(_, r)| r.saturating_add(1) >= round);
    if !state.moored || !hit {
        return None;
    }
    let alert = params.bombard_range.saturating_add(mem.tuning.alert_extra);
    let threats: Vec<(ShipId, Cell)> = state
        .visible
        .iter()
        .copied()
        .filter(|(_, c)| c.distance(state.position) <= alert)
        .collect();
    let (rival, _) = *threats.iter().min_by_key(|(id, c)| (c.distance(state.position), *id))?;
    let shots = match params.bombard_damage {
        0 => u32::MAX,
        damage => state.hull.div_ceil(damage),
    };
    let left = match (state.mooring, state.wait) {
        (_, Some(wait)) => wait.ask_from_round.saturating_sub(round).saturating_add(1),
        (Some(island), None) if mem.beliefs.has_clue(island) => u32::MAX,
        _ => 1,
    };
    if threats.len() == 1 && left < shots {
        return None;
    }
    let cells: Vec<Cell> = threats.iter().map(|(_, c)| *c).collect();
    Some(Proposal {
        action: move_away(mem, round, here, &cells)?,
        rule: Rule::MooringDefence,
        cost: 1,
        reason: Reason::MooringDefence { rival },
    })
}

/// Sail away from whoever hit us in the last round, when not moored.
fn escape<T: Map>(mem: &Memory<T>, round: Round, here: Ci) -> Option<Proposal> {
    let state = &mem.state;
    let (shooter, when) = state.hit_by?;
    if state.moored || when.saturating_add(1) < round {
        return None;
    }
    let threats: Vec<Cell> = match state.sightings.get(&shooter) {
        Some(a) => vec![a.cell],
        None => state.visible.iter().map(|(_, c)| *c).collect(),
    };
    if threats.is_empty() {
        return None;
    }
    Some(Proposal {
        action: move_away(mem, round, here, &threats)?,
        rule: Rule::Escape,
        cost: 1,
        reason: Reason::Escape { from: Some(shooter) },
    })
}

/// The open, free, non-rock neighbour farthest from the threats; on a tie the one seen by
/// fewer threats, then the lowest index.
fn move_away<T: Map>(mem: &Memory<T>, round: Round, here: Ci, threats: &[Cell]) -> Option<Action> {
    let sea_map = &mem.sea_map;
    let view = sea_map.params().vision_range;
    DIRECTIONS
        .into_iter()
        .zip(sea_map.open_courses(round))
        .filter_map(|(d, is_open)| sea_map.neighbour(here, d).filter(|_| is_open))
        .filter(|v| !sea_map.is_rock(*v))
        .filter_map(|v| sea_map.cell(v).map(|c| (v, c)))
        .filter(|(_, c)| !mem.state.visible.iter().any(|(_, o)| o == c))
        .max_by_key(|(v, c)| {
            let distance = threats.iter().map(|m| m.distance(*c)).min().unwrap_or(u32::MAX);
            let hidden = threats
                .iter()
                .filter(|m| !visible(sea_map.map(), **m, *c, view))
                .count();
            (distance, hidden, Reverse(*v))
        })
        .map(|(_, to)| Action::Move { to })
}

/// Cost (voyage + `Moor` + `AskClue` + estimated wait) of the cheapest island without a clue,
/// leaving out `current` and the islands that already refused us.
fn best_new_island<T: Map>(mem: &Memory<T>, ctx: &Context<'_>, here: Ci, current: IslandId) -> Option<u32> {
    mem.sea_map
        .islands()
        .iter()
        .copied()
        .filter(|i| *i != current && !mem.beliefs.has_clue(*i))
        .filter(|i| mem.state.islands.get(i).is_none_or(|v| v.refusals == 0))
        .filter_map(|i| {
            let berths: Vec<Ci> = mem.sea_map.berths(i).iter().copied().filter(|a| *a != here).collect();
            let (_, t) = ctx.arrivals.nearest(&berths)?;
            Some(t.saturating_add(2).saturating_add(estimate_wait(mem, i)))
        })
        .min()
}

/// True if the island refused us and we should not try it again yet.
fn paused<T: Map>(mem: &Memory<T>, island: IslandId, round: Round) -> bool {
    mem.state.islands.get(&island).is_some_and(|v| round < v.retry_from)
}

/// Expected waiting rounds at an island: the last wait seen there, else the average of the
/// first waits seen at the other islands, else `round_cap / (4 × islands)`.
fn estimate_wait<T: Map>(mem: &Memory<T>, island: IslandId) -> u32 {
    let seen = &mem.state.islands;
    if let Some(n) = seen.get(&island).and_then(|v| v.waits.last()) {
        return *n;
    }
    let firsts: Vec<u32> = seen
        .iter()
        .filter(|(i, _)| **i != island)
        .filter_map(|(_, v)| v.waits.first().copied())
        .collect();
    if let Ok(k) = u32::try_from(firsts.len())
        && k > 0
    {
        return firsts.iter().fold(0u32, |s, n| s.saturating_add(*n)) / k;
    }
    let params = mem.sea_map.params();
    params.round_cap / (4 * u32::from(params.island_count.max(1)))
}
