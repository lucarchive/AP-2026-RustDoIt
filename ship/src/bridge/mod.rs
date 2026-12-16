//! The bridge: talks to the Admiralty.

pub mod guard;
pub mod stopwatch;

use crate::tuning::Tuning;
use common::geometry::Map;
use common::messages::harness_prelude::ShipChannelManager;

/// The ship's logic loop for the game
pub fn sail<T: Map + Clone + PartialEq + Send>(_channels: &ShipChannelManager<T>, _tuning: &Tuning) {

    // starts the brain
    //let mut brain: Option<Brain<T>> = None;
}
