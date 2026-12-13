use laravel::auth::Auth;
use laravel::prelude::*;
use serde::Deserialize;

use cms_kernel::models::User;

use crate::page_views;

#[derive(Deserialize)]
struct Report {
    path: String,
    metrics: Vec<Measured>,
}

#[derive(Deserialize)]
struct Measured {
    name: String,
    value: f64,
}

pub async fn store(auth: Auth<User>, request: Request) -> laravel::Result<StatusCode> {
    let body = request.content().map(|bytes| bytes.to_vec()).unwrap_or_default();
    let Ok(report) = serde_json::from_slice::<Report>(&body[..body.len().min(super::MOST_BYTES)]) else {
        return Ok(StatusCode::NO_CONTENT);
    };
    let path: String = report.path.chars().take(255).collect();
    if !path.starts_with('/') || !page_views::is_counted_path(&path) || !crate::vitals_on() {
        return Ok(StatusCode::NO_CONTENT);
    }

    if let Some(visit) = page_views::visit(&auth, &request).await? {
        for measured in report.metrics.iter().take(crate::vitals::METRICS.len()) {
            crate::vitals::record(visit.site_id, &visit.day, &path, &measured.name, measured.value).await?;
        }
    }

    Ok(StatusCode::NO_CONTENT)
}
