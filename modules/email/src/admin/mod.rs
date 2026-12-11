//! Admin → Email, for staff with `email.templates` (the route group checks it).

pub mod previews;
pub mod restorations;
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
