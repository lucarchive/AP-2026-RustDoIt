//! Routes in time with the wind

use std::collections::BTreeSet;

use common::geometry::Map;
use common::shared::Round;

use common::messages::messages::info_types::Action;

use crate::memory::sea_map::{Ci, DIRECTIONS, SeaMap};

/// First step of a route
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Move to this cell
    Go(Ci),
    /// Wait for the wind
    Wait,
    /// Already there
    Arrived,
}

/// Search result from a start cell
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrivals {
    from: Ci,
    round0: Round,
    time: Vec<Option<u32>>,
    parent: Vec<Option<(Ci, u32)>>,
}

/// Earliest round to reach each cell
#[must_use]
pub fn arrivals<T: Map>(
    sea_map: &SeaMap<T>,
    from: Ci,
    round0: Round,
    horizon: u32,
    forbidden: &BTreeSet<Ci>,
    rocks_ok: bool,
) -> Arrivals {
    let n = sea_map.water_count();
    let mut time: Vec<Option<u32>> = vec![None; n];
    let mut parent: Vec<Option<(Ci, u32)>> = vec![None; n];
    if let Some(t) = time.get_mut(from) {
        *t = Some(0);
    }
    let free =
        |time: &[Option<u32>], v: Ci| time.get(v).copied().flatten().is_none() && (rocks_ok || !sea_map.is_rock(v));
    // keep cells that can still expand
    let mut active = vec![from];
    let mut reached = 1;
    for t in 0..horizon {
        if reached >= n || active.is_empty() {
            break;
        }
        let open_courses = sea_map.open_courses(round0.saturating_add(t));
        let mut fresh = Vec::new();
        for &c in &active {
            for (d, is_open) in DIRECTIONS.into_iter().zip(open_courses) {
                let Some(v) = sea_map.neighbour(c, d).filter(|_| is_open) else {
                    continue;
                };
                if !free(&time, v) || (t == 0 && forbidden.contains(&v)) {
                    continue;
                }
                if let (Some(tv), Some(pv)) = (time.get_mut(v), parent.get_mut(v)) {
                    *tv = Some(t + 1);
                    *pv = Some((c, t));
                    fresh.push(v);
                }
            }
        }
        reached += fresh.len();
        active.extend(fresh);
        active.retain(|&c| {
            DIRECTIONS
                .into_iter()
                .any(|d| sea_map.neighbour(c, d).is_some_and(|v| free(&time, v)))
        });
    }
    Arrivals {
        from,
        round0,
        time,
        parent,
    }
}

impl Step {
    /// Action for this step
    #[must_use]
    pub fn action<T: Map>(self, sea_map: &SeaMap<T>) -> Option<Action> {
        match self {
            Step::Go(v) => sea_map.cell(v).map(|to| Action::Move { to }),
            Step::Wait => Some(Action::Hold),
            Step::Arrived => None,
        }
    }
}

impl Arrivals {
    /// Start cell
    #[must_use]
    pub fn start(&self) -> Ci {
        self.from
    }

    /// Start round
    #[must_use]
    pub fn round0(&self) -> Round {
        self.round0
    }

    /// Rounds to reach a cell
    #[must_use]
    pub fn time(&self, a: Ci) -> Option<u32> {
        self.time.get(a).copied().flatten()
    }

    /// First step towards a cell
    #[must_use]
    pub fn first_step(&self, a: Ci) -> Option<Step> {
        if a == self.from {
            return Some(Step::Arrived);
        }
        let (v, t) = self.first_link(a)?;
        Some(if t == 0 { Step::Go(v) } else { Step::Wait })
    }

    /// First cells of the route
    #[must_use]
    pub fn route_start(&self, a: Ci, n: usize) -> Vec<Ci> {
        let mut cells = Vec::new();
        let mut cur = a;
        for _ in 0..self.parent.len() {
            if cur == self.from {
                break;
            }
            cells.push(cur);
            match self.parent.get(cur).copied().flatten() {
                Some((p, _)) => cur = p,
                None => return Vec::new(),
            }
        }
        cells.reverse();
        cells.truncate(n);
        cells
    }

    /// First link of the route
    fn first_link(&self, a: Ci) -> Option<(Ci, u32)> {
        let mut cur = a;
        for _ in 0..self.parent.len() {
            let (p, t) = self.parent.get(cur).copied().flatten()?;
            if p == self.from {
                return Some((cur, t));
            }
            cur = p;
        }
        None
    }

    /// Closest cell of a set
    #[must_use]
    pub fn nearest(&self, set: &[Ci]) -> Option<(Ci, u32)> {
        set.iter()
            .filter_map(|c| self.time(*c).map(|t| (*c, t)))
            .min_by_key(|(c, t)| (*t, *c))
    }
}
