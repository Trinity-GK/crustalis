//! A demo page with a map (`laravel db:seed demo`): two places, listed beside the map as text.

use laravel::model::create;

use cms_kernel::models::User;
use cms_module_pages::models::{Page, PageStatus};

const BODY: &str = "Come and see us in Amsterdam or Tokyo.

```map
place: Amsterdam studio | 52.3676, 4.9041 | Dam 1, 1012 JS Amsterdam
place: Tokyo office | 35.6812, 139.7671 | Marunouchi 1-9-1, Chiyoda, Tokyo
```
";

pub async fn demo() -> laravel::Result<()> {
    let Some(admin) = User::first_where(User::email.eq("demo-admin@example.test")).await? else {
        return Ok(());
    };
    create!(Page {
        author_id: admin.id,
        title: "Find us",
        slug: "find-us",
        excerpt: "Our studio in Amsterdam and our office in Tokyo.",
        body: BODY,
        status: PageStatus::Published,
        published_at: laravel::now(),
    })
    .await?;
    Ok(())
}
