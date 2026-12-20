//! The kernel's tests, compiled as one test crate: one binary to link instead of one per file.
//! `custom_admin.rs` keeps a binary of its own (its admin replacement holds for the whole process),
//! and `modules.rs` holds the installed modules' tests.

#![allow(clippy::unwrap_used)]

mod api;
mod audit_translations;
mod auth;
mod demo;
mod deployment;
mod doctor;
mod document;
mod operations;
mod platform;
mod realtime;
mod security;
mod services;
mod sessions;
mod showcase;
mod turnstile;
mod two_factor;
