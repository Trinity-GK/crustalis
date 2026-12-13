//! What visitors' browsers report with `navigator.sendBeacon`: goals reached and Web Vitals. Both
//! come without a CSRF token, are counted only for visitors that page views count, and answer 204
//! whether or not they counted, so a page learns nothing from them.

pub mod goals;
pub mod vitals;

/// The largest beacon body read.
pub const MOST_BYTES: usize = 4 * 1024;
