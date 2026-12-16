//! Our Chart implementationhttps://github.com/lucarchive/AP-2026-RustDoIt/pull/36/conflict?name=chart%252Fsrc%252Flib.rs&ancestor_oid=ad422d0bb8219a3992895225438b0086e62ca062&base_oid=7ab4f07953c030ef45d7029195d97691143a35d0&head_oid=3992c581bf4492ee79f9584c73edf3373ebe8e3f
#![deny(unsafe_code)]
#![deny(clippy::pedantic)]

pub mod generation;

mod apply;
mod chart;
mod roster;
mod round;
mod rules;
mod state;
mod table;
mod views;

#[cfg(test)]
mod tests;

pub use chart::{Chart, ValidatedAction};
pub use roster::{BasicIsland, BasicRoster, IslandBuilder, Roster, boxed};
