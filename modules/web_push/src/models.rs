use laravel::model::model;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

/// Staff hear their own notices on this browser.
pub const NOTICES: &str = "notices";
/// A visitor hears about new posts on this browser: all of them, or those with one of its tags.
pub const POSTS: &str = "posts";

/// One browser's subscription with its push service. The endpoint is the address to push to and
/// works like a password: anyone who has it can send to the browser (with the keys), so it's never
/// shown and is looked up by its hash.
#[model(table = "web_push_subscriptions", hooks)]
pub struct Subscription {
    pub id: u64,
    #[default]
    pub site_id: u64,
    /// The staff member, for `notices`.
    pub user_id: Option<u64>,
    /// `notices` or `posts`.
    pub audience: String,
    pub endpoint: String,
    pub endpoint_hash: String,
    /// The browser's public key and secret, which each push is encrypted with.
    pub p256dh: String,
    pub auth: String,
    /// For `posts`: the tag ids, as a JSON list; none means every post.
    pub tags: Option<String>,
    pub last_sent_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(Subscription);

impl Subscription {
    pub fn hash(endpoint: &str) -> String {
        hex::encode(Sha256::digest(endpoint.as_bytes()))
    }

    pub fn tag_ids(&self) -> Vec<u64> {
        self.tags
            .as_deref()
            .and_then(|tags| serde_json::from_str(tags).ok())
            .unwrap_or_default()
    }

    /// Whether a post with `tags` is for this subscriber.
    pub fn wants(&self, tags: &[u64]) -> bool {
        let mine = self.tag_ids();
        mine.is_empty() || mine.iter().any(|tag| tags.contains(tag))
    }
}

/// A post already announced, so publishing it again (or editing it) doesn't push it twice.
#[model(table = "web_push_announcements")]
pub struct Announcement {
    pub id: u64,
    pub page_id: u64,
    /// How many subscribers it went to.
    pub sent: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
