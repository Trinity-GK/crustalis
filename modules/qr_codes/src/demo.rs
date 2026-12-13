//! Demo QR codes (`laravel db:seed demo`): a code for the welcome page, as a flyer would print it,
//! and a page with a `qr` block.

use laravel::model::create;

use cms_kernel::models::User;
use cms_module_pages::models::{Page, PageStatus};

use crate::codes::QrCode;

const BODY: &str = "Print this page and put it up by the door: the code leads to our welcome page.

```qr
link: /pages/welcome
caption: Scan to read about us
```
";

pub async fn demo() -> laravel::Result<()> {
    let Some(admin) = User::first_where(User::email.eq("demo-admin@example.test")).await? else {
        return Ok(());
    };
    if let Some(welcome) = Page::live().filter(Page::slug.eq("welcome")).first().await? {
        QrCode::make(&welcome, "", "Demo flyer", admin.id).await?;
    }
    create!(Page {
        author_id: admin.id,
        title: "Scan me",
        slug: "scan-me",
        excerpt: "A QR code block, ready to print.",
        body: BODY,
        status: PageStatus::Published,
        published_at: laravel::now(),
    })
    .await?;
    Ok(())
}
