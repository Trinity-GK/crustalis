//! The media library: what modules add to it, through [`MediaHooks`]. A module implements the trait
//! and registers it in [`Module::extend`](cms_kernel::modules::Module::extend):
//!
//! ```ignore
//! impl Module for Reviews {
//!     fn extend(&'static self, extensions: &mut Extensions) {
//!         extensions.add::<dyn MediaHooks>(self);
//!     }
//! }
//!
//! impl MediaHooks for Reviews {
//!     fn media_uses(&self) -> MediaUsesFuture<'_> { … }
//! }
//! ```
//!
//! A module that implements them depends on the media module (`cms-module-media`) and lists
//! `"requires": ["media"]` in its manifest.

use std::future::Future;
use std::pin::Pin;

use cms_kernel::modules::{Module, hooks};

pub use crate::support::image_providers::{CropPixels, ImageProvider, Resize};
pub use crate::support::media_usage::MediaUse;

/// What [`MediaHooks::media_uses`] returns.
pub type MediaUsesFuture<'a> = Pin<Box<dyn Future<Output = laravel::Result<Vec<MediaUse>>> + Send + 'a>>;

/// What a module adds to the media library. Both methods have defaults, so a module implements
/// only what it uses.
pub trait MediaHooks: Sync {
    /// Places on this site that use media-library files, for the library's "Used in" and its
    /// unused filter (`support::media_usage`). Only asked while the module is on.
    fn media_uses(&self) -> MediaUsesFuture<'_> {
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Image services the module adds, chosen with `IMAGE_PROVIDER` by name (docs/features/
    /// responsive-images.md). They work while the module is installed, whatever its own switch says.
    fn image_providers(&self) -> &'static [&'static dyn ImageProvider] {
        &[]
    }
}

/// The [`MediaHooks`] of those of `modules` that register them, with each module's name.
pub fn of(modules: &[&'static dyn Module]) -> Vec<(&'static str, &'static dyn MediaHooks)> {
    hooks::<dyn MediaHooks>(modules)
}
