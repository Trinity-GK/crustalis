//! A member's public profile on one site, off until they turn it on.

use laravel::model::model;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use cms_kernel::config::cms::Cms;
use cms_kernel::models::User;

/// How many links a profile shows.
pub const MAX_LINKS: usize = 5;

/// Handles nobody may take, so no member looks like they speak for the site (PROFILE-2).
const RESERVED: &[&str] = &[
    "abuse",
    "api",
    "contact",
    "edit",
    "help",
    "info",
    "login",
    "logout",
    "me",
    "new",
    "noreply",
    "null",
    "owner",
    "people",
    "postmaster",
    "register",
    "root",
    "settings",
    "undefined",
    "webmaster",
];

/// Words a handle may not start with either: `admin-jo` looks like staff as much as `admin`.
const RESERVED_PREFIXES: &[&str] = &[
    "admin",
    "moderator",
    "official",
    "security",
    "staff",
    "support",
    "system",
    "team",
];

#[model(table = "profiles", hooks)]
pub struct Profile {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub user_id: u64,
    pub handle: String,
    pub display_name: String,
    #[default]
    pub bio: String,
    /// `ProfileLink`s as JSON.
    #[default]
    pub links: String,
    #[default]
    pub avatar_disk: Option<String>,
    #[default]
    pub avatar_path: Option<String>,
    /// Turned on by its member: until then nobody else sees it.
    #[default]
    pub public: bool,
    /// Its member lets search engines list it.
    #[default]
    pub searchable: bool,
    /// Staff hid it (PROFILE-6), whatever its member chose.
    #[default]
    pub hidden_at: Option<Timestamp>,
    #[default]
    pub hidden_by: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(Profile);

/// One of a profile's links.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "ProfileLink")]
pub struct ProfileLink {
    pub label: String,
    pub url: String,
}

impl Profile {
    /// `user`'s profile on the current site, if they made one.
    pub async fn of(user_id: u64) -> laravel::Result<Option<Self>> {
        Self::on_site().filter(Self::user_id.eq(user_id)).first().await
    }

    /// The profile at `handle` with its member, while others may see it (PROFILE-1).
    pub async fn shown(handle: &str) -> laravel::Result<Option<(Self, User)>> {
        let Some(profile) = Self::on_site()
            .filter(Self::handle.eq(handle.to_lowercase()))
            .first()
            .await?
        else {
            return Ok(None);
        };
        if !profile.is_shown() {
            return Ok(None);
        }
        Ok(User::find(profile.user_id)
            .await?
            .filter(|user| !user.is_suspended())
            .map(|user| (profile, user)))
    }

    /// Turned on and not hidden by staff; the member's account is checked apart.
    pub fn is_shown(&self) -> bool {
        self.public && self.hidden_at.is_none()
    }

    pub fn link_list(&self) -> Vec<ProfileLink> {
        serde_json::from_str(&self.links).unwrap_or_default()
    }

    /// Where the avatar is served from: under `/storage` on the local public disk, else `MEDIA_URL`.
    pub fn avatar_url(&self) -> Option<String> {
        let (disk, path) = (self.avatar_disk.as_deref()?, self.avatar_path.as_deref()?);
        let config = laravel::config();
        Some(format!("{}/{path}", config.section::<Cms>().media_base(disk)))
    }

    pub fn url(&self) -> String {
        format!("/people/{}", self.handle)
    }
}

/// What's wrong with `handle` as a handle, if anything (PROFILE-2). Staff names are checked apart.
pub fn handle_problem(handle: &str) -> Option<&'static str> {
    let length = handle.chars().count();
    if !(3..=30).contains(&length) {
        return Some("A handle is 3 to 30 characters.");
    }
    if !handle.starts_with(|first: char| first.is_ascii_lowercase())
        || !handle
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return Some("Use lowercase letters, digits, - and _, starting with a letter.");
    }
    if RESERVED.contains(&handle) || RESERVED_PREFIXES.iter().any(|word| handle.starts_with(word)) {
        return Some("That handle is reserved.");
    }
    None
}

/// Whether `text` is plain to read: no control characters (but line breaks where `lines` allows
/// them) and none of the marks that reorder text, which could make a name or link read as another.
pub fn is_plain(text: &str, lines: bool) -> bool {
    text.chars().all(|c| {
        let breaks = lines && matches!(c, '\n' | '\r');
        (breaks || !c.is_control())
            // Direction overrides, and invisible characters that make one name look like another. The
            // joiners (U+200C, U+200D) stay: scripts and emoji need them.
            && !matches!(
                c,
                '\u{200B}'
                    | '\u{200E}'
                    | '\u{200F}'
                    | '\u{2028}'..='\u{202E}'
                    | '\u{2060}'..='\u{2064}'
                    | '\u{2066}'..='\u{2069}'
                    | '\u{061C}'
                    | '\u{FEFF}'
            )
    })
}

/// `name` as a handle would write it, to compare names with handles: `Ada Admin` is `ada-admin`.
pub fn as_handle(name: &str) -> String {
    name.trim()
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_are_short_lowercase_words_that_dont_sound_official() {
        assert_eq!(handle_problem("mina_sato-2"), None);
        assert!(handle_problem("ab").is_some());
        assert!(handle_problem(&"a".repeat(31)).is_some());
        assert!(handle_problem("Mina").is_some());
        assert!(handle_problem("2mina").is_some());
        assert!(handle_problem("mina sato").is_some());
        assert!(handle_problem("settings").is_some());
        assert!(handle_problem("admin").is_some());
        assert!(handle_problem("support-desk").is_some());
        assert_eq!(handle_problem("modern"), None);
        assert_eq!(as_handle("  Ada  Admin! "), "ada-admin");
        assert!(is_plain("Mina Sato", false));
        assert!(is_plain("Line one\nLine two", true));
        assert!(!is_plain("Line one\nLine two", false));
        assert!(!is_plain("evil\u{202E}gnp.exe", false));
        assert!(!is_plain("tab\there", true));
        assert!(!is_plain("Ada\u{200B}Admin", false), "a zero-width space");
        assert!(!is_plain("\u{FEFF}Ada", false));
        assert!(!is_plain("Ada\u{2028}Admin", true));
        assert!(is_plain("👩\u{200D}🔬 Mina", false), "emoji keep their joiner");
    }
}
