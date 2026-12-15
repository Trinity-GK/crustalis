//! The assistant's tools for Admin → Reports, through the same checks as the screen.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::MANAGE;
use crate::admin::{parse_key, resolve, rows};
use crate::models::{OPEN, Report, SUSPEND};
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args};

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "reports_list",
        title: "Read what members reported",
        description: "Lists what members reported on this site and is still open, most reported first: what it is, its text, its author, how many reported it and why, their notes (never who reported), and the actions staff may take. Each subject's key is what reports_resolve takes.",
        input: r#"{"type":"object","properties":{}}"#,
        effect: Effect::Read,
        permission: Some(MANAGE),
        run: list,
    },
    Tool {
        name: "reports_resolve",
        title: "Resolve reports",
        description: "Resolves the open reports of one subject, by its key from reports_list, with one of the actions reports_list offers for it: the subject's own actions (such as hide or remove), or \"none\" to leave it as it is. Suspending the author is left to staff in Admin → Reports, as it asks for their password. Every reporter is told the outcome.",
        input: r#"{"type":"object","properties":{"subject":{"type":"string","maxLength":200},"action":{"type":"string","maxLength":64}},"required":["subject","action"]}"#,
        effect: Effect::Write,
        permission: Some(MANAGE),
        run: settle,
    },
];

fn list(user: &User, _input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let reports = Report::on_site()
            .filter(Report::status.eq(OPEN))
            .order_by(Report::id.desc())
            .limit(5_000)
            .get()
            .await?;
        Ok(json!({ "subjects": rows(reports, user).await? }))
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Settle {
    subject: String,
    action: String,
}

fn settle(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let settle: Settle = args(input)?;
        let (module, kind, id) = parse_key(&settle.subject)
            .ok_or_else(|| laravel::abort_with(404, "No such subject: use a key from reports_list."))?;
        if settle.action == SUSPEND {
            return Err(laravel::abort_with(
                403,
                "Suspending an author asks for the person's password, so it's done in Admin → Reports.",
            ));
        }
        let done = resolve(user, &module, &kind, id, &settle.action).await?;
        Ok(json!({ "done": done }))
    })
}
