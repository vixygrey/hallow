//! Hallow's engine. The Rust port is in progress; until `setup.sh` switches
//! to it (#137), the Python version remains the shipped rite.

pub mod archives;
pub mod bind;
pub mod catalog;
pub mod cli;
pub mod completion;
pub mod console;
pub mod diff;
pub mod difflib;
pub mod embedded;
pub mod env;
pub mod fetch;
pub mod files;
pub mod managers;
pub mod plan;
pub mod prompts;
pub mod pyfmt;
pub mod report;
pub mod rite;
pub mod runner;
pub mod theme;

// The build script's data rules, compiled into the tests so the cases that
// fail a build are tested like any other code.
#[cfg(test)]
#[path = "../build/data.rs"]
mod build_data;
