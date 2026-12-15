//! Notices: something a person should hear about, such as a comment waiting for moderation or their
//! password being changed. Code that knows about it sends a [`Notice`] through the event bus with
//! [`send`]; the notifications module (`modules/notifications`) stores it, shows it in the admin's
//! bell and emails it, as each reader chose. Without that module a notice reaches nobody, so nothing
//! here depends on it.
//!
//! Every notice has a [`Kind`], declared by the kernel ([`KINDS`]) or by a module
//! ([`crate::modules::Module::notices`]), which people switch on or off per [`Channel`].
//!
//! ```ignore
//! notices::send(
//!     Notice::new("comments.new", Audience::Permission(MODERATE), "New comment on “:title”")
//!         .with("title", &page.title)
//!         .link("/admin/comments?status=pending"),
//! )
//! .await;
//! ```

use laravel::event::Event;
use serde::Serialize;

use crate::models::{Permission, User};

/// How a notice reaches someone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    /// The bell in the admin, and Admin → Notifications.
    InApp,
    Mail,
    /// A chat or webhook address of the reader's own: Slack, Microsoft Teams, Discord or any
    /// other that takes JSON. Off for every kind until they set one and choose it.
    Chat,
    /// A notification from the reader's browser (the web_push module), on each browser they
    /// switched it on in. Off for every kind until they choose it.
    Push,
    /// A text message to the reader's checked phone number (the sms module). Off for every kind
    /// until they choose it, since each message costs money.
    Sms,
}

impl Channel {
    pub const ALL: [Channel; 5] = [
        Channel::InApp,
        Channel::Mail,
        Channel::Chat,
        Channel::Push,
        Channel::Sms,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Channel::InApp => "in_app",
            Channel::Mail => "mail",
            Channel::Chat => "chat",
            Channel::Push => "push",
            Channel::Sms => "sms",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|channel| channel.key() == key)
    }
}

/// Who a notice is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Audience {
    /// One account, such as the owner of a changed password.
    User(u64),
    /// Everyone who holds the permission (admins hold them all), such as the comment moderators.
    Permission(Permission),
}

/// A sort of notice, listed in each person's notification settings.
#[derive(Debug)]
pub struct Kind {
    /// `<module>.<what>` for a module's, such as `comments.new`.
    pub key: &'static str,
    /// The setting's label, translated like other interface text.
    pub label: &'static str,
    /// The channels it uses until someone chooses otherwise.
    pub defaults: &'static [Channel],
    /// Channels that can't be switched off, for security notices.
    pub required: &'static [Channel],
    /// The sending code emails it itself (with more detail than a notice has), after asking
    /// [`wants`]; the notifications module then only shows it in the app.
    pub own_mail: bool,
}

impl Kind {
    /// In the app and by email unless the reader switches them off.
    pub const fn new(key: &'static str, label: &'static str) -> Self {
        Self {
            key,
            label,
            defaults: &[Channel::InApp, Channel::Mail],
            required: &[],
            own_mail: false,
        }
    }

    pub const fn defaults(mut self, channels: &'static [Channel]) -> Self {
        self.defaults = channels;
        self
    }

    pub const fn required(mut self, channels: &'static [Channel]) -> Self {
        self.required = channels;
        self
    }

    pub const fn own_mail(mut self) -> Self {
        self.own_mail = true;
        self
    }
}

pub const CHANGE_PROPOSED: &str = "pages.change_proposed";
pub const CHANGE_REVIEWED: &str = "pages.change_reviewed";
pub const WENT_LIVE: &str = "pages.went_live";
pub const PASSWORD_CHANGED: &str = "account.password_changed";
pub const TWO_FACTOR_DISABLED: &str = "account.two_factor_disabled";

/// The kernel's own kinds. The account ones always email: they're how someone learns that another
/// person got into their account.
pub const KINDS: &[Kind] = &[
    Kind::new(CHANGE_PROPOSED, "A change waits for review"),
    Kind::new(CHANGE_REVIEWED, "A change I proposed was approved or turned down"),
    Kind::new(WENT_LIVE, "A scheduled page of mine went live").defaults(&[Channel::InApp]),
    Kind::new(PASSWORD_CHANGED, "My password was changed").required(&[Channel::Mail]),
    Kind::new(TWO_FACTOR_DISABLED, "Two-factor sign-in was turned off for my account").required(&[Channel::Mail]),
    Kind::new(
        crate::support::updates::UPDATE_AVAILABLE,
        "A new Crustalis release is out",
    ),
];

/// Every kind: the kernel's, then each installed module's.
pub fn kinds() -> Vec<&'static Kind> {
    KINDS
        .iter()
        .chain(crate::modules::installed().iter().flat_map(|module| module.notices()))
        .collect()
}

pub fn kind(key: &str) -> Option<&'static Kind> {
    kinds().into_iter().find(|kind| kind.key == key)
}

/// One notice. `message` is English with `:placeholders`, translated for each reader in their own
/// language (so put it in `lang/<locale>/server.json`), with the values from [`Notice::with`].
#[derive(Event, Clone, Debug)]
pub struct Notice {
    pub kind: &'static str,
    pub to: Audience,
    pub message: &'static str,
    pub params: Vec<(String, String)>,
    /// A path in the admin, such as `/admin/comments`, or a full URL.
    pub url: Option<String>,
    /// Whoever caused it, who isn't told about their own doing.
    pub actor: Option<u64>,
}

impl Notice {
    pub fn new(kind: &'static str, to: Audience, message: &'static str) -> Self {
        Self {
            kind,
            to,
            message,
            params: Vec::new(),
            url: None,
            actor: None,
        }
    }

    pub fn with(mut self, name: &str, value: impl Into<String>) -> Self {
        self.params.push((name.to_owned(), value.into()));
        self
    }

    pub fn link(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    pub fn by(mut self, actor: Option<u64>) -> Self {
        self.actor = actor;
        self
    }

    /// The message in `locale`, with its values filled in.
    pub fn text(&self, locale: &str) -> String {
        render(locale, self.message, &self.params)
    }
}

/// `message` in `locale` with `params` filled in.
pub fn render(locale: &str, message: &str, params: &[(String, String)]) -> String {
    let params: Vec<(&str, &str)> = params
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    crate::support::i18n::translate_with(locale, message, &params)
}

/// Sends `notice` to whoever handles notices. A failing handler is reported, never passed on to the
/// work that caused the notice.
pub async fn send(mut notice: Notice) {
    if let Some(url) = notice.url.take() {
        notice.url = Some(crate::support::sites::on_this_site(&url).await.unwrap_or(url));
    }
    crate::emit!(notice);
}

/// Who `audience` reaches: active people only (no service accounts), and never `actor`.
pub async fn recipients(audience: &Audience, actor: Option<u64>) -> laravel::Result<Vec<User>> {
    let users = match audience {
        Audience::User(id) => User::find(*id).await?.into_iter().collect(),
        Audience::Permission(permission) => {
            let mut holders = Vec::new();
            // Customers hold no permissions, so only staff are worth asking: a staff role everywhere,
            // or one on some site.
            let site_staff = crate::models::SiteRole::query()
                .pluck(crate::models::SiteRole::user_id)
                .await?;
            let staff = User::query()
                .filter(User::role.ne("user") | User::id.is_in(site_staff))
                .get()
                .await?;
            for user in staff {
                if user.can_do(*permission).await? {
                    holders.push(user);
                }
            }
            holders
        }
    };

    Ok(users
        .into_iter()
        .filter(|user| user.may_sign_in() && Some(user.id) != actor)
        .collect())
}

/// Whether `user` wants notices of `kind` by `channel`: always for a required channel, else their
/// own choice (stored by the notifications module), else the kind's default. Browser notifications
/// follow the bell until they're chosen apart: switching them on in a browser brings what the bell
/// shows. Code that emails a notice itself (a [`Kind::own_mail`] kind) asks this first.
pub async fn wants(user: &User, kind: &str, channel: Channel) -> laravel::Result<bool> {
    let Some(kind) = self::kind(kind) else {
        return Ok(false);
    };
    if kind.required.contains(&channel) {
        return Ok(true);
    }
    let asked: &[Channel] = match channel {
        Channel::Push => &[Channel::Push, Channel::InApp],
        _ => std::slice::from_ref(&channel),
    };
    for channel in asked {
        for module in crate::modules::enabled(&laravel::config()) {
            if let Some(choice) = module.notice_choice(user, kind.key, *channel).await? {
                return Ok(choice);
            }
        }
    }

    Ok(asked.iter().any(|channel| kind.defaults.contains(channel)))
}
