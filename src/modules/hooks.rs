//! The kernel's own extension traits: hooks that only one part of the site asks for, kept out of
//! [`Module`] so a module implements the groups it takes part in and nothing else. A module
//! registers each in [`Module::extend`], like the pages module's `PageHooks`:
//!
//! ```ignore
//! impl Module for Reviews {
//!     fn extend(&'static self, extensions: &mut Extensions) {
//!         extensions.add::<dyn AccountHooks>(self);
//!         extensions.add::<dyn DashboardHooks>(self);
//!     }
//! }
//!
//! impl AccountHooks for Reviews {
//!     fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> { … }
//!     fn forget<'a>(&'a self, user: &'a User) -> Task<'a> { … }
//! }
//! ```
//!
//! Until 3.0 removes them, the same hooks are also deprecated methods on [`Module`]. A module that
//! registers a trait is asked through it alone; one that doesn't is asked through its `Module`
//! methods, so modules written before these traits keep working unchanged.

#![allow(deprecated)]

use super::{
    AudiencesFuture, Card, ChoicesFuture, Extensions, FlagFuture, LinkFuture, Module, RestyleFuture, SectionFuture,
    SendFuture, Task, TemplatesFuture, TextFuture, TilesFuture,
};
use crate::models::User;
use crate::support::core_mail::CoreMail;
use crate::support::template_mail::TemplateMail;
use crate::support::texts::Text;

/// What a module keeps about people and offers them about their account: their data export and
/// account deletion, ways to sign in, and choices such as a newsletter.
pub trait AccountHooks: Sync {
    /// What the module keeps about `user` (by their id or email address), added to their data
    /// export (Settings → Your data) under the module's name. `None` when it keeps nothing. Never
    /// include secrets such as tokens. Asked of every installed module, switched on or not, since
    /// the data stays either way.
    fn personal_data<'a>(&'a self, _user: &'a User) -> SectionFuture<'a> {
        Box::pin(async { Ok(None) })
    }

    /// Deletes what the module keeps about `user`, just before they delete their own account. Asked
    /// of every installed module, switched on or not.
    fn forget<'a>(&'a self, _user: &'a User) -> Task<'a> {
        Box::pin(async { Ok(()) })
    }

    /// Removes the ways to sign in that the module keeps for `user` (linked accounts, say), when the
    /// owner of their address takes back an account someone else made with it (`User::reclaim`).
    /// Asked of every installed module, switched on or not.
    fn reclaim<'a>(&'a self, _user: &'a User) -> Task<'a> {
        Box::pin(async { Ok(()) })
    }

    /// Whether `user` has a way in that proves two factors on its own, such as a passkey (the
    /// device, and the fingerprint or PIN that unlocks it). Staff with one don't owe an authenticator
    /// app in a session that signed in with it (`User::owes_two_factor`). Asked of switched-on modules.
    fn key_sign_in<'a>(&'a self, _user: &'a User) -> FlagFuture<'a> {
        Box::pin(async { Ok(false) })
    }

    /// What it offers `user` about their account, such as a newsletter: an unticked box on the
    /// sign-up form (`user` is `None` there) and a switch under Settings → Account, set as `on`.
    /// Asked of switched-on modules.
    fn account_choices<'a>(&'a self, _user: Option<&'a User>) -> ChoicesFuture<'a> {
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Records `user`'s answer to its account choice `key`.
    fn set_account_choice<'a>(&'a self, _user: &'a User, _key: &'a str, _on: bool) -> Task<'a> {
        Box::pin(async { Ok(()) })
    }
}

/// How a module sends email for the rest of the site: its own version of the account emails, and
/// templates and audiences that code sending by key can use (`support::template_mail`). The email
/// module implements it. Asked of switched-on modules.
pub trait MailHooks: Sync {
    /// Its own version of an account email (`support::core_mail`), or `None` to leave it to the
    /// next module or the built-in one. An error sends the built-in one.
    fn restyle_mail<'a>(&'a self, _mail: &'a CoreMail) -> RestyleFuture<'a> {
        Box::pin(async { Ok(None) })
    }

    /// The email templates it offers on the current site, for code that sends by key, such as
    /// plugins (`support::template_mail`).
    fn mail_templates(&self) -> TemplatesFuture<'_> {
        Box::pin(async { Ok(Vec::new()) })
    }

    /// The audiences of people who consented to marketing email it offers on the current site.
    fn mail_audiences(&self) -> AudiencesFuture<'_> {
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Sends a template email it can send, and how many emails that queues; `None` leaves it to
    /// the next module.
    fn send_template<'a>(&'a self, _mail: &'a TemplateMail) -> SendFuture<'a> {
        Box::pin(async { Ok(None) })
    }
}

/// How a module sends text messages for the others (`support::texts`). The sms module implements
/// it. Asked of switched-on modules.
pub trait TextHooks: Sync {
    /// Whether it sends text messages for other modules.
    fn sends_texts(&self) -> bool {
        false
    }

    /// Sends a text message, or says why it didn't; `None` leaves it to the next module.
    fn send_text<'a>(&'a self, _text: &'a Text) -> TextFuture<'a> {
        Box::pin(async { Ok(None) })
    }
}

/// What a module adds to the admin overview. Only asked while the module is on.
pub trait DashboardHooks: Sync {
    /// A card on the admin overview for `user`, shown by the module's
    /// `resources/js/admin/DashboardCard.vue` with the data as its `data` prop. `None`, or a future
    /// that yields `None`, leaves the card out (check permissions here).
    fn dashboard(&self, _user: &User) -> Option<Card> {
        None
    }

    /// Tiles at the top of the admin overview for `user`, after Users: counts of what the module
    /// keeps, each opening its list for those who may see it. Asked again whenever content changes.
    fn overview_tiles<'a>(&'a self, _user: &'a User) -> TilesFuture<'a> {
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Where an audit entry about `subject_type` `id` leads in the admin for `user` (the overview's
    /// recent activity): `None` when the module doesn't record that subject, it's gone, or `user`
    /// may not open it.
    fn activity_link<'a>(&'a self, _subject_type: &'a str, _id: u64, _user: &'a User) -> LinkFuture<'a> {
        Box::pin(async { Ok(None) })
    }
}

/// Content a module adds to a fresh database: by default, for a local demo, and for showcase mode.
/// Asked of every installed module, in install order.
pub trait SeedHooks: Sync {
    /// What the module adds to the default seeder (`laravel db:seed`), such as the pages module's
    /// welcome page. Runs again on every seed, so skip what's already there.
    fn seed(&self) -> Task<'_> {
        Box::pin(async { Ok(()) })
    }

    /// Demo content for trying the app locally (`laravel db:seed demo`, and the start of a
    /// showcase), after the demo accounts (`demo-admin@example.test` and the others) exist.
    fn demo(&self) -> Task<'_> {
        Box::pin(async { Ok(()) })
    }

    /// Fills the module's own tables with fake data for showcase mode (`SHOWCASE_MODE`), so its
    /// admin screens look used. Runs once, after the demo accounts and every module's `demo`
    /// content exist (the pages module's posts come first).
    fn showcase(&self) -> Task<'_> {
        Box::pin(async { Ok(()) })
    }
}

/// A module that doesn't register one of these traits, asked through its deprecated `Module`
/// methods instead.
struct Legacy(&'static dyn Module);

impl AccountHooks for Legacy {
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        self.0.personal_data(user)
    }

    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        self.0.forget(user)
    }

    fn reclaim<'a>(&'a self, user: &'a User) -> Task<'a> {
        self.0.reclaim(user)
    }

    fn key_sign_in<'a>(&'a self, user: &'a User) -> FlagFuture<'a> {
        self.0.key_sign_in(user)
    }

    fn account_choices<'a>(&'a self, user: Option<&'a User>) -> ChoicesFuture<'a> {
        self.0.account_choices(user)
    }

    fn set_account_choice<'a>(&'a self, user: &'a User, key: &'a str, on: bool) -> Task<'a> {
        self.0.set_account_choice(user, key, on)
    }
}

impl MailHooks for Legacy {
    fn restyle_mail<'a>(&'a self, mail: &'a CoreMail) -> RestyleFuture<'a> {
        self.0.restyle_mail(mail)
    }

    fn mail_templates(&self) -> TemplatesFuture<'_> {
        self.0.mail_templates()
    }

    fn mail_audiences(&self) -> AudiencesFuture<'_> {
        self.0.mail_audiences()
    }

    fn send_template<'a>(&'a self, mail: &'a TemplateMail) -> SendFuture<'a> {
        self.0.send_template(mail)
    }
}

impl TextHooks for Legacy {
    fn sends_texts(&self) -> bool {
        self.0.sends_texts()
    }

    fn send_text<'a>(&'a self, text: &'a Text) -> TextFuture<'a> {
        self.0.send_text(text)
    }
}

impl DashboardHooks for Legacy {
    fn dashboard(&self, user: &User) -> Option<Card> {
        self.0.dashboard(user)
    }

    fn overview_tiles<'a>(&'a self, user: &'a User) -> TilesFuture<'a> {
        self.0.overview_tiles(user)
    }

    fn activity_link<'a>(&'a self, subject_type: &'a str, id: u64, user: &'a User) -> LinkFuture<'a> {
        self.0.activity_link(subject_type, id, user)
    }
}

impl SeedHooks for Legacy {
    fn seed(&self) -> Task<'_> {
        self.0.seed()
    }

    fn demo(&self) -> Task<'_> {
        self.0.demo()
    }

    fn showcase(&self) -> Task<'_> {
        self.0.showcase()
    }
}

/// Registers `module`'s deprecated `Module` methods for each kernel trait it didn't register
/// itself, so the kernel asks every module through the traits. Once per module, at install.
pub(super) fn fill_in(module: &'static dyn Module, extensions: &mut Extensions) {
    let legacy: &'static Legacy = Box::leak(Box::new(Legacy(module)));
    if !extensions.has::<dyn AccountHooks>() {
        extensions.add::<dyn AccountHooks>(legacy);
    }
    if !extensions.has::<dyn MailHooks>() {
        extensions.add::<dyn MailHooks>(legacy);
    }
    if !extensions.has::<dyn TextHooks>() {
        extensions.add::<dyn TextHooks>(legacy);
    }
    if !extensions.has::<dyn DashboardHooks>() {
        extensions.add::<dyn DashboardHooks>(legacy);
    }
    if !extensions.has::<dyn SeedHooks>() {
        extensions.add::<dyn SeedHooks>(legacy);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Old;
    impl Module for Old {
        fn name(&self) -> &'static str {
            "old"
        }

        fn sends_texts(&self) -> bool {
            true
        }
    }

    struct New;
    impl Module for New {
        fn name(&self) -> &'static str {
            "new"
        }

        fn extend(&'static self, extensions: &mut Extensions) {
            extensions.add::<dyn TextHooks>(self);
        }

        // Ignored: the registered trait answers instead.
        fn sends_texts(&self) -> bool {
            false
        }
    }
    impl TextHooks for New {
        fn sends_texts(&self) -> bool {
            true
        }
    }

    static OLD: Old = Old;
    static NEW: New = New;

    fn registered(module: &'static dyn Module) -> Extensions {
        let mut extensions = Extensions::default();
        module.extend(&mut extensions);
        fill_in(module, &mut extensions);
        extensions
    }

    #[test]
    fn module_7_a_module_without_the_trait_is_asked_through_its_old_methods() {
        let hooks = registered(&OLD).get::<dyn TextHooks>().expect("filled in");
        assert!(hooks.sends_texts());
    }

    #[test]
    fn module_7_a_registered_trait_answers_instead_of_the_old_methods() {
        let extensions = registered(&NEW);
        let hooks = extensions.get::<dyn TextHooks>().expect("registered");
        assert!(hooks.sends_texts());
        assert!(
            std::ptr::addr_eq(hooks, &NEW as &dyn TextHooks),
            "the module's own, not a stand-in"
        );
    }
}
