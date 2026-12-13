pub mod admin;
mod app;
pub mod config;
mod console;
pub mod events;
pub mod http;
pub mod listeners;
pub mod mail;
pub mod models;
pub mod modules;
pub mod notices;
pub mod pages;
pub mod routes;
#[path = "../database/seeders/mod.rs"]
pub mod seeders;
pub mod support;
pub mod testing;
pub mod tools;

pub use app::{configure, create};

/// The repository root. The kernel's package sits in crates/cms-kernel, but its sources, migrations
/// and resources are still at the root while features move out into modules.
pub const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
