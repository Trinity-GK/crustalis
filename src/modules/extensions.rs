//! How modules hook into each other. A module that offers hooks defines a trait for them, such as
//! the pages module's `PageHooks`; a module that uses them registers itself in
//! [`Module::extend`](super::Module::extend), and the offering module asks [`hooks`] for every
//! registered implementation:
//!
//! ```ignore
//! impl Module for Reviews {
//!     fn extend(&'static self, extensions: &mut Extensions) {
//!         extensions.add::<dyn PageHooks>(self);
//!     }
//! }
//!
//! for (module, hooks) in modules::hooks::<dyn PageHooks>(&modules::enabled(&config)) { … }
//! ```

use std::any::{Any, TypeId};
use std::sync::OnceLock;

use super::Module;

/// The hooks one module registers, by trait.
#[derive(Default)]
pub struct Extensions {
    hooks: Vec<(TypeId, Box<dyn Any + Send + Sync>)>,
}

impl Extensions {
    /// Registers `hooks` as the module's implementation of `T`, a trait object type such as
    /// `dyn PageHooks`.
    pub fn add<T: ?Sized + Sync + 'static>(&mut self, hooks: &'static T) {
        self.hooks.push((TypeId::of::<&'static T>(), Box::new(hooks)));
    }

    pub(super) fn has<T: ?Sized + 'static>(&self) -> bool {
        self.get::<T>().is_some()
    }

    pub(super) fn get<T: ?Sized + 'static>(&self) -> Option<&'static T> {
        self.hooks
            .iter()
            .find_map(|(_, hooks)| hooks.downcast_ref::<&'static T>())
            .copied()
    }
}

static REGISTERED: OnceLock<Vec<(&'static str, Extensions)>> = OnceLock::new();

/// Asks every installed module for its hooks, once.
pub(super) fn register(modules: &[&'static dyn Module]) {
    let _ = REGISTERED.set(
        modules
            .iter()
            .map(|module| {
                let mut extensions = Extensions::default();
                module.extend(&mut extensions);
                super::hooks::fill_in(*module, &mut extensions);
                (module.name(), extensions)
            })
            .collect(),
    );
}

/// The `T` hooks of those of `modules` that register them, in the same order, with each module's name.
pub fn hooks<T: ?Sized + 'static>(modules: &[&'static dyn Module]) -> Vec<(&'static str, &'static T)> {
    let registered = REGISTERED.get().map(Vec::as_slice).unwrap_or_default();
    modules
        .iter()
        .filter_map(|module| {
            let (name, extensions) = registered.iter().find(|(name, _)| *name == module.name())?;
            extensions.get::<T>().map(|hooks| (*name, hooks))
        })
        .collect()
}
