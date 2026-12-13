//! The pages module's sample content: the default seeder's welcome page, the demo's pages, global
//! and menu links (`laravel db:seed demo`), and a showcase's blog in English and Japanese.

use laravel::model::create;
use laravel::prelude::*;

use crate::models::{ContentGlobal, Page, PageChange, PageRevision, PageStatus, PageTranslation, Proposal};
use crate::support::tags;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;

/// The default seeder's page, added once.
pub async fn seed() -> laravel::Result<()> {
    if Page::on_site()
        .filter(Page::slug.eq("welcome"))
        .first()
        .await?
        .is_none()
    {
        create!(Page {
            title: "Welcome",
            slug: "welcome",
            excerpt: "Your new Laravel Rust CMS is up and running.",
            body: "This page was created by the database seeder.\n\nLog in as an editor or admin to edit it from the admin panel.",
            status: PageStatus::Published,
            published_at: laravel::now(),
        })
        .await?;
    }

    Ok(())
}

/// Pages in every state (live and translated, waiting for approval, a draft, in the trash), a
/// global and the menus' links, written by the demo accounts.
pub async fn demo() -> laravel::Result<()> {
    let admin = account("demo-admin@example.test").await?;
    let writer = account("demo-writer@example.test").await?;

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
        fields: r#"[{"key":"phone","label":"Phone","kind":"text","max":40,"required":true},{"key":"hours","label":"Opening hours","kind":"long_text","max":2000,"required":false}]"#,
        values: Some(r#"{"phone":"+31 20 123 4567","hours":"Weekdays, 9:00 to 17:00"}"#.to_owned()),
        translations: Some(r#"{"ja":{"hours":"平日 9:00〜17:00"}}"#.to_owned()),
    })
    .await?;

    // Menus (the menus module's table, which the kernel creates): a page link, which follows the
    // page's slug and language, and plain links.
    let site = cms_kernel::support::sites::current_id();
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

/// Posts as English title, Japanese title, tags and how many days ago each went out.
const POSTS: &[(&str, &str, &[&str], i64)] = &[
    (
        "Why we moved our sites to Rust",
        "サイトをRustに移行した理由",
        &["Rust", "Engineering"],
        2,
    ),
    (
        "Five minutes to a translated page",
        "5分でページを翻訳する",
        &["Guides", "Languages"],
        6,
    ),
    (
        "Approvals without the email chains",
        "メールのやり取りなしで承認",
        &["Guides", "Teams"],
        11,
    ),
    (
        "What our editors asked for this year",
        "今年編集者から寄せられた要望",
        &["Company"],
        19,
    ),
    (
        "Images that crop themselves",
        "自動でトリミングされる画像",
        &["Media", "Guides"],
        27,
    ),
    (
        "A faster blog, measured",
        "計測で見る、より速いブログ",
        &["Engineering"],
        38,
    ),
    (
        "Plugins that can't break your site",
        "サイトを壊さないプラグイン",
        &["Plugins", "Engineering"],
        52,
    ),
    ("Hello from our new home", "新しいサイトへようこそ", &["Company"], 75),
];

/// A blog for the showcase, with translations, tags, saved versions and a scheduled post.
pub async fn showcase() -> laravel::Result<()> {
    let admin = account("demo-admin@example.test").await?;

    for (index, (title, title_ja, labels, days)) in POSTS.iter().enumerate() {
        let slug = slug(title);
        let body = format!(
            "## {title}\n\nA post written for the showcase. Everything here is made up, and nothing you change is saved.\n\n- Written in Markdown\n- Translated into Japanese\n- Tagged {}\n",
            labels.join(", ")
        );
        let post = create!(Page {
            author_id: admin.id,
            content_type: "post",
            title: *title,
            slug: slug.as_str(),
            excerpt: format!("{title}: a short summary for lists and search."),
            body: body.as_str(),
            status: PageStatus::Published,
            published_at: laravel::now().minus(days.days()),
        })
        .await?;
        let names: Vec<String> = labels.iter().map(|label| (*label).to_owned()).collect();
        post.tags().sync(tags::ids_for(&names).await?).await?;
        create!(PageTranslation {
            page_id: post.id,
            locale: "ja",
            title: *title_ja,
            slug: slug.as_str(),
            excerpt: format!("{title_ja}の概要。"),
            body: format!("## {title_ja}\n\nショーケース用の記事です。内容はすべて架空で、変更は保存されません。"),
        })
        .await?;
        // A few saved versions, so the revisions panel has something to compare.
        for _ in 0..(index % 3) {
            PageRevision::snapshot(&post, Some(admin.id)).await?;
        }
        Entry::new("page.published", format!("Published {title}"))
            .by(admin.id)
            .on("page", post.id)
            .record()
            .await;
    }

    create!(Page {
        author_id: admin.id,
        content_type: "post",
        title: "Coming next month",
        slug: "coming-next-month",
        excerpt: "Scheduled, so it goes out by itself.",
        body: "This post is scheduled.",
        status: PageStatus::Published,
        published_at: laravel::now().plus(12.days()),
    })
    .await?;

    Ok(())
}

async fn account(email: &str) -> laravel::Result<User> {
    User::first_where(User::email.eq(email))
        .await?
        .ok_or_else(|| laravel::Error::msg("the demo accounts are missing"))
}

fn slug(title: &str) -> String {
    let mut slug = String::new();
    for c in title.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    slug.trim_end_matches('-').to_owned()
}
