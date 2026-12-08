use laravel::auth::social::Provider;
use laravel::model::model;
use laravel::time::Timestamp;

/// A Google, GitHub or Microsoft account someone signs in with. A person may link several; the
/// provider's ID for them never changes, unlike their email address there.
#[model]
pub struct SocialAccount {
    pub id: u64,
    pub user_id: u64,
    pub provider: Provider,
    pub provider_id: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
