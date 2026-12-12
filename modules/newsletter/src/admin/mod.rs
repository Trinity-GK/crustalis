//! Admin → Newsletter, for staff with `newsletter.manage` (the route group checks it).

pub mod audience_counts;
pub mod audiences;
pub mod campaign_mjml;
pub mod campaign_templates;
pub mod campaigns;
pub mod deliveries;
pub mod pauses;
pub mod subscriber_tags;
pub mod subscribers;
pub mod transfers;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;

async fn record(user: &User, event: &'static str, description: String, subject: Option<(&'static str, u64)>) {
    let mut entry = Entry::new(event, description).by(user.id);
    if let Some((kind, id)) = subject {
        entry = entry.on(kind, id);
    }
    entry.record().await;
}
