//! Comments as a download, with the page each is on.

use laravel::prelude::*;

use crate::admin::{CommentFilters, filtered};
use crate::models::Comment;
use cms_kernel::modules::exports::Table;
use cms_module_pages::models::Page;

pub async fn table(request: &Request) -> laravel::Result<Table> {
    let filters: CommentFilters = request.query().await?;
    let comments = filtered(&filters).order_by(Comment::id.desc()).get().await?;
    let pages = Page::find_many(comments.iter().map(|comment| comment.page_id).collect::<Vec<_>>()).await?;

    let mut table = Table::new(&["Posted", "Page", "Name", "Email", "Status", "Language", "Comment"]);
    for comment in comments {
        let page = pages
            .iter()
            .find(|page| page.id == comment.page_id)
            .map(|page| page.title.clone());
        table.push(vec![
            comment.created_at.into(),
            page.into(),
            comment.name.into(),
            comment.email.into(),
            comment.status.into(),
            comment.locale.into(),
            comment.body.into(),
        ]);
    }

    Ok(table)
}
