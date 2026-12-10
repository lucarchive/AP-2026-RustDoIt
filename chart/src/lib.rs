//! Our Chart implementation
#![deny(unsafe_code)]
#![deny(clippy::pedantic)]

pub mod generation;
// delete after the wg merges the conformance branch
pub mod wg;

mod state;
mod table;
