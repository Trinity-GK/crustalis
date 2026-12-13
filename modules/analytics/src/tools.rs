//! The assistant's view of the overview's "Site visits" numbers, over any number of days.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::page_views::{top_campaigns, top_countries, top_pages, top_referrers, totals};
use crate::{VIEW, counting};
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args, limit};

pub const TOOLS: &[Tool] = &[Tool {
    name: "analytics_summary",
    title: "Site visits",
    description: "Page views and visitors over the last N days (30 by default), with the most viewed pages, the sites that sent visitors, their countries, campaigns (utm_ links), each goal's numbers, and the pages with the slowest Core Web Vitals (75th percentile; LCP and INP in milliseconds). Visitors are counted once a day without cookies, so the same person on two days counts twice. Figures are rolled up every few minutes.",
    input: r#"{"type":"object","properties":{"days":{"type":"integer","minimum":1,"maximum":365},"limit":{"type":"integer","minimum":1,"maximum":100,"description":"How many top pages, referrers, countries, campaigns and slow pages (10 by default)."}}}"#,
    effect: Effect::Read,
    permission: Some(VIEW),
    run: summary,
}];

#[derive(Deserialize)]
struct Period {
    days: Option<i64>,
    limit: Option<u64>,
}

fn summary(_user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let period: Period = args(input)?;
        let days = period.days.unwrap_or(30).clamp(1, 365);
        let count = limit(Some(period.limit.unwrap_or(10)));

        Ok(json!({
            "days": days,
            "counting": counting().await?,
            "totals": totals(days).await?,
            "top_pages": top_pages(days, count).await?,
            "top_referrers": top_referrers(days, count).await?,
            "countries": top_countries(days, count).await?,
            "campaigns": top_campaigns(days, count).await?,
            "goals": crate::goals::results(days).await?,
            "slow_pages": crate::vitals::slowest(days, count as usize).await?,
        }))
    })
}
