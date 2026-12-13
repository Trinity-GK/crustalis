//! Core Web Vitals measured in visitors' browsers: how long the largest content took to show (LCP),
//! how quickly the page answered clicks and keys (INP), and how much it shifted while loading
//! (CLS). Each report is kept for a day or two, then rolled up into the 75th percentile per page
//! and day, which is how Google judges a page.

use std::collections::BTreeMap;

use laravel::db::{self, col, values};
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::support::sites;

use crate::page_views::since;

/// A metric's name, its good and poor limits (Google's), and the largest value believed.
pub struct Metric {
    pub name: &'static str,
    pub good: f64,
    pub poor: f64,
    pub most: f64,
}

pub const METRICS: [Metric; 3] = [
    Metric {
        name: "LCP",
        good: 2500.0,
        poor: 4000.0,
        most: 120_000.0,
    },
    Metric {
        name: "INP",
        good: 200.0,
        poor: 500.0,
        most: 120_000.0,
    },
    Metric {
        name: "CLS",
        good: 0.1,
        poor: 0.25,
        most: 100.0,
    },
];

pub fn metric(name: &str) -> Option<&'static Metric> {
    METRICS.iter().find(|metric| metric.name == name)
}

/// Keeps one measurement; `false` for an unknown metric or an impossible value.
pub async fn record(site_id: u64, day: &str, path: &str, name: &str, value: f64) -> laravel::Result<bool> {
    let Some(metric) = metric(name) else {
        return Ok(false);
    };
    if !value.is_finite() || value < 0.0 || value > metric.most {
        return Ok(false);
    }
    db::table("web_vitals")
        .insert(values! {
            site_id: site_id,
            day: day,
            path: path,
            metric: metric.name,
            value: value,
            created_at: laravel::now().timestamp(),
        })
        .await?;

    Ok(true)
}

#[derive(db::FromRow)]
struct Measured {
    site_id: i64,
    path: String,
    metric: String,
    value: f64,
}

/// The nearest-rank 75th percentile of sorted values.
pub fn p75(sorted: &[f64]) -> Option<f64> {
    let rank = (sorted.len() as f64 * 0.75).ceil() as usize;
    sorted.get(rank.max(1) - 1).copied()
}

/// Recounts each day that still has raw measurements, then deletes those from before yesterday.
pub async fn aggregate(yesterday: &str) -> laravel::Result<()> {
    let days: Vec<String> = db::table("web_vitals").select(["day"]).distinct().pluck("day").await?;

    for day in &days {
        let measured: Vec<Measured> = db::table("web_vitals")
            .select(["site_id", "path", "metric", "value"])
            .filter(col("day").eq(day.as_str()))
            .get()
            .await?;
        let mut groups: BTreeMap<(i64, String, String), Vec<f64>> = BTreeMap::new();
        for row in measured {
            groups
                .entry((row.site_id, row.path, row.metric))
                .or_default()
                .push(row.value);
        }
        let rows: Vec<_> = groups
            .into_iter()
            .filter_map(|((site_id, path, metric), mut values)| {
                values.sort_by(f64::total_cmp);
                let p75 = p75(&values)?;
                Some(values! {
                    site_id: site_id,
                    day: day.as_str(),
                    path: path,
                    metric: metric,
                    p75: p75,
                    samples: values.len() as i64,
                })
            })
            .collect();

        db::transaction(async |_| {
            db::table("web_vital_totals")
                .filter(col("day").eq(day.as_str()))
                .delete()
                .await?;
            for chunk in rows.chunks(200) {
                db::table("web_vital_totals").insert(chunk.to_vec()).await?;
            }

            Ok(())
        })
        .await?;
    }

    db::table("web_vitals")
        .filter(col("day").lt(yesterday))
        .delete()
        .await?;

    Ok(())
}

/// One page's 75th percentiles over a period, in milliseconds (CLS has no unit).
#[derive(Debug, Default, Serialize, TS)]
#[ts(export, rename = "AnalyticsSlowPage")]
pub struct SlowPage {
    pub path: String,
    pub lcp: Option<f64>,
    pub inp: Option<f64>,
    pub cls: Option<f64>,
    /// LCP measurements behind it.
    #[ts(type = "number")]
    pub samples: i64,
}

#[derive(db::FromRow)]
struct Total {
    path: String,
    metric: String,
    p75: f64,
    samples: i64,
}

/// The `count` pages with the slowest LCP over the last `days` days. Each day's 75th percentile
/// counts by how many visits measured it.
pub async fn slowest(days: i64, count: usize) -> laravel::Result<Vec<SlowPage>> {
    let totals: Vec<Total> = db::table("web_vital_totals")
        .select(["path", "metric", "p75", "samples"])
        .filter(col("site_id").eq(sites::current_id()) & col("day").ge(since(days)))
        .get()
        .await?;

    let mut sums: BTreeMap<(String, String), (f64, i64)> = BTreeMap::new();
    for total in totals {
        let sum = sums.entry((total.path, total.metric)).or_default();
        sum.0 += total.p75 * total.samples as f64;
        sum.1 += total.samples;
    }

    let mut pages: BTreeMap<String, SlowPage> = BTreeMap::new();
    for ((path, metric), (weighted, samples)) in sums {
        let value = (samples > 0).then(|| weighted / samples as f64);
        let page = pages.entry(path.clone()).or_insert_with(|| SlowPage {
            path,
            ..SlowPage::default()
        });
        match metric.as_str() {
            "LCP" => {
                page.lcp = value;
                page.samples = samples;
            }
            "INP" => page.inp = value,
            "CLS" => page.cls = value,
            _ => {}
        }
    }

    let mut pages: Vec<SlowPage> = pages.into_values().filter(|page| page.lcp.is_some()).collect();
    pages.sort_by(|a, b| b.lcp.unwrap_or_default().total_cmp(&a.lcp.unwrap_or_default()));
    pages.truncate(count);

    Ok(pages)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_75th_percentile_is_the_nearest_rank() {
        assert_eq!(p75(&[]), None);
        assert_eq!(p75(&[5.0]), Some(5.0));
        assert_eq!(p75(&[1.0, 2.0, 3.0, 4.0]), Some(3.0));
        assert_eq!(p75(&[1.0, 2.0, 3.0, 4.0, 5.0]), Some(4.0));
    }
}
