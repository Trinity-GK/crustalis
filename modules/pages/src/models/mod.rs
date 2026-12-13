//! Pages and everything stored with them: revisions, locks, translations, proposed changes, old
//! addresses, tags, the content model and globals.

mod content_global;
mod content_model;
mod page;
mod page_change;
mod page_lock;
mod page_redirect;
mod page_revision;
mod page_translation;
mod tag;

pub use content_global::ContentGlobal;
pub use content_model::ContentModel;
pub use page::{Page, PageFactory, PagePolicy, PageStatus, TRASH_DAYS};
pub use page_change::{Conflict, PageChange, Proposal};
pub use page_lock::{LOCK_TTL_SECONDS, LockClaim, LockHolder, PageLock};
pub use page_redirect::PageRedirect;
pub use page_revision::{KEEP_REVISIONS, PageRevision};
pub use page_translation::{LocalizedPage, PageTranslation, Text as TranslationText, page_path};
pub use tag::{Tag, TagLink};
