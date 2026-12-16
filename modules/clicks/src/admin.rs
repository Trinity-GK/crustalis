//! Admin → Clicks: the visitors of a day, and one visitor's path through the site that day.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::ClickEvent;

const PER_PAGE: u64 = 50;

#[laravel::query]
pub struct DayFilter {
    day: Option<String>,
    page: Option<u64>,
}

/// The day asked for, if it's a date, else today.
fn day_of(asked: Option<&str>) -> String {
    asked
        .filter(|day| day.len() == 10 && day.chars().all(|char| char.is_ascii_digit() || char == '-'))
        .map_or_else(|| laravel::now().format("%Y-%m-%d").to_string(), str::to_owned)
}

pub async fn index(Query(filter): Query<DayFilter>) -> laravel::Result<Page> {
    let day = day_of(filter.day.as_deref());
    let page = filter.page.unwrap_or(1).max(1);

    let (visitors, total) = ClickEvent::visitors(&day, page, PER_PAGE).await?;
    let (views, clicks) = ClickEvent::counts(&day).await?;

    Ok(inertia::render(
        "admin/clicks/Index",
        props! {
            "day" => day.clone(),
            "days" => ClickEvent::days().await?,
            "visitors" => visitors,
            "total" => total,
            "currentPage" => page,
            "perPage" => PER_PAGE,
            "views" => views,
            "clicks" => clicks,
            "topElements" => ClickEvent::top_elements(&day, 10).await?,
            "retentionDays" => crate::config().retention_days,
        },
    ))
}

pub async fn show(Params(visitor): Params<String>, Query(filter): Query<DayFilter>) -> laravel::Result<Page> {
    let day = day_of(filter.day.as_deref());
    let events = ClickEvent::timeline(&day, &visitor).await?;
    if events.is_empty() {
        laravel::abort!(404);
    }

    Ok(inertia::render(
        "admin/clicks/Show",
        props! { "day" => day, "visitor" => visitor, "events" => events },
    ))
}
