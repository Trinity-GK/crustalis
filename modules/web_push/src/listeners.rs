//! What gets pushed: a staff member's notices, on the browsers they switched on, for the kinds they
//! want under Browser; and each new post, once, to the visitors who asked for it or for one of its
//! tags.

use laravel::event::{Event, listener};
use laravel::model::{Created, Updated, create};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};

use cms_kernel::models::User;
use cms_kernel::notices::{self, Channel, Notice};
use cms_kernel::support::{i18n, sites};
use cms_module_pages::events::PageWentLive;
use cms_module_pages::models::{LocalizedPage, Page};
use cms_module_pages::support::content_types::POST;

use crate::models::{Announcement, NOTICES, POSTS, Subscription};
use crate::push::{self, Keys, Message};

#[listener]
pub async fn web_push_notice(event: Event<Notice>) {
    // The listeners stay registered while the module is switched off.
    if !crate::enabled() {
        return;
    }
    if let Err(error) = push_notice(&event).await {
        laravel::report(error);
    }
}

pub async fn push_notice(notice: &Notice) -> laravel::Result<()> {
    if Keys::configured().is_none() {
        return Ok(());
    }
    let Some(kind) = notices::kind(notice.kind) else {
        return Ok(());
    };

    for user in notices::recipients(&notice.to, notice.actor).await? {
        let ids = Subscription::query()
            .filter(Subscription::user_id.eq(user.id))
            .filter(Subscription::audience.eq(NOTICES))
            .pluck(Subscription::id)
            .await?;
        if ids.is_empty() || !notices::wants(&user, kind.key, Channel::Push).await? {
            continue;
        }
        let message = Message {
            title: laravel::config().app.name.clone(),
            body: notice.text(&locale_of(&user)),
            url: notice.url.as_deref().map(in_admin),
            tag: kind.key.to_owned(),
        };
        push::queue(&ids, &message).await?;
    }

    Ok(())
}

fn locale_of(user: &User) -> String {
    user.locale.clone().unwrap_or_else(|| i18n::locales().content_default())
}

/// An admin path as a full URL; full URLs stay as they are.
fn in_admin(url: &str) -> String {
    if url.starts_with("https://") || url.starts_with("http://") {
        return url.to_owned();
    }
    let config = laravel::config();
    let cms = config.section::<cms_kernel::config::cms::Cms>();
    let base = cms.admin_url.clone().unwrap_or_else(|| config.app.url.to_string());

    format!("{}{url}", base.trim_end_matches('/'))
}

#[listener]
pub async fn web_push_page_created(event: Event<Created<Page>>) {
    if event.model.is_live() {
        announce_later(&event.model).await;
    }
}

/// Publishing by hand goes live here; a scheduled post goes live with `PageWentLive`.
#[listener]
pub async fn web_push_page_updated(event: Event<Updated<Page>>) {
    if event.changes.has(Page::status) && event.model.is_live() {
        announce_later(&event.model).await;
    }
}

#[listener]
pub async fn web_push_page_went_live(event: Event<PageWentLive>) {
    announce_later(&event.page).await;
}

async fn announce_later(page: &Page) {
    if !crate::enabled() || page.content_type != POST.key {
        return;
    }
    // A minute's wait: the editor saves a new post's tags after the post itself.
    let queued = AnnouncePost {
        page_id: page.id,
        site_id: page.site_id,
    }
    .dispatch()
    .delay(1.minutes())
    .await;
    if let Err(error) = queued {
        laravel::report(error);
    }
}

/// Pushes a post that went live to the visitors who want it, once.
#[derive(Queueable)]
pub struct AnnouncePost {
    pub page_id: u64,
    pub site_id: u64,
}

#[job(tries = 1, timeout = 5.minutes())]
impl AnnouncePost {
    async fn handle(self) -> laravel::Result<()> {
        sites::enter(self.site_id);
        announce(self.page_id).await.map(|_| ())
    }
}

/// Queues the pushes for the current site's post `page_id`, returning how many browsers get one:
/// none if it isn't live, was announced before, or the keys aren't set.
pub async fn announce(page_id: u64) -> laravel::Result<usize> {
    let Some(page) = Page::on_site().find(page_id).await? else {
        return Ok(0);
    };
    if !page.is_live() || Keys::configured().is_none() || !offered(page.site_id).await? {
        return Ok(0);
    }
    if Announcement::query()
        .filter(Announcement::page_id.eq(page.id))
        .exists()
        .await?
    {
        return Ok(0);
    }

    let tags = page
        .tags()
        .get()
        .await?
        .into_iter()
        .map(|tag| tag.id)
        .collect::<Vec<_>>();
    let ids: Vec<u64> = Subscription::query()
        .filter(Subscription::site_id.eq(page.site_id))
        .filter(Subscription::audience.eq(POSTS))
        .get()
        .await?
        .into_iter()
        .filter(|subscription| subscription.wants(&tags))
        .map(|subscription| subscription.id)
        .collect();
    create!(Announcement {
        page_id: page.id,
        sent: ids.len() as i64,
    })
    .await?;

    let base = sites::url_of(page.site_id).await?;
    let base = match base.as_str() {
        "" => cms_kernel::support::seo::site_base(),
        _ => base,
    };
    let excerpt = page.excerpt.clone().unwrap_or_default();
    let post = LocalizedPage::original(page);
    let message = Message {
        title: post.page.title.clone(),
        body: excerpt.chars().take(160).collect(),
        url: Some(format!("{}{}", base.trim_end_matches('/'), post.url)),
        tag: format!("post-{}", post.page.id),
    };
    push::queue(&ids, &message).await?;

    Ok(ids.len())
}

/// Whether `site` offers new posts to visitors (the module's `posts` setting there).
pub async fn offered(site: u64) -> laravel::Result<bool> {
    // Jobs run inside the request on the `sync` queue, so the request's site comes back after.
    let current = sites::current_id();
    sites::enter(site);
    let settings = cms_kernel::modules::settings::of("web_push".to_owned()).await;
    sites::enter(current);

    Ok(settings?.toggle("posts"))
}
