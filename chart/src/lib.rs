//! Our Chart implementation
#![deny(unsafe_code)]
#![deny(clippy::pedantic)]

pub mod generation;

mod apply;
mod chart;
mod group_roster;
mod roster;
mod round;
mod rules;
mod state;
mod table;
mod views;

#[cfg(test)]
mod tests;

pub use chart::{Chart, ValidatedAction};
pub use group_roster::GroupRoster;
pub use roster::{BasicIsland, BasicRoster, IslandBuilder, Roster, boxed};
