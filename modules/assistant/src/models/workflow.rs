use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use ts_rs::TS;

/// Instructions staff save once, such as "find images without alt text and describe them", and
/// start from the assistant on any admin page.
#[model(hooks)]
#[derive(TS)]
#[ts(export)]
pub struct AssistantWorkflow {
    pub id: u64,
    #[default]
    #[serde(skip)]
    pub site_id: u64,
    pub name: String,
    pub instructions: String,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(AssistantWorkflow);

#[factory(AssistantWorkflow)]
pub struct AssistantWorkflowFactory;

impl AssistantWorkflowFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<AssistantWorkflow> {
        create!(AssistantWorkflow {
            name: "Missing alt text",
            instructions: "Find images in the media library without alt text and write it for each.",
        })
    }
}
