//! The brain: connects lookout, crew, captain, guard and logbook

use std::collections::BTreeSet;

use crate::bridge::guard;
use crate::bridge::stopwatch::Stopwatch;
use crate::compute::routes::arrivals;
use crate::crew::captain::Captain;
use crate::crew::{Context, Crew, Proposal};
use crate::logbook::Logbook;
use crate::lookout;
use crate::memory::{Memory, ShipWelcome};
use crate::tuning::Tuning;
use common::geometry::Map;
use common::messages::harness_prelude::{Action, Delivered, EndReason, Outcome};
use common::shared::Round;
use common::views::{Event, Rejection, ShipView};

/// The ship's decision engine.
pub struct Brain<T: Map> {
    /// Everything the ship knows
    pub mem: Memory<T>,
    /// Crew members proposing actions
    pub crew: Crew,
    /// Puts the proposals in line
    pub captain: Captain,
    /// Writes one line per round, plus warnings and the end of the game
    pub logbook: Logbook,
}

impl<T: Map> Brain<T> {
    /// Builds the brain from the `Welcome` content.
    #[must_use]
    pub fn new(welcome: ShipWelcome<T>, tuning: Tuning) -> Self {
        let mem = Memory::new(welcome, tuning);
        let logbook = Logbook::new(mem.sea_map.me());
        logbook.welcome(&mem);
        Self {
            mem,
            crew: Crew::default(),
            captain: Captain::new(),
            logbook,
        }
    }

    /// Decides the action of the round: always a legal-looking action, `Hold` when in doubt.
    pub fn decide(&mut self, round: Round, view: &ShipView, stopwatch: &Stopwatch) -> Action {
        let span_round = logging::ShipRound::new(self.mem.sea_map.me(), round);
        let _span = span_round.enter();

        lookout::on_round_open(&mut self.mem, round, view);
        if self.mem.state.sunk {
            return Action::Hold;
        }
        let Some(here) = self.mem.here() else {
            return Action::Hold;
        };
        if stopwatch.expired() {
            return Action::Hold;
        }

        // the cells of the ships we see cannot be entered with the first move
        let forbidden: BTreeSet<_> = self
            .mem
            .state
            .visible
            .iter()
            .filter_map(|(_, c)| self.mem.sea_map.index(*c))
            .collect();
        let routes = arrivals(
            &self.mem.sea_map,
            here,
            round,
            self.mem.horizon(),
            &forbidden,
            !self.mem.tuning.rocks_forbidden,
        );
        let ctx = Context {
            round,
            arrivals: &routes,
            stopwatch,
        };
        let proposals = self.crew.propose(&self.mem, &ctx);
        let ordered = self.captain.order(self.mem.sea_map.map(), proposals);

        let action = self.first_legal(round, &ordered);
        // the only write to the memory outside the lookout
        self.mem.state.last_action = Some(action);
        action
    }

    /// The first proposal the guard accepts, in the captain's order; the discarded ones go to
    /// the logbook. `Hold` if the guard discards them all.
    fn first_legal(&self, round: Round, ordered: &[Proposal]) -> Action {
        for proposal in ordered {
            match guard::check(&self.mem, proposal.action) {
                Ok(()) => {
                    self.logbook.decision(&self.mem, round, proposal);
                    return proposal.action;
                }
                Err(discard) => self.logbook.discard(round, proposal, discard),
            }
        }
        Action::Hold
    }

    /// Updates memory and logbook with the round results.
    pub fn record_result(&mut self, round: Round, events: &[Event], mail: &[Delivered], rejection: Option<Rejection>) {
        if round != self.mem.state.round {
            self.logbook
                .warning(round, "round result for a round that is not the current one");
        }
        lookout::on_round_result(&mut self.mem, round, events, mail, rejection);
        self.logbook.result(&self.mem, round, events, mail, rejection);
    }

    /// Writes log of a failed submission
    pub fn send_failed(&self, round: Round) {
        self.logbook.warning(round, "the submission could not be sent");
    }

    /// Logs the end of the game
    pub fn game_over(&self, round: Round, reason: EndReason, outcome: Option<&Outcome>) {
        self.logbook.end(round, reason, outcome);
    }
}
