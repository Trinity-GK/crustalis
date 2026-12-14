//! The pages module: the site's pages, posts, tags and content types, and the admin's editors.

mod ai_tools;
#[cfg(module = "admin")]
mod approvals;
mod caching;
#[cfg(module = "admin")]
mod content_checks;
mod content_model;
#[cfg(module = "admin")]
mod editing_locks;
#[cfg(module = "admin")]
mod editor_api;
#[cfg(module = "admin")]
mod editor_roles;
#[cfg(module = "admin")]
mod field_types;
mod globals;
mod languages;
mod live_updates;
#[cfg(module = "admin")]
mod live_validation;
#[cfg(module = "admin")]
mod media_usage;
mod multi_site;
mod page_screens;
mod page_seo;
mod posts;
mod responsive_images;
mod seeding;
mod seo;
mod tags;
mod trash_and_revisions;
mod upgrades;
