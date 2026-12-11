//! The fake data a showcase runs on (`SHOWCASE_MODE=true`, src/support/showcase.rs): the demo
//! accounts and content, more people, a blog in English and Japanese, revisions and an audit
//! trail, then each module's own (`Module::showcase`). Dates are relative to now, so "3 days ago"
//! always reads right. It refuses to run anywhere but a showcase's throwaway database.

use laravel::db::seeder;
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::{Page, PageRevision, PageStatus, PageTranslation, User};
use crate::support::audit::Entry;
use crate::support::tags;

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

/// People besides the demo accounts: name and role; the last two are suspended.
const PEOPLE: &[(&str, &str)] = &[
    ("Mina Sato", "editor"),
    ("Jonas Weber", "writer"),
    ("Priya Nair", "writer"),
    ("Tom Okafor", "user"),
    ("Lena Novak", "user"),
    ("Kenji Watanabe", "editor"),
    ("Sofia Rossi", "user"),
    ("Ali Hassan", "user"),
    ("Emma Brown", "user"),
    ("Yuki Tanaka", "user"),
    ("Noah Kim", "user"),
    ("Chloe Martin", "user"),
    ("Mateo Garcia", "user"),
    ("Hana Ito", "user"),
    ("Oscar Lind", "user"),
    ("Spam Bot", "user"),
    ("Old Contractor", "writer"),
];

#[seeder]
pub async fn showcase() -> laravel::Result<()> {
    if !crate::support::showcase::is_on() {
        return Err(laravel::Error::msg(
            "the showcase seeder only runs in showcase mode (SHOWCASE_MODE=true), on its own database",
        ));
    }

    super::database().await?;
    super::demo::fill().await?;
    let admin = User::first_where(User::email.eq("demo-admin@example.test"))
        .await?
        .ok_or_else(|| laravel::Error::msg("the demo accounts are missing"))?;

    for (index, (name, role)) in PEOPLE.iter().enumerate() {
        let email = format!("{}@example.test", name.to_lowercase().replace(' ', "."));
        let mut person = create!(User {
            name: *name,
            email: email.as_str(),
            role: *role,
            password: super::DEMO_PASSWORD,
            email_verified_at: laravel::now().minus((index as i64 * 9 + 3).days()),
        })
        .await?;
        if index + 2 >= PEOPLE.len() {
            update!(person {
                suspended_at: laravel::now().minus(4.days())
            })
            .await?;
        }
    }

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

    for (event, description) in [
        ("user.created", "Created Mina Sato"),
        ("role.updated", "Changed the Writer role"),
        ("settings.updated", "Changed the site settings"),
        ("media.uploaded", "Uploaded team-photo.jpg"),
    ] {
        Entry::new(event, description).by(admin.id).record().await;
    }

    crate::modules::showcase().await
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
