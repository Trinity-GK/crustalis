use cms_module_ai::chat::{Call, Turn};
use laravel::db::Json;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;

/// One person's conversation with the assistant. `turns` is what the model has seen, in order;
/// `pending` holds the calls of its last turn while they wait for the person's approval.
#[model(hooks)]
pub struct AssistantConversation {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub user_id: u64,
    pub title: String,
    pub turns: Json<Vec<Turn>>,
    pub pending: Json<Vec<Call>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(AssistantConversation);

impl AssistantConversation {
    /// The conversations of `user_id` on this site, newest first.
    pub fn of(user_id: u64) -> laravel::db::Builder<Self> {
        Self::on_site()
            .filter(Self::user_id.eq(user_id))
            .order_by(Self::updated_at.desc())
    }

    /// Deletes conversations nobody has written in for `days`, on every site.
    pub async fn prune(days: i64) -> laravel::Result<u64> {
        let before = laravel::now().minus(days.max(1).days()).timestamp();
        Self::query().filter(Self::updated_at.lt(before)).delete().await
    }
}

#[factory(AssistantConversation)]
pub struct AssistantConversationFactory;

impl AssistantConversationFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<AssistantConversation> {
        create!(AssistantConversation {
            user_id: 0u64,
            title: "Which drafts are waiting?",
            turns: Json(vec![Turn::User {
                text: "Which drafts are waiting?".to_owned()
            }]),
            pending: Json(Vec::<Call>::new()),
        })
    }
}
