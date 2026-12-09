//! The assistant's view of Admin → Calendar.

use laravel::time::Timestamp;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::admin::calendar::calendar;
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args};

pub const TOOLS: &[Tool] = &[Tool {
    name: "calendar_upcoming",
    title: "Publishing calendar",
    description: "Lists pages and posts published or scheduled to go live between two moments (by default from 30 days ago, at most 45 days at a time), with the 10 that went live last. Use it to see what's coming up or to plan new posts.",
    input: r#"{"type":"object","properties":{"from":{"type":"string","description":"ISO 8601 moment, such as 2026-12-01T00:00:00Z."},"to":{"type":"string","description":"ISO 8601 moment after the last one shown; at most 45 days after from."},"type":{"type":"string","description":"Only this content type, such as page or post."}}}"#,
    effect: Effect::Read,
    permission: None,
    run: upcoming,
}];

#[derive(Deserialize)]
struct Range {
    from: Option<Timestamp>,
    to: Option<Timestamp>,
    #[serde(rename = "type", default)]
    kind: String,
}

fn upcoming(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let range: Range = args(input)?;
        let calendar = calendar(user, range.from, range.to, &range.kind).await?;

        Ok(json!({
            "items": calendar.items,
            "recent": calendar.recent,
            "types": calendar.types,
        }))
    })
}
