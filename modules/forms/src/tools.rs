//! The assistant's view of the forms and what visitors sent with them. Submissions live in the
//! contact module's inbox, so reading them takes its permission, as Admin → Messages does.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::MANAGE;
use crate::models::Form;
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args, limit};
use cms_module_contact::models::ContactMessage;

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "forms_list",
        title: "List forms",
        description: "Lists the forms built under Admin → Forms with their fields (label, kind, whether required, choices), where each lives on the site and who is emailed about submissions. A page shows a form with a ```form block naming its slug.",
        input: r#"{"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":100},"offset":{"type":"integer","minimum":0}}}"#,
        effect: Effect::Read,
        permission: Some(MANAGE),
        run: list,
    },
    Tool {
        name: "forms_submissions",
        title: "Read a form's submissions",
        description: "Lists what visitors sent with one form (by id or slug), newest first, with each answer. Use forms_list to find the form.",
        input: r#"{"type":"object","properties":{"id":{"type":"integer"},"slug":{"type":"string"},"limit":{"type":"integer","minimum":1,"maximum":100},"offset":{"type":"integer","minimum":0}}}"#,
        effect: Effect::Read,
        permission: Some(cms_module_contact::READ),
        run: submissions,
    },
];

#[derive(Deserialize)]
struct Page {
    limit: Option<u64>,
    offset: Option<u64>,
}

#[derive(Deserialize)]
struct Which {
    id: Option<u64>,
    slug: Option<String>,
    limit: Option<u64>,
    offset: Option<u64>,
}

fn list(_user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let page: Page = args(input)?;
        let total = Form::on_site().count().await?;
        let items: Vec<Value> = Form::on_site()
            .order_by(Form::name.asc())
            .offset(page.offset.unwrap_or(0))
            .limit(limit(page.limit))
            .get()
            .await?
            .into_iter()
            .map(|form| {
                json!({
                    "id": form.id,
                    "name": form.name,
                    "slug": form.slug,
                    "path": format!("/forms/{}", form.slug),
                    "fields": form.questions(),
                    "success_message": form.success_message,
                    "notify": form.notify_addresses(),
                })
            })
            .collect();
        Ok(json!({ "total": total, "items": items }))
    })
}

fn submissions(_user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let which: Which = args(input)?;
        let form = match (which.id, which.slug) {
            (Some(id), _) => Form::on_site().filter(Form::id.eq(id)).first().await?,
            (None, Some(slug)) => Form::on_site().filter(Form::slug.eq(slug)).first().await?,
            (None, None) => return Err(laravel::abort_with(422, "Say which form: `id` or `slug`.")),
        }
        .ok_or_else(|| laravel::abort(404))?;

        // Submissions name the form they came from (see `site::store`).
        let query = ContactMessage::on_site().filter(ContactMessage::form.eq(form.name.clone()));
        let mut inbox = cms_module_contact::tools::inbox(query, which.limit, which.offset).await?;
        inbox["form"] = json!({ "id": form.id, "name": form.name, "slug": form.slug });
        Ok(inbox)
    })
}
