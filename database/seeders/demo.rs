//! Demo accounts and content for trying the app locally: `laravel db:seed demo`. Every account uses
//! [`DEMO_PASSWORD`] and has no 2FA, so run with `REQUIRE_STAFF_2FA=false` to open the admin panel.
//! It refuses to run in production.

use laravel::db::seeder;
use laravel::model::create;

use crate::models::{ContentGlobal, Page, PageChange, PageStatus, PageTranslation, Proposal, Role, User};
use crate::support::tags;

/// The password of every demo account. Local test data only.
pub const DEMO_PASSWORD: &str = "Demo-Password-2026";

#[seeder]
pub async fn demo() -> laravel::Result<()> {
    if laravel::config().app.env.is_production() {
        return Err(laravel::Error::msg("the demo seeder never runs in production"));
    }

    if User::first_where(User::email.eq("demo-admin@example.test"))
        .await?
        .is_some()
    {
        return Ok(());
    }

    super::database().await?;
    fill().await
}

/// The demo accounts and content, also the start of the showcase's (`showcase` seeder).
pub(super) async fn fill() -> laravel::Result<()> {
    create!(Role {
        key: "writer",
        name: "Writer",
        description: "Writes and edits pages; a publisher approves changes to live pages.",
        permissions: r#"["admin.access","pages.view","pages.create","pages.edit","media.manage"]"#,
    })
    .await?;

    let admin = account("Ada Admin", "demo-admin@example.test", "admin").await?;
    account("Eddie Editor", "demo-editor@example.test", "editor").await?;
    let writer = account("Wren Writer", "demo-writer@example.test", "writer").await?;
    account("Casey Customer", "demo-customer@example.test", "user").await?;

    let about = create!(Page {
        author_id: admin.id,
        title: "About us",
        slug: "about",
        excerpt: "Who we are and what we do.",
        body: "## Our story\n\nWe build **fast, secure** websites.\n\n- Rust on the server\n- Vue in the browser\n\n```cta\ntitle: Want a site like this?\ntext: Tell us what you need.\nbutton: Get in touch | /contact\n```",
        status: PageStatus::Published,
        published_at: laravel::now(),
    })
    .await?;
    about
        .tags()
        .sync(tags::ids_for(&["Company".to_owned(), "Rust".to_owned()]).await?)
        .await?;

    create!(PageTranslation {
        page_id: about.id,
        locale: "ja",
        title: "私たちについて",
        slug: "about",
        excerpt: "私たちが何者で、何をしているか。",
        body: "## 私たちの歩み\n\n**高速で安全な**ウェブサイトを作っています。",
    })
    .await?;

    PageChange::propose(
        &about,
        "",
        writer.id,
        Proposal {
            title: "About us",
            slug: "about",
            excerpt: Some("Who we are, what we do, and how to reach us.".to_owned()),
            body: "## Our story\n\nWe build **fast, secure** websites.\n\n- Rust on the server\n- Vue in the browser\n\n## Contact\n\nWrite to hello@example.test.\n\n```cta\ntitle: Want a site like this?\ntext: Tell us what you need.\nbutton: Get in touch | /contact\n```",
            fields: None,
            module_fields: None,
        },
    )
    .await?;

    create!(Page {
        author_id: writer.id,
        title: "Spring launch (draft)",
        slug: "spring-launch",
        body: "Coming soon.",
    })
    .await?;

    create!(Page {
        author_id: admin.id,
        title: "Old announcement",
        slug: "old-announcement",
        body: "This page is in the trash.",
        status: PageStatus::Published,
        published_at: laravel::now(),
        deleted_at: laravel::now(),
    })
    .await?;

    // A global every site page gets as `globals.company` (Admin → Globals), with its opening hours
    // in Japanese too.
    create!(ContentGlobal {
        key: "company",
        name: "Company details",
        fields: r#"[{"key":"phone","label":"Phone","kind":"text","max":40,"required":true},{"key":"hours","label":"Opening hours","kind":"markdown","max":2000,"required":false}]"#,
        values: Some(r#"{"phone":"+31 20 123 4567","hours":"Weekdays, **9:00 to 17:00**"}"#.to_owned()),
        translations: Some(r#"{"ja":{"hours":"平日 **9:00〜17:00**"}}"#.to_owned()),
    })
    .await?;

    // Menus (the menus module's table, which the kernel creates): a page link, which follows the
    // page's slug and language, and plain links.
    let site = crate::support::sites::current_id();
    let now = laravel::now();
    for (menu, position, label, labels, url, page_id) in [
        ("main", 0, "Home", r#"{"ja":"ホーム"}"#, Some("/"), None),
        ("main", 1, "About", r#"{"ja":"会社概要"}"#, None, Some(about.id)),
        (
            "footer",
            0,
            "Contact",
            r#"{"ja":"お問い合わせ"}"#,
            Some("/contact"),
            None,
        ),
    ] {
        laravel::db::query!(
            "INSERT INTO menu_items (site_id, menu, position, label, labels, url, page_id, new_tab, created_at, updated_at)
             VALUES ({site}, {menu}, {position}, {label}, {labels}, {url}, {page_id}, false, {now}, {now})"
        )
        .insert()
        .await?;
    }

    Ok(())
}

async fn account(name: &str, email: &str, role: &str) -> laravel::Result<User> {
    create!(User {
        name,
        email,
        role,
        password: DEMO_PASSWORD,
        email_verified_at: laravel::now(),
    })
    .await
}
