//! "Duplicate": a new draft from an existing page, with its text, parent, tags and translations, to
//! start a similar page without retyping it. The copy gets its own free slug in every language and
//! opens in the editor; nothing about it is public until someone publishes it.

use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use serde_json::json;

use crate::admin::pages::only_pages;
use crate::models::{Page, PagePolicy, PageStatus, PageTranslation};
use crate::support::tags;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::content_cache;
use cms_kernel::support::queries::escape_like;

pub async fn store(Authenticated(user): Authenticated<User>, page: Page) -> laravel::Result<Redirect> {
    only_pages(&page)?;
    user.authorize(PagePolicy::create, ()).await?;
    if page.is_trashed() {
        laravel::abort!(404);
    }

    let base = copy_base(&page.slug);
    let taken = Page::on_site()
        .filter(Page::slug.like(format!("{}%", escape_like(&base))))
        .pluck(Page::slug)
        .await?;
    let slug = free_slug(&base, &taken);

    let copy = create!(Page {
        author_id: user.id,
        parent_id: page.parent_id,
        title: format!("{} (copy)", page.title).chars().take(255).collect::<String>(),
        slug,
        excerpt: page.excerpt.clone(),
        body: &page.body,
        content_type: &page.content_type,
        fields: page.fields.clone(),
        seo_title: page.seo_title.clone(),
        seo_description: page.seo_description.clone(),
        seo_image_id: page.seo_image_id,
        noindex: page.noindex,
        status: PageStatus::Draft,
    })
    .await?;

    let tag_names: Vec<String> = page.tags().get().await?.into_iter().map(|tag| tag.name).collect();
    copy.tags().sync(tags::ids_for(&tag_names).await?).await?;

    for translation in PageTranslation::of(&page).await? {
        let base = copy_base(&translation.slug);
        let taken = PageTranslation::query()
            .filter(
                PageTranslation::site_id.eq(copy.site_id)
                    & PageTranslation::locale.eq(&translation.locale)
                    & PageTranslation::slug.like(format!("{}%", escape_like(&base))),
            )
            .pluck(PageTranslation::slug)
            .await?;
        let slug = free_slug(&base, &taken);

        create!(PageTranslation {
            site_id: copy.site_id,
            page_id: copy.id,
            locale: &translation.locale,
            title: &translation.title,
            slug,
            excerpt: translation.excerpt,
            body: &translation.body,
        })
        .await?;
    }

    content_cache::changed().await?;

    Entry::new("page.copied", format!("Copied page “{}”", page.title))
        .by(user.id)
        .on("page", copy.id)
        .with(json!({ "from": page.id }))
        .record()
        .await;

    inertia::flash("toast", "Page copied. You're editing the copy, a draft.")?;

    Ok(Redirect::to(format!("/admin/pages/{}/edit", copy.id)))
}

/// `{slug}-copy`, the start of every name a copy of `slug` may take (kept within 255 characters).
fn copy_base(slug: &str) -> String {
    let slug: String = slug.chars().take(240).collect();
    format!("{}-copy", slug.trim_end_matches('-'))
}

/// `base`, or `base-2`, `base-3`…: the first that isn't `taken`.
fn free_slug(base: &str, taken: &[String]) -> String {
    (1..)
        .map(|attempt| match attempt {
            1 => base.to_owned(),
            n => format!("{base}-{n}"),
        })
        .find(|candidate| !taken.contains(candidate))
        .expect("an unbounded range always has a free name")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_18_copies_take_the_first_free_slug() {
        assert_eq!(free_slug(&copy_base("about"), &[]), "about-copy");
        let taken = ["about-copy".to_owned(), "about-copy-2".to_owned()];
        assert_eq!(free_slug(&copy_base("about"), &taken), "about-copy-3");
        assert!(copy_base(&"a".repeat(300)).len() <= 255);
    }
}
