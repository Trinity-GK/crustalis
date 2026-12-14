//! `/api/me` and `/api/pages`, the paths from before 2.1, kept for the clients that use them. They
//! answer as their `/api/v1` paths do; new clients use those.

use laravel::prelude::*;

use cms_kernel::models::User;

use crate::endpoints::{self, ApiPage, Me};

pub async fn me(user: Authenticated<User>) -> laravel::Result<Json<Me>> {
    endpoints::me(user).await
}

pub async fn pages(user: Authenticated<User>) -> laravel::Result<Json<Vec<ApiPage>>> {
    endpoints::pages(user).await
}
