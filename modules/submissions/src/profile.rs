//! A member's live entries on their public profile (`Module::profile_section`): what anyone can
//! already read on the site.

use cms_kernel::models::User;
use cms_kernel::modules::{ProfileItem, ProfileSection};
use cms_kernel::support::i18n::trans;
use cms_module_pages::models::Page as Item;

use crate::models::{State, Submission};

/// How many it lists.
const SHOWN: u64 = 10;

pub async fn section(user: &User) -> laravel::Result<Option<ProfileSection>> {
    let page_ids: Vec<u64> = Submission::on_site()
        .filter(Submission::user_id.eq(user.id))
        .filter(Submission::state.eq(State::Live))
        .get()
        .await?
        .iter()
        .map(|submission| submission.page_id)
        .collect();
    if page_ids.is_empty() {
        return Ok(None);
    }
    let items = Item::live()
        .filter(Item::id.is_in(page_ids))
        .order_by(Item::published_at.desc())
        .limit(SHOWN)
        .get()
        .await?;
    if items.is_empty() {
        return Ok(None);
    }

    Ok(Some(ProfileSection {
        title: trans("Entries"),
        items: items
            .iter()
            .map(|item| ProfileItem {
                title: item.title.clone(),
                url: item.url_in("", item.address()),
                excerpt: item.excerpt.clone(),
                date: item.published_at,
            })
            .collect(),
    }))
}
