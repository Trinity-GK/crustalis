//! Pages: what modules add to them, through [`PageHooks`]. A module implements the trait and
//! registers it in [`Module::extend`](cms_kernel::modules::Module::extend):
//!
//! ```ignore
//! impl Module for Reviews {
//!     fn extend(&'static self, extensions: &mut Extensions) {
//!         extensions.add::<dyn PageHooks>(self);
//!     }
//! }
//!
//! impl PageHooks for Reviews {
//!     fn blocks(&self) -> &'static [Block] { … }
//! }
//! ```
//!
//! A module that implements them depends on the pages module (`cms-module-pages`) and lists
//! `"requires": ["pages"]` in its manifest.

pub mod fields;

use std::future::Future;
use std::pin::Pin;
use std::sync::OnceLock;

use laravel::time::Timestamp;
use serde_json::{Map, Value};

use crate::models::{LocalizedPage, Page};
use crate::support::addresses::LanguageAddresses;
use crate::support::content_types::ContentType;
use crate::support::slugs::SlugRules;
use cms_kernel::models::User;
use cms_kernel::modules::settings::Setting;
use cms_kernel::modules::{Module, SectionFuture, Task, enabled, hooks, installed, running};

pub use crate::support::blocks::{Block, BlockInput, BlockType, Fields};
pub use crate::support::content_checks::{Content, Problem};

/// A live page above this one, for the breadcrumb trail.
#[derive(Clone, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export, rename = "PageCrumb")]
pub struct Crumb {
    pub title: String,
    pub url: String,
}

/// What a module adds to pages. Every method has a default, so a module implements only what it
/// uses. Only a switched-on module's hooks are asked, except where a method says otherwise.
pub trait PageHooks: Sync {
    /// The data for the module's panel in the page and entry editors, which its
    /// `resources/js/admin/EditorPanel.vue` gets as its `data` prop, with the page's id as
    /// `page-id`. `None` leaves it off that page. Check permissions here.
    fn editor_panel<'a>(&'a self, _page: &'a Page, _user: &'a User) -> SectionFuture<'a> {
        Box::pin(async { Ok(None) })
    }

    /// A share image (`og:image`) the module draws for `page`, a live page with no image of its
    /// own, as a path or URL. The first switched-on module that answers wins; with none, such
    /// pages get the site's (`Module::share_image`), if a module draws one.
    fn share_image(&self, _page: &LocalizedPage) -> Option<String> {
        None
    }

    /// Adds to the head of the home page (`page` is `None`) or of a live page, whose `trail` is the
    /// pages above it: structured data for search results, say. Not asked for drafts staff preview.
    fn describe_page<'a>(&'a self, _page: Option<&'a LocalizedPage>, _trail: &'a [Crumb]) -> Task<'a> {
        Box::pin(async { Ok(()) })
    }

    /// Blocks authors write in page bodies as fenced blocks, like the core's `hero`. Each kind is
    /// lowercase letters, digits, `_` and `-`, and may not reuse a core or another module's kind.
    /// The HTML goes through the page sanitizer; see [`Block`].
    fn blocks(&self) -> &'static [Block] {
        &[]
    }

    /// The HTML of a block known only while the application runs, such as a plugin's, for a fence
    /// named `kind`; `None` when the module has no such block. Core and [`blocks`](Self::blocks)
    /// kinds win. The HTML goes through the page sanitizer.
    fn block_now(&self, _kind: &str, _source: &str) -> Option<String> {
        None
    }

    /// How the admin's visual editor offers the module's [`blocks`](Self::blocks): a menu name, an
    /// icon and a form per block. A block left out is still offered, edited as its fence's text.
    fn block_types(&self) -> Vec<BlockType> {
        Vec::new()
    }

    /// Like [`block_types`](Self::block_types), for the [`block_now`](Self::block_now) blocks known
    /// only while running.
    fn block_types_now(&self) -> Vec<BlockType> {
        Vec::new()
    }

    /// Whether `kind` is one of the module's [`block_now`](Self::block_now) blocks. Asked for every
    /// fence that isn't a core or module block, so answer from memory; by default it renders the
    /// block with no lines to find out.
    fn is_block_now(&self, kind: &str) -> bool {
        self.block_now(kind, "").is_some()
    }

    /// Extra fields on every page, edited in a section of the page form under the module's name
    /// and read with [`fields::of`]. The same kinds and keys as [`Module::settings`](cms_kernel::modules::Module::settings).
    fn page_fields(&self) -> &'static [Setting] {
        &[]
    }

    /// Groups of page fields added while the application runs, such as each plugin's: a name that
    /// is stored and read like a module's (it mustn't be one), the form section's title, and the
    /// fields. Asked whenever the page form, a save or the site needs them.
    fn page_fields_now(&self) -> Vec<fields::Group> {
        Vec::new()
    }

    /// The data for the module's section under `page` on the site, which the module's
    /// `resources/js/site/PageSection.vue` gets as its `data` prop (comments, for example). `None`
    /// leaves it off that page. Asked on every view of a live page and never cached; the section
    /// reads who's signed in from the shared props.
    fn page_section<'a>(&'a self, _page: &'a Page) -> SectionFuture<'a> {
        Box::pin(async { Ok(None) })
    }

    /// Problems in a page or entry before it's published, listed in the editor's Checks panel with
    /// the core's (see `support::content_checks`). `content.html` is the body as the site renders
    /// it; put the module's message and hint in its `lang/<locale>/server.json`.
    fn content_checks(&self, _content: &Content) -> Vec<Problem> {
        Vec::new()
    }

    /// Content types the module adds (docs/content-types.md). Each is stored as pages are, gets an
    /// admin list and editor at `/admin/content/{key}` and a sidebar entry for people who may view
    /// it, and is served on the site at `/{prefix}`, `/{prefix}/{slug}` and
    /// `/{locale}/{prefix}/{slug}`.
    fn content_types(&self) -> &'static [ContentType] {
        &[]
    }

    /// Whether the module serves the site's home page. The core then leaves `/` out, and the module
    /// adds it in [`Module::routes`](cms_kernel::modules::Module::routes) where `role.serves_site()`. Only one enabled module should.
    fn serves_home(&self) -> bool {
        false
    }

    /// How addresses name languages: a prefix for the default language too, or other names than
    /// the codes (`support::addresses`). Read whenever an address is built or served, so it must be
    /// the same in every process: take it from configuration, not the database. The first
    /// switched-on module that answers wins.
    fn language_addresses(&self) -> Option<LanguageAddresses> {
        None
    }

    /// The rules for slugs made from titles (`support::slugs`). The first switched-on module that
    /// answers wins.
    fn slug_rules(&self) -> SlugRulesFuture<'_> {
        Box::pin(async { Ok(None) })
    }

    /// How `user` joins a session where several people edit `page` at once, for the page editor,
    /// which then shows the module's `resources/js/admin/EditingSession.vue` with this as its
    /// `data` instead of claiming the page's lock. `None` leaves the page on the lock. The first
    /// switched-on module that answers wins.
    fn editing_session<'a>(&'a self, _page: &'a Page, _user: &'a User) -> SectionFuture<'a> {
        Box::pin(async { Ok(None) })
    }

    /// Asked before a save from the editor that names a session (`save.session`): refuse it with a
    /// validation error, or give the version (`updated_at`) it's checked against in place of the
    /// form's. Only the module whose session it is answers.
    fn session_saving<'a>(&'a self, _page: &'a Page, _user: &'a User, _save: &'a SessionSave) -> VersionFuture<'a> {
        Box::pin(async { Ok(None) })
    }

    /// Told after a save that named a session went through: `proposed` when it waits for approval.
    fn session_saved<'a>(
        &'a self,
        _page: &'a Page,
        _user: &'a User,
        _save: &'a SessionSave,
        _proposed: bool,
    ) -> Task<'a> {
        Box::pin(async { Ok(()) })
    }
}

pub type SlugRulesFuture<'a> = Pin<Box<dyn Future<Output = laravel::Result<Option<SlugRules>>> + Send + 'a>>;
pub type VersionFuture<'a> = Pin<Box<dyn Future<Output = laravel::Result<Option<Timestamp>>> + Send + 'a>>;

/// A save from the page editor that names the editing session it comes from
/// ([`PageHooks::editing_session`]).
#[derive(Debug, Clone)]
pub struct SessionSave {
    pub session: u64,
    /// The page will be published after the save: it is, or it's being published.
    pub goes_live: bool,
    /// The person was warned by the session (see [`PageHooks::session_saving`]) and saves anyway.
    pub publish_anyway: bool,
}

/// How `user` joins `page`'s editing session, as `{ module, data }`, if a switched-on module
/// shares it ([`PageHooks::editing_session`]).
pub async fn editing_session(page: &Page, user: &User) -> laravel::Result<Option<Value>> {
    for (module, hooks) in of(&enabled(&laravel::config())) {
        if let Some(data) = hooks.editing_session(page, user).await? {
            return Ok(Some(serde_json::json!({ "module": module, "data": data })));
        }
    }
    Ok(None)
}

/// The version a save from a session is checked against, after the module whose session it is had
/// its say ([`PageHooks::session_saving`]).
pub async fn session_saving(page: &Page, user: &User, save: &SessionSave) -> laravel::Result<Option<Timestamp>> {
    for (_, hooks) in of(&enabled(&laravel::config())) {
        if let Some(version) = hooks.session_saving(page, user, save).await? {
            return Ok(Some(version));
        }
    }
    Ok(None)
}

/// Tells the switched-on modules a save from a session went through ([`PageHooks::session_saved`]).
pub async fn session_saved(page: &Page, user: &User, save: &SessionSave, proposed: bool) -> laravel::Result<()> {
    for (_, hooks) in of(&enabled(&laravel::config())) {
        hooks.session_saved(page, user, save, proposed).await?;
    }
    Ok(())
}

/// The [`PageHooks`] of those of `modules` that register them, with each module's name.
pub fn of(modules: &[&'static dyn Module]) -> Vec<(&'static str, &'static dyn PageHooks)> {
    hooks::<dyn PageHooks>(modules)
}

/// What the enabled modules' [`PageHooks::content_checks`] find in a page or entry.
pub fn content_problems(content: &Content, config: &laravel::config::Config) -> Vec<Problem> {
    of(&enabled(config))
        .into_iter()
        .flat_map(|(_, hooks)| hooks.content_checks(content))
        .collect()
}

/// The module block whose fence is named `kind`, if an installed module adds one.
pub fn block(kind: &str) -> Option<&'static Block> {
    declared_blocks()
        .iter()
        .find(|(_, block)| block.kind == kind)
        .map(|(_, block)| block)
}

/// The classes module blocks may keep, per element, for the sanitizer.
pub fn block_classes() -> &'static [(&'static str, Vec<&'static str>)] {
    static CLASSES: OnceLock<Vec<(&'static str, Vec<&'static str>)>> = OnceLock::new();
    CLASSES.get_or_init(|| {
        let mut classes: Vec<(&'static str, Vec<&'static str>)> = Vec::new();
        for (module, block) in declared_blocks() {
            for &(element, names) in block.classes {
                let prefix = format!("{module}-");
                let names = names.iter().copied().filter(|name| {
                    let valid = name.starts_with(&prefix);
                    if !valid {
                        tracing::warn!(
                            module,
                            class = name,
                            "a module block class must start with `<module>-`; ignored"
                        );
                    }
                    valid
                });
                match classes.iter_mut().find(|(name, _)| *name == element) {
                    Some((_, list)) => list.extend(names),
                    None => classes.push((element, names.collect())),
                }
            }
        }
        classes
    })
}
/// The attribute prefixes module blocks may keep, for the sanitizer: `data-<module>-` for each
/// module with blocks, so a block can carry what its module's script on the site reads.
pub fn block_attribute_prefixes() -> &'static [&'static str] {
    static PREFIXES: OnceLock<Vec<&'static str>> = OnceLock::new();
    PREFIXES.get_or_init(|| {
        let mut prefixes: Vec<&'static str> = Vec::new();
        for (module, _) in declared_blocks() {
            let prefix: &'static str = Box::leak(format!("data-{module}-").into_boxed_str());
            if !prefixes.contains(&prefix) {
                prefixes.push(prefix);
            }
        }
        prefixes
    })
}

fn declared_blocks() -> &'static [(&'static str, Block)] {
    static BLOCKS: OnceLock<Vec<(&'static str, Block)>> = OnceLock::new();
    BLOCKS.get_or_init(|| collect_blocks(&of(installed())))
}

fn collect_blocks(modules: &[(&'static str, &dyn PageHooks)]) -> Vec<(&'static str, Block)> {
    let mut declared: Vec<(&'static str, Block)> = Vec::new();
    for &(module, hooks) in modules {
        for block in hooks.blocks() {
            let valid = !block.kind.is_empty()
                && block
                    .kind
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
                && !crate::support::blocks::KINDS.contains(&block.kind)
                && !declared.iter().any(|(_, other)| other.kind == block.kind);
            if valid {
                declared.push((module, *block));
            } else {
                tracing::warn!(
                    module,
                    kind = block.kind,
                    "a module block needs a lowercase kind no other block uses; ignored"
                );
            }
        }
    }
    declared
}

/// The HTML of a block a switched-on module knows while running ([`PageHooks::block_now`]).
pub fn block_now(kind: &str, source: &str) -> Option<String> {
    of(&running())
        .into_iter()
        .find_map(|(_, hooks)| hooks.block_now(kind, source))
}

/// The kinds of every installed module's [`PageHooks::blocks`].
pub fn block_kinds() -> impl Iterator<Item = &'static str> {
    declared_blocks().iter().map(|(_, block)| block.kind)
}

/// How the visual editor offers every installed module's [`PageHooks::blocks`].
pub fn block_types() -> Vec<BlockType> {
    of(installed())
        .into_iter()
        .flat_map(|(_, hooks)| hooks.block_types())
        .collect()
}

/// The blocks switched-on modules describe while running ([`PageHooks::block_types_now`]).
pub fn block_types_now() -> Vec<BlockType> {
    of(&running())
        .into_iter()
        .flat_map(|(_, hooks)| hooks.block_types_now())
        .collect()
}

/// Whether a switched-on module has a block named `kind` while running ([`PageHooks::is_block_now`]).
pub fn is_block_now(kind: &str) -> bool {
    of(&running()).into_iter().any(|(_, hooks)| hooks.is_block_now(kind))
}

/// Every switched-on module's editor panel for `page`, by module name.
pub async fn editor_panels(page: &Page, user: &User) -> laravel::Result<Map<String, Value>> {
    let mut panels = Map::new();
    for (module, hooks) in of(&enabled(&laravel::config())) {
        if let Some(data) = hooks.editor_panel(page, user).await? {
            panels.insert(module.to_owned(), data);
        }
    }
    Ok(panels)
}

/// Has every switched-on module add to the head of the home page or a live page
/// ([`PageHooks::describe_page`]).
pub async fn describe_page(page: Option<&LocalizedPage>, trail: &[Crumb]) -> laravel::Result<()> {
    for (_, hooks) in of(&running()) {
        hooks.describe_page(page, trail).await?;
    }
    Ok(())
}

/// The share image a switched-on module draws for `page`, else the site's.
pub fn share_image(page: &LocalizedPage) -> Option<String> {
    of(&enabled(&laravel::config()))
        .into_iter()
        .find_map(|(_, hooks)| hooks.share_image(page))
        .or_else(cms_kernel::modules::share_image)
}

/// The switched-on modules' sections under `page`, keyed by module name.
pub async fn page_sections(page: &Page) -> laravel::Result<Map<String, Value>> {
    let mut sections = Map::new();
    for (module, hooks) in of(&enabled(&laravel::config())) {
        if let Some(data) = hooks.page_section(page).await? {
            sections.insert(module.to_owned(), data);
        }
    }
    Ok(sections)
}

/// How a switched-on module says addresses name languages, if one does.
pub fn language_addresses() -> Option<LanguageAddresses> {
    of(&enabled(&laravel::config()))
        .into_iter()
        .find_map(|(_, hooks)| hooks.language_addresses())
}

/// The slug rules of the first switched-on module that has them.
pub async fn slug_rules() -> laravel::Result<Option<SlugRules>> {
    for (_, hooks) in of(&enabled(&laravel::config())) {
        if let Some(rules) = hooks.slug_rules().await? {
            return Ok(Some(rules));
        }
    }

    Ok(None)
}

/// The content types of `modules` ([`PageHooks::content_types`]).
pub fn content_types(modules: &[&'static dyn Module]) -> Vec<&'static ContentType> {
    of(modules)
        .into_iter()
        .flat_map(|(_, hooks)| hooks.content_types().iter())
        .collect()
}

/// Whether one of `modules` serves the site's home page ([`PageHooks::serves_home`]).
pub fn home_served(modules: &[&'static dyn Module]) -> bool {
    of(modules).into_iter().any(|(_, hooks)| hooks.serves_home())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Blocks;

    impl PageHooks for Blocks {
        fn blocks(&self) -> &'static [Block] {
            fn render(_: &str) -> String {
                String::new()
            }
            &[
                Block {
                    kind: "quote",
                    render,
                    classes: &[],
                },
                Block {
                    kind: "quote",
                    render,
                    classes: &[],
                },
                Block {
                    kind: "hero",
                    render,
                    classes: &[],
                },
                Block {
                    kind: "Bad kind",
                    render,
                    classes: &[],
                },
            ]
        }
    }

    #[test]
    fn module_4_block_kinds_are_unique_and_never_the_cores() {
        let declared = collect_blocks(&[("blocks", &Blocks)]);

        assert_eq!(declared.len(), 1);
        assert_eq!(declared[0].1.kind, "quote");
    }
}
