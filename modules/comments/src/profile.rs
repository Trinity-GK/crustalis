//! A member's latest comments on their public profile (`Module::profile_section`): approved ones on
//! live pages of this site, which anyone can read under those pages already.

use cms_kernel::models::User;
use cms_kernel::modules::{ProfileItem, ProfileSection};
use cms_kernel::support::i18n::trans;
use cms_module_pages::models::Page;

use crate::admin::on_site;
use crate::models::{Comment, Status};

/// How many it lists.
const SHOWN: usize = 5;
const EXCERPT: usize = 160;

pub async fn section(user: &User) -> laravel::Result<Option<ProfileSection>> {
    let comments = on_site()
        .filter(Comment::user_id.eq(user.id))
        .filter(Comment::status.eq(Status::Approved.as_str()))
        .order_by(Comment::id.desc())
        .limit(50)
        .get()
        .await?;
    if comments.is_empty() {
        return Ok(None);
    }
    let pages = Page::on_site()
        .filter(Page::id.is_in(comments.iter().map(|comment| comment.page_id).collect::<Vec<_>>()))
        .get()
        .await?;

    let items: Vec<ProfileItem> = comments
        .iter()
        .filter_map(|comment| {
            let page = pages.iter().find(|page| page.id == comment.page_id && page.is_live())?;
            let excerpt = match comment.body.chars().count() > EXCERPT {
                true => format!("{}…", comment.body.chars().take(EXCERPT).collect::<String>().trim_end()),
                false => comment.body.clone(),
            };
            Some(ProfileItem {
                title: page.title.clone(),
                url: format!("{}#comment-{}", page.url_in("", page.address()), comment.id),
                excerpt: Some(excerpt),
                date: Some(comment.created_at),
            })
        })
        .take(SHOWN)
        .collect();

    Ok(Some(ProfileSection {
        title: trans("Comments"),
        items,
    }))
}
