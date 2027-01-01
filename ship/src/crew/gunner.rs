//! The gunner: only shots that surely sink

use std::collections::BTreeMap;

use common::geometry::{Cell, Map};
use common::messages::harness_prelude::Action;
use common::shared::ShipId;

use crate::bridge::guard;
use crate::crew::{Context, Pirate, Proposal, Reason, Rule};
use crate::memory::Memory;

/// Shoots only if one shot sinks the target, and only while we wait at an island
#[derive(Debug, Default)]
pub struct Gunner {
    /// where we saw each ship last round
    last_seen: BTreeMap<ShipId, Cell>,
}

impl<T: Map> Pirate<T> for Gunner {
    fn name(&self) -> &'static str {
        "Gunner"
    }

    fn propose(&mut self, mem: &Memory<T>, ctx: &Context<'_>) -> Vec<Proposal> {
        let state = &mem.state;
        let damage = mem.sea_map.params().bombard_damage;

        let mut waiting = false;
        if let Some(wait) = state.wait {
            waiting = state.moored && wait.ask_from_round > ctx.round;
        }

        let mut target: Option<ShipId> = None;
        let mut target_hull = 0;

        if waiting {
            for &(ship, cell) in &state.visible {
                if state.ally == Some(ship) {
                    continue;
                }
                // we shoot only if we know the hull
                let Some(&hull) = state.rival_hulls.get(&ship) else {
                    continue;
                };
                if hull > damage {
                    continue;
                }
                // it has to be still, or the shot can miss
                if self.last_seen.get(&ship) != Some(&cell) {
                    continue;
                }
                if guard::check(mem, Action::Bombard { target: ship }).is_err() {
                    continue;
                }
                let better = match target {
                    None => true,
                    Some(old) => hull < target_hull || (hull == target_hull && ship < old),
                };
                if better {
                    target = Some(ship);
                    target_hull = hull;
                }
            }
        }

        self.last_seen.clear();
        for &(ship, cell) in &state.visible {
            self.last_seen.insert(ship, cell);
        }

        let mut proposals = Vec::new();
        if let Some(ship) = target {
            proposals.push(Proposal {
                action: Action::Bombard { target: ship },
                rule: Rule::SureShot,
                cost: 1,
                reason: Reason::SureShot {
                    target: ship,
                    hull: target_hull,
                },
            });
        }
        proposals
    }
}
