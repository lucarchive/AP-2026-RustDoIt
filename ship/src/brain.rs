//! The brain: connects lookout, crew, captain, guard and logbook

use common::geometry::Map;
use common::messages::harness_prelude::Action;

/// The ship's decision engine.
pub struct Brain<T: Map> {
    map: T,
}

impl<T: Map> Brain<T> {
    /// constructor
    pub fn new(map: T) -> Self {
        Self { map }
    }

    /// decides next move for the ship
    pub fn decide(&mut self) -> Action {
        if self.map.corners().is_empty() {
            return Action::Hold;
        }
        Action::Hold
    }
}
