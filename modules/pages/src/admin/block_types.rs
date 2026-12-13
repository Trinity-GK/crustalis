//! The blocks the visual editor offers, with the form for each (`support::blocks::types`).

use laravel::prelude::*;

use super::markdown_previews::may_write_pages;
use cms_kernel::models::User;
use cms_kernel::support::blocks::{self, BlockType};

pub async fn index(user: Authenticated<User>) -> laravel::Result<Json<Vec<BlockType>>> {
    laravel::abort_unless(may_write_pages(&user).await?, 403)?;

    Ok(Json(blocks::types()))
}
