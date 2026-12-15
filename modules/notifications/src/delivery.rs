//! Every notice (`cms_kernel::notices::Notice`) sent through the event bus reaches its readers here:
//! staff get it in the admin (stored, and the bell updates live), and anyone who wants it by email
//! gets an email, in their own language. Each person's choices are in `notification_choices`.

use laravel::event::{Event, listener};
use laravel::mail::{self, Mailable, Message};
use laravel::model::create;
use laravel::view::{Html, data, view};

use cms_kernel::models::User;
use cms_kernel::modules::escape;
use cms_kernel::notices::{self, Channel, Notice};
use cms_kernel::support::i18n::{self};
use cms_kernel::support::seo;

use crate::DIGEST;
use crate::chat::PostToChat;
use crate::models::{DigestItem, Notification, NotificationHook};

/// Someone's unread count changed: their bell reloads. Only the count, on their own channel.
#[derive(Event)]
#[event(broadcast(private = "notifications.{user_id}", immediately))]
pub struct NotificationsChanged {
    pub user_id: u64,
    pub unread: u64,
}

#[listener]
pub async fn deliver_notice(event: Event<Notice>) {
    // The listener stays registered while the module is switched off.
    if !crate::enabled() {
        return;
    }
    if let Err(error) = deliver(&event).await {
        laravel::report(error);
    }
}

pub async fn deliver(notice: &Notice) -> laravel::Result<()> {
    let Some(kind) = notices::kind(notice.kind) else {
        tracing::warn!(kind = notice.kind, "a notice of a kind no one declared was dropped");
        return Ok(());
    };

    for user in notices::recipients(&notice.to, notice.actor).await? {
        // Only staff open the admin, where in-app notifications are shown.
        if user.is_staff().await? && notices::wants(&user, kind.key, Channel::InApp).await? {
            create!(Notification {
                user_id: user.id,
                kind: kind.key,
                message: notice.message,
                params: serde_json::to_string(&notice.params)?,
                url: notice.url.clone(),
            })
            .await?;
            changed(user.id).await?;
        }

        if notices::wants(&user, kind.key, Channel::Chat).await?
            && let Some(hook) = NotificationHook::of(user.id).await?
        {
            let locale = locale_of(&user);
            PostToChat {
                hook_id: hook.id,
                kind: kind.key.to_owned(),
                text: notice.text(&locale),
                url: notice.url.as_deref().map(absolute),
                open: i18n::translate(&locale, "Open"),
            }
            .dispatch()
            .await?;
        }

        if !kind.own_mail && notices::wants(&user, kind.key, Channel::Mail).await? {
            // Security notices can't wait for tomorrow.
            if !kind.required.contains(&Channel::Mail) && wants_digest(&user).await? {
                create!(DigestItem {
                    user_id: user.id,
                    message: notice.message,
                    params: serde_json::to_string(&notice.params)?,
                    url: notice.url.clone(),
                })
                .await?;
                continue;
            }
            let locale = locale_of(&user);
            let staff = user.is_staff().await?;
            mail::to(&user)
                .queue(NoticeEmail {
                    text: notice.text(&locale),
                    url: notice.url.as_deref().map(absolute),
                    locale,
                    staff,
                    site: seo::site_base(),
                })
                .await?;
        }
    }

    Ok(())
}

/// Whether `user` gets one email a day instead of one per notice.
pub async fn wants_digest(user: &User) -> laravel::Result<bool> {
    Ok(crate::models::NotificationChoice::query()
        .filter(crate::models::NotificationChoice::user_id.eq(user.id))
        .filter(crate::models::NotificationChoice::kind.eq(DIGEST))
        .filter(crate::models::NotificationChoice::channel.eq(Channel::Mail.key()))
        .first()
        .await?
        .is_some_and(|choice| choice.enabled))
}

/// Emails each person their waiting notices in one message, and forgets them. Returns how many
/// emails were queued.
pub async fn send_digests() -> laravel::Result<usize> {
    let items = DigestItem::query().order_by(DigestItem::id.asc()).get().await?;
    let mut by_user: std::collections::BTreeMap<u64, Vec<DigestItem>> = std::collections::BTreeMap::new();
    for item in items {
        by_user.entry(item.user_id).or_default().push(item);
    }

    let mut sent = 0;
    for (user_id, items) in by_user {
        let last = items.last().map_or(0, |item| item.id);
        if let Some(user) = User::find(user_id).await? {
            let locale = locale_of(&user);
            mail::to(&user)
                .queue(DigestEmail {
                    items: items
                        .iter()
                        .map(|item| (item.text(&locale), item.url.as_deref().map(absolute)))
                        .collect(),
                    locale,
                })
                .await?;
            sent += 1;
        }
        // Up to the last one emailed: one that came in meanwhile waits for the next digest.
        DigestItem::query()
            .filter(DigestItem::user_id.eq(user_id))
            .filter(DigestItem::id.le(last))
            .delete()
            .await?;
    }

    Ok(sent)
}

pub async fn unread(user_id: u64) -> laravel::Result<u64> {
    Notification::query()
        .filter(Notification::user_id.eq(user_id))
        .filter(Notification::read_at.is_null())
        .count()
        .await
}

/// Tells `user_id`'s open admin tabs to update their bell.
pub async fn changed(user_id: u64) -> laravel::Result<()> {
    let unread = unread(user_id).await?;
    cms_kernel::emit!(NotificationsChanged { user_id, unread });
    Ok(())
}

pub fn locale_of(user: &User) -> String {
    user.locale
        .clone()
        .unwrap_or_else(|| cms_kernel::support::i18n::locales().content_default())
}

/// An admin path as a full URL for email; full URLs stay as they are.
fn absolute(url: &str) -> String {
    if url.starts_with("https://") || url.starts_with("http://") {
        return url.to_owned();
    }
    let config = laravel::config();
    let cms = config.section::<cms_kernel::config::cms::Cms>();
    let base = cms.admin_url.clone().unwrap_or_else(|| config.app.url.to_string());

    format!("{}{url}", base.trim_end_matches('/'))
}

/// A notice by email.
pub struct NoticeEmail {
    pub text: String,
    pub url: Option<String>,
    pub locale: String,
    /// Staff choose their email in the admin; account notices to others can't be switched off.
    pub staff: bool,
    /// The address of the site the notice is about, which the email's header links to.
    pub site: String,
}

impl Mailable for NoticeEmail {
    fn build(&self) -> laravel::Result<Message> {
        let t = |text: &str| i18n::translate(&self.locale, text);
        let body = format!("<p>{}</p>", escape(&self.text));
        let subject: String = self.text.chars().take(120).collect();

        Ok(Message::new().subject(subject).view(
            view(
                "mail.markdown",
                data! {
                    lang => self.locale,
                    site_url => self.site,
                    button => self.url.as_ref().map(|_| t("Open")),
                    url => self.url,
                    fine_print => self.staff.then(|| t("You choose which notifications you get by email under Notifications in the admin.")),
                },
            )
            .with_html("body", Html::raw(body)),
        ))
    }
}

/// A day's notices in one email.
pub struct DigestEmail {
    /// Each notice's text and, if it points somewhere, its full URL.
    pub items: Vec<(String, Option<String>)>,
    pub locale: String,
}

impl Mailable for DigestEmail {
    fn build(&self) -> laravel::Result<Message> {
        let t = |text: &str| i18n::translate(&self.locale, text);
        let items: String = self
            .items
            .iter()
            .map(|(text, url)| match url {
                Some(url) => format!("<li><a href=\"{}\">{}</a></li>", escape(url), escape(text)),
                None => format!("<li>{}</li>", escape(text)),
            })
            .collect();
        let count = self.items.len().to_string();
        let subject = i18n::translate_with(&self.locale, "Your notifications: :count new", &[("count", &count)]);

        Ok(Message::new().subject(subject).view(
            view(
                "mail.markdown",
                data! {
                    lang => self.locale,
                    button => None::<String>,
                    url => None::<String>,
                    fine_print => t("You get this once a day because you chose a daily digest under Notifications in the admin."),
                },
            )
            .with_html("body", Html::raw(format!("<ul>{items}</ul>"))),
        ))
    }
}
