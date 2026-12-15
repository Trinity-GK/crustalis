//! Members who opt in: with **Offer the newsletter to members** on (Settings → Newsletter), the
//! sign-up form and the profile page offer "Email me news and offers", unticked. Ticking it with a
//! confirmed address subscribes at once (the address is already proved); at sign-up the
//! subscription waits for the address to be confirmed, or, on a site that doesn't ask for that,
//! for the newsletter's own confirmation email (or for nothing, with single opt-in). Unticking it
//! unsubscribes.

use laravel::auth::MustVerifyEmail;
use laravel::event::{Event, listener};
use laravel::model::{create, update};

use crate::models::{Status, Subscriber};
use crate::site::{ask_to_confirm, mark_confirmed, mark_unsubscribed, opt_in};
use cms_kernel::config::cms::Cms;
use cms_kernel::events::EmailVerified;
use cms_kernel::models::User;
use cms_kernel::modules::{AccountChoice, Module, settings};
use cms_kernel::support::i18n;

/// The choice's key, `newsletter.news` in forms.
pub const NEWS: &str = "news";

/// The choice, while the site offers it: on when `user` gets the newsletter.
pub async fn choices(user: Option<&User>) -> laravel::Result<Vec<AccountChoice>> {
    if !settings::of("newsletter".to_owned()).await?.toggle("offer_members") {
        return Ok(Vec::new());
    }
    let on = match user {
        Some(user) => subscription(&user.email)
            .await?
            .is_some_and(|subscriber| subscriber.has_status(Status::Confirmed)),
        None => false,
    };
    Ok(vec![AccountChoice {
        key: NEWS,
        label: "Email me news and offers",
        on,
    }])
}

/// Subscribes or unsubscribes `user`, as they chose.
pub async fn choose(user: &User, on: bool) -> laravel::Result<()> {
    let existing = subscription(&user.email).await?;
    if !on {
        if let Some(mut subscriber) = existing.filter(|subscriber| !subscriber.has_status(Status::Unsubscribed)) {
            mark_unsubscribed(&mut subscriber).await?;
        }
        return Ok(());
    }

    let now = laravel::now().timestamp();
    let locale = user.locale.clone().unwrap_or_else(i18n::current);
    let mut subscriber = match existing {
        Some(subscriber) if subscriber.has_status(Status::Confirmed) => return Ok(()),
        Some(mut subscriber) => {
            update!(subscriber {
                status: Status::Pending.as_str(),
                token: Subscriber::new_token(),
                locale: locale.as_str(),
                source: "account",
                opt_in: "double",
                consented_at: now,
                unsubscribed_at: None,
            })
            .await?;
            subscriber
        }
        None => {
            create!(Subscriber {
                email: user.email.as_str(),
                locale: locale.as_str(),
                status: Status::Pending.as_str(),
                token: Subscriber::new_token(),
                source: "account",
                consented_at: now,
            })
            .await?
        }
    };

    if user.has_verified_email() {
        return mark_confirmed(&mut subscriber).await;
    }
    // Without a confirmed address, something has to prove it before any newsletter goes out,
    // unless the site takes sign-ups without that.
    if !laravel::config().section::<Cms>().require_email_verification {
        if opt_in().await? == "single" {
            update!(subscriber { opt_in: "single" }).await?;
            return mark_confirmed(&mut subscriber).await;
        }
        ask_to_confirm(&subscriber).await?;
    }
    Ok(())
}

/// A member who ticked the box at sign-up is subscribed once they confirm their address.
#[listener]
pub async fn confirm_on_verification(event: Event<EmailVerified>) {
    // The listener stays registered while the module is switched off.
    if !crate::MODULE.enabled(&laravel::config()) {
        return;
    }
    let confirm = async {
        let Some(user) = User::find(event.user_id).await? else {
            return Ok(());
        };
        if let Some(mut subscriber) = subscription(&user.email).await?
            && subscriber.has_status(Status::Pending)
            && subscriber.source == "account"
        {
            mark_confirmed(&mut subscriber).await?;
        }
        Ok::<_, laravel::Error>(())
    };
    if let Err(error) = confirm.await {
        laravel::report(error);
    }
}

async fn subscription(email: &str) -> laravel::Result<Option<Subscriber>> {
    Subscriber::on_site()
        .filter(Subscriber::email.eq(email.to_lowercase()))
        .first()
        .await
}
