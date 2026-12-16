//! The site's workflows (`assistant.manage`): instructions saved once, which anyone with
//! `assistant.use` starts from the assistant on any admin page.

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::AssistantWorkflow;
use cms_kernel::http::precognition::Form;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;

#[laravel::input]
#[validate(authenticated)]
pub struct WorkflowInput {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(required, max_length(10000))]
    instructions: String,
}

pub async fn index() -> laravel::Result<Page> {
    let workflows = AssistantWorkflow::on_site()
        .order_by(AssistantWorkflow::name)
        .get()
        .await?;

    Ok(inertia::render("admin/assistant/workflows/Index", props! { workflows }))
}

pub async fn create() -> Page {
    inertia::render(
        "admin/assistant/workflows/Form",
        props! { "workflow" => None::<AssistantWorkflow> },
    )
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Form(input): Form<WorkflowInput>,
) -> laravel::Result<Redirect> {
    let workflow = create!(AssistantWorkflow {
        name: input.name.trim(),
        instructions: input.instructions.trim(),
    })
    .await?;
    Entry::new(
        "assistant.workflow_created",
        format!("Added the assistant workflow “{}”", workflow.name),
    )
    .by(user.id)
    .on("assistant_workflow", workflow.id)
    .record()
    .await;
    inertia::flash("toast", "Workflow added. Staff start it from the assistant.")?;

    Ok(redirect!(index))
}

pub async fn edit(workflow: AssistantWorkflow) -> Page {
    inertia::render(
        "admin/assistant/workflows/Form",
        props! { "workflow" => Some(workflow) },
    )
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut workflow: AssistantWorkflow,
    Form(input): Form<WorkflowInput>,
) -> laravel::Result<Redirect> {
    update!(workflow {
        name: input.name.trim(),
        instructions: input.instructions.trim(),
    })
    .await?;
    Entry::new(
        "assistant.workflow_updated",
        format!("Changed the assistant workflow “{}”", workflow.name),
    )
    .by(user.id)
    .on("assistant_workflow", workflow.id)
    .record()
    .await;
    inertia::flash("toast", "Workflow saved.")?;

    Ok(redirect!(index))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    workflow: AssistantWorkflow,
) -> laravel::Result<Redirect> {
    let (id, name) = (workflow.id, workflow.name.clone());
    workflow.delete().await?;
    Entry::new(
        "assistant.workflow_deleted",
        format!("Removed the assistant workflow “{name}”"),
    )
    .by(user.id)
    .on("assistant_workflow", id)
    .record()
    .await;
    inertia::flash("toast", "Workflow deleted.")?;

    Ok(redirect!(index))
}
