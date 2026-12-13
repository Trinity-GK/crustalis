//! A demo page with a PDF (`laravel db:seed demo`): a menu with a table, and PDF links switched on
//! for pages, so it gets a "Download as PDF" button.

use std::collections::BTreeMap;

use laravel::model::create;

use cms_kernel::models::User;
use cms_kernel::modules::settings;
use cms_module_pages::models::{Page, PageStatus};

const BODY: &str =
    "Served from noon until three, every day but Monday. Everything is made in our kitchen the same morning.

## Starters

| Dish | Notes | Price |
|:--|:--|--:|
| Soup of the day | Ask us | €6.50 |
| Bruschetta | *Tomato, basil* | €7.00 |

## Mains

| Dish | Notes | Price |
|:--|:--|--:|
| Mushroom risotto | Vegetarian | €16.00 |
| Fish of the day | **Grilled**, with greens | €19.50 |

> Tell us about allergies when you order.
";

pub async fn demo() -> laravel::Result<()> {
    let Some(admin) = User::first_where(User::email.eq("demo-admin@example.test")).await? else {
        return Ok(());
    };
    create!(Page {
        author_id: admin.id,
        title: "Lunch menu",
        slug: "lunch-menu",
        excerpt: "What we cook at lunch, with prices. Download it as a PDF to print.",
        body: BODY,
        status: PageStatus::Published,
        published_at: laravel::now(),
    })
    .await?;
    settings::save("pdf", &BTreeMap::from([("types", "page".to_owned())])).await
}
