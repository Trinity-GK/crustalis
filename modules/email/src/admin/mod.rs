//! Admin → Email: templates for staff with `email.templates`; the sending log, the suppression
//! list and bounce handling for staff with `email.manage` (the route groups check them).

pub mod bounces;
pub mod compiler;
pub mod previews;
pub mod restorations;
pub mod sends;
pub mod suppressions;
pub mod templates;
pub mod test_sends;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;

use crate::models::Template;

async fn record(user: &User, event: &'static str, description: String, template: &Template) {
    Entry::new(event, description)
        .by(user.id)
        .on("email_template", template.id)
        .record()
        .await;
}

/// The site's languages, for the language switch and checks.
fn locales() -> Vec<String> {
    cms_kernel::support::i18n::locales().supported()
}
