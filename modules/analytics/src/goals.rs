//! Goals staff set under Admin → System → Goals: a page reached, a link or button clicked, or a
//! form sent. A page goal is read from the page views. The others are reported by the visitor's
//! browser (`site::goals`) and kept like views, as the day and the visitor's daily hash, then rolled
//! up by `analytics:aggregate`.

use laravel::cache;
use laravel::db::{self, col};
use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use cms_kernel::support::sites;

use crate::page_views::since;

pub const PAGE: &str = "page";
pub const CLICK: &str = "click";
pub const FORM: &str = "form";
pub const KINDS: [&str; 3] = [PAGE, CLICK, FORM];

/// Most goals a site may have.
pub const MOST: u64 = 50;

#[model(table = "analytics_goals", hooks)]
#[derive(TS)]
#[ts(export, rename = "AnalyticsGoal")]
pub struct Goal {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub name: String,
    /// `page`, `click` or `form`.
    pub kind: String,
    /// The path for `page`; a link's address or a `data-goal` name for `click`; the form's slug
    /// for `form`.
    pub target: String,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(Goal);

impl Goal {
    /// What the browser reports when it's reached: the `click` target, or `form:<slug>`.
    pub fn event(&self) -> Option<String> {
        match self.kind.as_str() {
            CLICK => Some(self.target.clone()),
            FORM => Some(format!("form:{}", self.target)),
            _ => None,
        }
    }
}

/// A goal the browser reports, for the site's script.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, rename = "AnalyticsReportedGoal")]
pub struct Reported {
    pub id: u64,
    pub event: String,
}

fn cache_key() -> String {
    format!("analytics:goals:{}", sites::current_id())
}

/// The site's goals the browser reports, read once and kept until they change.
pub async fn reported() -> laravel::Result<Vec<Reported>> {
    let key = cache_key();
    if let Some(goals) = cache::get::<Vec<Reported>>(&key).await? {
        return Ok(goals);
    }

    let goals: Vec<Reported> = Goal::on_site()
        .filter(Goal::kind.ne(PAGE))
        .order_by(Goal::id)
        .get()
        .await?
        .into_iter()
        .filter_map(|goal| goal.event().map(|event| Reported { id: goal.id, event }))
        .collect();
    cache::put(&key, goals.clone(), 1.hours()).await?;

    Ok(goals)
}

/// Forgets the site's cached goals after one is added or removed.
pub async fn changed() -> laravel::Result<()> {
    cache::forget(&cache_key()).await?;

    Ok(())
}

/// Counts goal `id` reached by `visitor` today, when it's one of the current site's.
pub async fn record(id: u64, day: &str, visitor: &str) -> laravel::Result<bool> {
    if !reported().await?.iter().any(|goal| goal.id == id) {
        return Ok(false);
    }
    db::table("analytics_goal_hits")
        .insert(laravel::db::values! {
            goal_id: id,
            day: day,
            visitor: visitor,
            created_at: laravel::now().timestamp(),
        })
        .await?;

    Ok(true)
}

/// Recounts each day that still has raw hits, then deletes hits from before yesterday.
pub async fn aggregate(yesterday: &str) -> laravel::Result<()> {
    let days: Vec<String> = db::table("analytics_goal_hits")
        .select(["day"])
        .distinct()
        .pluck("day")
        .await?;

    for day in &days {
        db::transaction(async |_| {
            db::table("analytics_goal_totals")
                .filter(col("day").eq(day.as_str()))
                .delete()
                .await?;
            db::table("analytics_goal_totals")
                .insert_using(
                    ["goal_id", "day", "conversions", "visitors"],
                    db::table("analytics_goal_hits")
                        .select((
                            "goal_id",
                            "day",
                            col("*").count().alias("conversions"),
                            col("visitor").count_distinct().alias("visitors"),
                        ))
                        .filter(col("day").eq(day.as_str()))
                        .group_by(["goal_id", "day"]),
                )
                .await?;

            Ok(())
        })
        .await?;
    }

    db::table("analytics_goal_hits")
        .filter(col("day").lt(yesterday))
        .delete()
        .await?;

    Ok(())
}

/// A goal's numbers over a period.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "AnalyticsGoalResult")]
pub struct GoalResult {
    #[serde(flatten)]
    #[ts(flatten)]
    pub goal: Goal,
    /// Times it was reached; for a page goal, the page's views.
    #[ts(type = "number")]
    pub conversions: i64,
    /// Visitors who reached it, once a day each, like the site's visitors.
    #[ts(type = "number")]
    pub visitors: i64,
}

#[derive(Debug, Default, db::FromRow)]
struct Sums {
    conversions: Option<i64>,
    visitors: Option<i64>,
}

/// Every goal of the current site with its numbers over the last `days` days.
pub async fn results(days: i64) -> laravel::Result<Vec<GoalResult>> {
    let goals = Goal::on_site().order_by(Goal::name).limit(MOST).get().await?;
    let mut results = Vec::with_capacity(goals.len());

    for goal in goals {
        let sums: Sums = if goal.kind == PAGE {
            db::table("page_view_totals")
                .select((
                    col("views").sum().alias("conversions"),
                    col("visitors").sum().alias("visitors"),
                ))
                .filter(
                    col("site_id").eq(goal.site_id) & col("path").eq(goal.target.as_str()) & col("day").ge(since(days)),
                )
                .first()
                .await?
        } else {
            db::table("analytics_goal_totals")
                .select((
                    col("conversions").sum().alias("conversions"),
                    col("visitors").sum().alias("visitors"),
                ))
                .filter(col("goal_id").eq(goal.id) & col("day").ge(since(days)))
                .first()
                .await?
        }
        .unwrap_or_default();

        results.push(GoalResult {
            goal,
            conversions: sums.conversions.unwrap_or_default(),
            visitors: sums.visitors.unwrap_or_default(),
        });
    }

    Ok(results)
}
