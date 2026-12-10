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
use cms_kernel::support::i18n::{self, LocaleConfig};

use crate::models::Notification;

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

        if !kind.own_mail && notices::wants(&user, kind.key, Channel::Mail).await? {
            let locale = locale_of(&user);
            let staff = user.is_staff().await?;
            mail::to(&user)
                .queue(NoticeEmail {
                    text: notice.text(&locale),
                    url: notice.url.as_deref().map(absolute),
                    locale,
                    staff,
                })
                .await?;
        }
    }

    Ok(())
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
        .unwrap_or_else(|| laravel::config().section::<LocaleConfig>().content_default())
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
                    button => self.url.as_ref().map(|_| t("Open")),
                    url => self.url,
                    fine_print => self.staff.then(|| t("You choose which notifications you get by email under Notifications in the admin.")),
                },
            )
            .with_html("body", Html::raw(body)),
        ))
    }
}
