use laravel::auth::Auth;
use laravel::prelude::*;
use serde::Deserialize;

use cms_kernel::models::User;

use crate::page_views;

#[derive(Deserialize)]
struct Reached {
    goal: u64,
}

pub async fn store(auth: Auth<User>, request: Request) -> laravel::Result<StatusCode> {
    let body = request.content().map(|bytes| bytes.to_vec()).unwrap_or_default();
    let Ok(reached) = serde_json::from_slice::<Reached>(&body[..body.len().min(super::MOST_BYTES)]) else {
        return Ok(StatusCode::NO_CONTENT);
    };

    if let Some(visit) = page_views::visit(&auth, &request).await? {
        crate::goals::record(reached.goal, &visit.day, &visit.visitor).await?;
    }

    Ok(StatusCode::NO_CONTENT)
}
