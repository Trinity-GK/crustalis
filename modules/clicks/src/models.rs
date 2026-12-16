use laravel::db::{self, col, values};
use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use ts_rs::TS;

pub const VIEW: &str = "view";
pub const CLICK: &str = "click";

/// A page a visitor opened or something they clicked, in the order they did it. `visitor` is the
/// day's hash (see `site::visitor`), so one visitor's events link up within a day and never across.
#[model(hooks)]
#[derive(TS)]
#[ts(export)]
pub struct ClickEvent {
    pub id: u64,
    #[default]
    #[serde(skip)]
    pub site_id: u64,
    pub day: String,
    pub visitor: String,
    /// `view` or `click`.
    pub kind: String,
    /// The page's path, without its query.
    pub path: String,
    /// What was clicked, like `nav › a` or `main › button#subscribe`.
    pub element: Option<String>,
    /// A link's or button's words, or its `data-goal` name.
    pub label: Option<String>,
    /// Where a clicked link goes: a path on this site, or another site's host.
    pub target: Option<String>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
}

cms_kernel::site_owned!(ClickEvent);

/// One event a browser reported, already reduced to what's kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    pub kind: &'static str,
    pub path: String,
    pub element: Option<String>,
    pub label: Option<String>,
    pub target: Option<String>,
    pub at: Timestamp,
}

/// One visitor's day: when they came and left, and what they did.
#[derive(Debug, Serialize, TS, db::FromRow)]
#[ts(export, rename = "ClickVisitor")]
pub struct Visitor {
    pub visitor: String,
    #[ts(type = "string")]
    pub first_at: Timestamp,
    #[ts(type = "string")]
    pub last_at: Timestamp,
    #[ts(type = "number")]
    pub events: i64,
}

/// What was clicked most on a day.
#[derive(Debug, Serialize, TS, db::FromRow)]
#[ts(export, rename = "ClickTopElement")]
pub struct TopElement {
    pub path: String,
    pub element: Option<String>,
    pub label: Option<String>,
    pub target: Option<String>,
    #[ts(type = "number")]
    pub clicks: i64,
    #[ts(type = "number")]
    pub visitors: i64,
}

impl ClickEvent {
    pub async fn record(site_id: u64, day: &str, visitor: &str, events: &[Recorded]) -> laravel::Result<()> {
        if events.is_empty() {
            return Ok(());
        }

        let rows: Vec<_> = events
            .iter()
            .map(|event| {
                values! {
                    site_id: site_id,
                    day: day,
                    visitor: visitor,
                    kind: event.kind,
                    path: event.path.as_str(),
                    element: event.element.as_deref(),
                    label: event.label.as_deref(),
                    target: event.target.as_deref(),
                    created_at: event.at,
                }
            })
            .collect();
        db::table("click_events").insert(rows).await?;

        Ok(())
    }

    /// The days the current site has events on, newest first.
    pub async fn days() -> laravel::Result<Vec<String>> {
        db::table("click_events")
            .select(["day"])
            .filter(col("site_id").eq(cms_kernel::support::sites::current_id()))
            .distinct()
            .order_by(col("day").desc())
            .pluck("day")
            .await
    }

    /// The current site's visitors on `day`, the most recently active first.
    pub async fn visitors(day: &str, page: u64, per_page: u64) -> laravel::Result<(Vec<Visitor>, u64)> {
        let on_day = || {
            db::table("click_events")
                .filter(col("site_id").eq(cms_kernel::support::sites::current_id()) & col("day").eq(day))
        };

        let total = on_day().select(["visitor"]).distinct().count().await?;
        let visitors = on_day()
            .select((
                "visitor",
                col("created_at").min().alias("first_at"),
                col("created_at").max().alias("last_at"),
                col("*").count().alias("events"),
            ))
            .group_by(["visitor"])
            .order_by(col("created_at").max().desc())
            .order_by("visitor")
            .offset((page.max(1) - 1) * per_page)
            .limit(per_page)
            .get()
            .await?;

        Ok((visitors, total))
    }

    /// Everything `visitor` did on `day` on the current site, in order.
    pub async fn timeline(day: &str, visitor: &str) -> laravel::Result<Vec<Self>> {
        Self::on_site()
            .filter(Self::day.eq(day) & Self::visitor.eq(visitor))
            .order_by(Self::created_at)
            .order_by(Self::id)
            .limit(2000)
            .get()
            .await
    }

    /// Counts of views and clicks on `day`, as `(views, clicks)`.
    pub async fn counts(day: &str) -> laravel::Result<(u64, u64)> {
        let count = |kind: &'static str| Self::on_site().filter(Self::day.eq(day) & Self::kind.eq(kind)).count();

        Ok((count(VIEW).await?, count(CLICK).await?))
    }

    /// The `limit` most clicked elements on `day`.
    pub async fn top_elements(day: &str, limit: u64) -> laravel::Result<Vec<TopElement>> {
        db::table("click_events")
            .select((
                "path",
                "element",
                "label",
                "target",
                col("*").count().alias("clicks"),
                col("visitor").count_distinct().alias("visitors"),
            ))
            .filter(
                col("site_id").eq(cms_kernel::support::sites::current_id())
                    & col("day").eq(day)
                    & col("kind").eq(CLICK),
            )
            .group_by(["path", "element", "label", "target"])
            .order_by(col("*").count().desc())
            .order_by("path")
            .limit(limit)
            .get()
            .await
    }

    /// Deletes events older than `days` days, on every site.
    pub async fn prune(days: i64) -> laravel::Result<u64> {
        let cutoff = laravel::now().minus(days.days()).timestamp();

        db::table("click_events")
            .filter(col("created_at").lt(cutoff))
            .delete()
            .await
    }
}
