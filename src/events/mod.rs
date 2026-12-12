//! Authentication and account-security events. Names follow laravel/rust-framework#269 so the app can
//! switch to the framework's own events if they land. No event carries a password, code or token.

use laravel::event::Event;

#[derive(Event)]
pub struct Registered {
    pub user_id: u64,
}

/// A user confirmed their email address with the link they were sent.
#[derive(Event)]
pub struct EmailVerified {
    pub user_id: u64,
}

#[derive(Event)]
pub struct Login {
    pub user_id: u64,
    pub remember: bool,
    pub method: LoginMethod,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginMethod {
    Password,
    /// A password (or email link) followed by an authenticator-app or recovery code.
    TwoFactor,
    MagicLink,
    Social,
    Passkey,
}

impl LoginMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Password => "password",
            Self::TwoFactor => "two_factor",
            Self::MagicLink => "magic_link",
            Self::Social => "social",
            Self::Passkey => "passkey",
        }
    }
}

#[derive(Event)]
pub struct Logout {
    pub user_id: u64,
}

/// A sign-in with a wrong password (or an unknown email).
#[derive(Event)]
pub struct Failed {
    pub email: String,
}

/// Sign-in attempts for an email and IP address hit the rate limit.
#[derive(Event)]
pub struct Lockout {
    pub email: String,
}

#[derive(Event)]
pub struct PasswordUpdated {
    pub user_id: u64,
}

/// A user's password changed in any way: by them, by a reset link, or by an admin. Whatever was
/// signed in with the old one (API tokens, for one) should stop working.
#[derive(Event)]
pub struct PasswordChanged {
    pub user_id: u64,
}

/// Whatever a user signed in to other than this browser should stop working: the password
/// changed, they signed out their other devices, or they turned on two-factor authentication.
/// Modules that hand out tokens (API, AI assistants) revoke them.
#[derive(Event)]
pub struct SignedOutElsewhere {
    pub user_id: u64,
}

#[derive(Event)]
pub struct PasswordResetLinkSent {
    pub email: String,
}

#[derive(Event)]
pub struct PasswordReset {
    pub user_id: u64,
}

#[derive(Event)]
pub struct PasswordConfirmed {
    pub user_id: u64,
}

#[derive(Event)]
pub struct OtherDeviceLogout {
    pub user_id: u64,
}

#[derive(Event)]
pub struct SessionRevoked {
    pub user_id: u64,
}

#[derive(Event)]
pub struct TwoFactorEnabled {
    pub user_id: u64,
}

#[derive(Event)]
pub struct TwoFactorDisabled {
    pub user_id: u64,
    /// The admin who reset it, when it wasn't the user.
    pub by: Option<u64>,
}

#[derive(Event)]
pub struct RecoveryCodesGenerated {
    pub user_id: u64,
}

#[derive(Event)]
pub struct RecoveryCodeUsed {
    pub user_id: u64,
    pub remaining: usize,
}

#[derive(Event)]
pub struct TwoFactorChallengeFailed {
    pub user_id: u64,
}

// --- Realtime -----------------------------------------------------------------------------------
//
// These publish `immediately` instead of through the queue: they exist to update screens people are
// looking at, and a queued broadcast waits for the worker's next poll (seconds, when it's idle). A
// broadcast that fails is reported and dropped; the next page load shows the same data anyway.

/// Pages, translations or changes awaiting approval were written. Staff screens that list content
/// (the overview, the pages list) refresh their live props when it arrives. It carries no data, so
/// nothing reaches a subscriber that their next page load wouldn't show them anyway.
#[derive(Event)]
#[event(broadcast(private = "staff", immediately))]
pub struct ContentChanged {}

/// Someone saved (or proposed a change to) a page while others may have its editor open.
#[derive(Event)]
#[event(broadcast(presence = "pages.{page_id}", immediately))]
pub struct PageSaved {
    pub page_id: u64,
    pub by: String,
    pub proposed: bool,
}

/// Someone took over a page's editor from `from`, whose form turns read-only.
#[derive(Event)]
#[event(broadcast(presence = "pages.{page_id}", immediately))]
pub struct PageLockTaken {
    pub page_id: u64,
    pub from: u64,
    pub by: String,
}

/// A scheduled page or entry went live: its publish time passed, so it's on the site now. Sent by
/// the scheduler (`schedule:work`) once per page; edits and publishing by hand are model events.
#[derive(Event)]
pub struct PageWentLive {
    pub page: crate::models::Page,
}

/// Something happened that plugins may hear, such as `contact.received`: the `plugins` module turns
/// it into `on-event` calls for the plugins that list `name` (docs/features/plugins.md#events). The
/// kernel keeps working with no listener, and modules that announce don't need to know about
/// plugins. `people` names who it's about by a field of `data`; the host puts an opaque person
/// token there, so a plugin never sees a person's address or account id.
#[derive(Event)]
pub struct Announced {
    pub site_id: u64,
    pub name: &'static str,
    pub data: serde_json::Value,
    pub people: Vec<(&'static str, Person)>,
}

/// Who an [`Announced`] event is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Person {
    User(u64),
    Address(String),
}

/// Announces `name` on the current site, without letting a failing listener fail the caller.
pub async fn announce(name: &'static str, data: serde_json::Value, people: Vec<(&'static str, Person)>) {
    if let Err(error) = (Announced {
        site_id: crate::support::sites::current_id(),
        name,
        data,
        people,
    })
    .dispatch()
    .await
    {
        laravel::report(error);
    }
}

/// Dispatches an event without letting a failing listener (for example, the audit log's database
/// write) fail the request that triggered it...
#[macro_export]
macro_rules! emit {
    ($event:expr) => {
        if let Err(error) = $event.dispatch().await {
            laravel::report(error);
        }
    };
}
