//! Our Chart implementation
#![deny(unsafe_code)]
#![deny(clippy::pedantic)]

pub mod generation;
// delete after the wg merges the conformance branch
pub mod wg;

mod chart;
mod roster;
mod state;
mod table;

pub use chart::{Chart, ValidatedAction};
pub use roster::{BasicIsland, BasicRoster, IslandBuilder, Roster, boxed};
