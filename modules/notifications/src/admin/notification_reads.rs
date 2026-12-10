//! "Mark all as read".

use laravel::db;
use laravel::prelude::*;

use cms_kernel::models::User;

use crate::delivery;

pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    db::table("notifications")
        .filter(db::col("user_id").eq(user.id))
        .filter(db::col("read_at").is_null())
        .update(db::values! { read_at: laravel::now().timestamp() })
        .await?;
    delivery::changed(user.id).await?;

    Ok(Redirect::back())
}
