//! The tests of every installed module (`modules/<name>/tests/mod.rs`), compiled as one test crate.
//! build.rs writes the list from cms.modules.json, so a removed module's tests go with it.

#![allow(clippy::unwrap_used)]

include!(concat!(env!("OUT_DIR"), "/module_tests.rs"));
