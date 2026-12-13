//! What experiments count: per version, the visitors who saw it and those who then reached the goal.
//! The version is worked out here from the visitor's number, never taken from the browser.

use laravel::db::{self, col, values};
use laravel::model::update;
use serde::Serialize;
use ts_rs::TS;

use crate::flags;
use crate::models::Experiment;

/// Most versions an experiment block may have.
pub const MOST_VERSIONS: i32 = 10;

/// Counts a view (`versions` is how many the block has) or a conversion of the running experiment
/// `key` for the current visitor. `false` when they don't count.
pub async fn record(key: &str, versions: Option<i32>) -> laravel::Result<bool> {
    let Some(visitor) = flags::visitor() else {
        return Ok(false);
    };
    if flags::is_staff() {
        return Ok(false);
    }
    let Some(mut experiment) = Experiment::on_site().filter(Experiment::key.eq(key)).first().await? else {
        return Ok(false);
    };
    if experiment.ended_at.is_some() {
        return Ok(false);
    }
    if experiment.versions == 0 {
        match versions {
            Some(versions) if (2..=MOST_VERSIONS).contains(&versions) => {
                update!(experiment { versions: versions }).await?;
            }
            _ => return Ok(false),
        }
    }

    let version = (flags::bucket(key, &visitor) % experiment.versions as u32) as i64;
    let (visitors, conversions) = if versions.is_some() { (1i64, 0i64) } else { (0, 1) };
    db::table("experiment_results")
        .upsert(
            values! { experiment_id: experiment.id, version: version, visitors: visitors, conversions: conversions },
            ["experiment_id", "version"],
            values! {
                visitors: col("experiment_results.visitors") + db::excluded("visitors"),
                conversions: col("experiment_results.conversions") + db::excluded("conversions"),
            },
        )
        .await?;

    Ok(true)
}

/// One version's numbers, and how likely it is to do better than the first.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ExperimentVersionResult")]
pub struct VersionResult {
    pub version: i32,
    pub visitors: i64,
    pub conversions: i64,
    /// Conversions per visitor, 0 to 1.
    pub rate: f64,
    /// For versions after the first: the chance, 0 to 1, that it converts better than the first.
    pub chance: Option<f64>,
}

pub async fn of(experiment: &Experiment) -> laravel::Result<Vec<VersionResult>> {
    let rows: Vec<(i64, i64, i64)> = db::table("experiment_results")
        .filter(col("experiment_id").eq(experiment.id))
        .select(("version", "visitors", "conversions"))
        .get()
        .await?;
    let count = experiment
        .versions
        .max(rows.iter().map(|row| row.0 as i32 + 1).max().unwrap_or(0));
    let numbers = |version: i32| {
        rows.iter()
            .find(|row| row.0 == version as i64)
            .map_or((0, 0), |row| (row.1, row.2))
    };
    let first = numbers(0);

    Ok((0..count)
        .map(|version| {
            let (visitors, conversions) = numbers(version);
            VersionResult {
                version,
                visitors,
                conversions,
                rate: if visitors > 0 {
                    conversions as f64 / visitors as f64
                } else {
                    0.0
                },
                chance: (version > 0)
                    .then(|| chance_better(first, (visitors, conversions)))
                    .flatten(),
            }
        })
        .collect())
}

/// The chance that `b` converts better than `a`, each `(visitors, conversions)`, from a
/// two-proportion z-test; `None` until both have visitors and someone converted.
pub fn chance_better(a: (i64, i64), b: (i64, i64)) -> Option<f64> {
    let (na, ca) = (a.0 as f64, a.1 as f64);
    let (nb, cb) = (b.0 as f64, b.1 as f64);
    if na == 0.0 || nb == 0.0 {
        return None;
    }
    let pooled = (ca + cb) / (na + nb);
    let error = (pooled * (1.0 - pooled) * (1.0 / na + 1.0 / nb)).sqrt();
    if error == 0.0 {
        return None;
    }
    let z = (cb / nb - ca / na) / error;

    Some(normal_cdf(z))
}

fn normal_cdf(z: f64) -> f64 {
    0.5 * (1.0 + erf(z / std::f64::consts::SQRT_2))
}

/// Abramowitz and Stegun 7.1.26, good to about 1e-7.
fn erf(x: f64) -> f64 {
    let sign = x.signum();
    let x = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * x);
    let poly =
        t * (0.254_829_592 + t * (-0.284_496_736 + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));

    sign * (1.0 - poly * (-x * x).exp())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chance_grows_with_the_difference_and_the_visitors() {
        assert_eq!(chance_better((0, 0), (10, 1)), None);
        assert_eq!(chance_better((10, 0), (10, 0)), None);
        let even = chance_better((100, 10), (100, 10)).unwrap();
        assert!((even - 0.5).abs() < 1e-9, "{even}");
        let some = chance_better((100, 10), (100, 15)).unwrap();
        let more = chance_better((1000, 100), (1000, 150)).unwrap();
        assert!(some > 0.8 && some < 0.9, "{some}");
        assert!(more > 0.99, "{more}");
        assert!(chance_better((100, 15), (100, 10)).unwrap() < 0.2);
    }
}
