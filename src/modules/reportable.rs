//! What members may report, as each module knows it
//! ([`Module::reportable`](super::Module::reportable)): comments, and later profiles, entries,
//! messages and reviews. A module describes its subjects and does what staff decide about them;
//! taking the reports, the queue and telling the reporters are up to whoever gathers them, such as
//! the reports module. A module that offers subjects doesn't depend on it.

use crate::models::User;

/// Something a module lets members report, such as a comment.
#[derive(Debug)]
pub struct ReportKind {
    /// Names the kind within its module for good, such as `comment`.
    pub key: &'static str,
    /// What staff see, in English (translated where it's shown, from the module's `server.json`).
    pub title: &'static str,
}

/// What staff may do about a reported subject, done by its module.
#[derive(Debug)]
pub struct ReportAction {
    /// Such as `hide` or `remove`. [`HIDE`] has a meaning of its own.
    pub key: &'static str,
    /// What staff see on the button, in English (translated where it's shown).
    pub title: &'static str,
}

/// The action that takes a subject out of view, without deleting it. A module that offers it lets
/// the reports module hide the subject along with suspending its author.
pub const HIDE: &str = "hide";

/// A reported subject as staff see it.
#[derive(Debug, Clone, PartialEq)]
pub struct Subject {
    /// What it is, such as "Comment by Ada on “Opening hours”".
    pub title: String,
    /// Its text, plain, as its author wrote it. Whoever shows it shortens it.
    pub excerpt: String,
    /// Where staff can see it in context, such as its page on the site, if anywhere: a path on the
    /// site (the queue puts the site's address in front) or a full address.
    pub url: Option<String>,
    /// The member who wrote it, if a member did.
    pub author_id: Option<u64>,
}

/// A module's reportable subjects.
pub trait Reportable: Sync {
    /// What members may report. Keys are unique within the module.
    fn kinds(&self) -> &'static [ReportKind];

    /// The subject `id` of `kind` on the current site, as staff see it. With a `reporter`, only
    /// while that person can see it on the site: `None` refuses their report. Without one (staff),
    /// whenever it still exists, even hidden.
    fn subject<'a>(&'a self, kind: &'a str, id: u64, reporter: Option<&'a User>) -> SubjectFuture<'a>;

    /// What staff may do about a subject of `kind`, besides leaving it as it is.
    fn actions(&self, kind: &str) -> &'static [ReportAction];

    /// Does `action` (one of [`actions`](Self::actions)) to the subject, on `staff`'s behalf. The
    /// module records it in the audit log as it would its own screens' changes.
    fn act<'a>(&'a self, kind: &'a str, id: u64, action: &'a str, staff: &'a User) -> super::Task<'a>;
}

/// What [`Reportable::subject`] returns.
pub type SubjectFuture<'a> = std::pin::Pin<Box<dyn Future<Output = laravel::Result<Option<Subject>>> + Send + 'a>>;

/// The running module named `module`, if it offers `kind`.
pub fn find(module: &str, kind: &str) -> Option<&'static dyn Reportable> {
    super::running()
        .into_iter()
        .filter(|running| running.name() == module)
        .find_map(|running| running.reportable())
        .filter(|reportable| reportable.kinds().iter().any(|offered| offered.key == kind))
}

/// Every running module's kinds, with the module's name, in install order.
pub fn kinds() -> Vec<(&'static str, &'static ReportKind)> {
    super::running()
        .into_iter()
        .filter_map(|module| module.reportable().map(|reportable| (module.name(), reportable)))
        .flat_map(|(name, reportable)| reportable.kinds().iter().map(move |kind| (name, kind)))
        .collect()
}
