//! The site: the kernel plus the modules listed in `cms.modules.json`. build.rs turns that list
//! into the registry below, which [`configure`] hands the kernel before the application starts.
//! Everything else (models, handlers, support, …) is the kernel's, re-exported so the site, its
//! tests and `#[laravel::test]` reach it as `app::…`.

use laravel::Application;
use laravel::foundation::ApplicationBuilder;

pub use cms_kernel::*;

// Written by build.rs: `modules` (the kernel's module API plus each installed module), `INSTALLED`,
// `MANIFESTS`, `PAGES` and `migrations()`.
include!(concat!(env!("OUT_DIR"), "/modules.rs"));

/// The kernel with this site's modules.
pub fn configure() -> ApplicationBuilder {
    modules::install(modules::Registry {
        modules: INSTALLED,
        manifests: MANIFESTS,
        pages: PAGES,
    });
    cms_kernel::configure().with_migrations(migrations())
}

pub fn create() -> Application {
    configure().create()
}

/// The kernel's test helpers, with the site's modules installed in every test application.
pub mod testing {
    use laravel::Application;
    use laravel::foundation::ApplicationBuilder;

    pub use cms_kernel::testing::*;

    /// A fresh application for a test (what `#[laravel::test]` calls).
    pub fn create() -> Application {
        configure().create()
    }

    pub fn configure() -> ApplicationBuilder {
        for_testing(crate::configure())
    }

    /// A test application with the module `name` switched on or off through `<NAME>_ENABLED`.
    pub fn with_module(name: &str, enabled: bool) -> ApplicationBuilder {
        configure().with_env(format!("{}_ENABLED", name.to_uppercase()), enabled.to_string())
    }
}
