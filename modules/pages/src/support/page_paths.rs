//! Pages can sit under other pages, and a page's address spells out the chain:
//! `/pages/about/team`. Every page and translation stores that path, so lists, menus and the
//! sitemap link to it without walking parents; this keeps the stored paths in step whenever a
//! slug or a parent changes. A site has thousands of pages at most, so it simply recomputes them
//! all (two narrow queries) and writes only the rows that changed.

use std::collections::HashMap;

use laravel::db::{self, col};

/// How deep pages may nest. Deeper chains (and loops, which saving refuses anyway) are cut here.
pub const MAX_DEPTH: usize = 8;

pub async fn rebuild() -> laravel::Result<()> {
    let pages: Vec<(i64, Option<i64>, String, String)> = db::table("pages")
        .select(["id", "parent_id", "slug", "path"])
        .get()
        .await?;
    let translations: Vec<(i64, i64, String, String, String)> = db::table("page_translations")
        .select(["id", "page_id", "locale", "slug", "path"])
        .get()
        .await?;

    let tree: HashMap<i64, (Option<i64>, &str)> = pages
        .iter()
        .map(|(id, parent, slug, _)| (*id, (*parent, slug.as_str())))
        .collect();
    let translated: HashMap<(i64, &str), &str> = translations
        .iter()
        .map(|(_, page_id, locale, slug, _)| ((*page_id, locale.as_str()), slug.as_str()))
        .collect();

    for (id, _, _, path) in &pages {
        let wanted = join(&chain(*id, &tree), |page| tree[&page].1);

        if &wanted != path {
            db::table("pages")
                .filter(col("id").eq(*id))
                .update(db::values! { path: wanted })
                .await?;
        }
    }

    for (id, page_id, locale, _, path) in &translations {
        let wanted = join(&chain(*page_id, &tree), |page| {
            translated
                .get(&(page, locale.as_str()))
                .copied()
                .unwrap_or(tree[&page].1)
        });

        if &wanted != path {
            db::table("page_translations")
                .filter(col("id").eq(*id))
                .update(db::values! { path: wanted })
                .await?;
        }
    }

    Ok(())
}

/// Whether `page` (or a new page, for `None`) may be put under `parent`: not under itself or a
/// page below it, and no deeper than [`MAX_DEPTH`].
pub async fn may_nest(page: Option<u64>, parent: u64) -> laravel::Result<bool> {
    // Only the current site's pages may be parents.
    let pages: Vec<(i64, Option<i64>, String)> = db::table("pages")
        .filter(col("site_id").eq(cms_kernel::support::sites::current_id() as i64))
        .select(["id", "parent_id", "slug"])
        .get()
        .await?;
    let tree: HashMap<i64, (Option<i64>, &str)> = pages
        .iter()
        .map(|(id, parent, slug)| (*id, (*parent, slug.as_str())))
        .collect();
    if !tree.contains_key(&(parent as i64)) {
        return Ok(false);
    }
    let above = chain(parent as i64, &tree);

    Ok(above.len() < MAX_DEPTH && page.is_none_or(|page| !above.contains(&(page as i64))))
}

/// `page` and the pages above it, from the top down; stops at a loop or [`MAX_DEPTH`].
fn chain(page: i64, tree: &HashMap<i64, (Option<i64>, &str)>) -> Vec<i64> {
    let mut chain = vec![page];
    let mut current = page;

    while let Some(parent) = tree.get(&current).and_then(|(parent, _)| *parent) {
        if chain.len() >= MAX_DEPTH || chain.contains(&parent) || !tree.contains_key(&parent) {
            break;
        }
        chain.push(parent);
        current = parent;
    }

    chain.reverse();
    chain
}

fn join<'a>(chain: &[i64], slug: impl Fn(i64) -> &'a str) -> String {
    chain.iter().map(|page| slug(*page)).collect::<Vec<_>>().join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chains_run_from_the_top_and_survive_loops() {
        let tree = HashMap::from([
            (1, (None, "about")),
            (2, (Some(1), "team")),
            (3, (Some(4), "a")),
            (4, (Some(3), "b")),
        ]);

        assert_eq!(chain(2, &tree), vec![1, 2]);
        assert_eq!(chain(1, &tree), vec![1]);
        assert_eq!(chain(3, &tree), vec![4, 3]);
        assert_eq!(join(&chain(2, &tree), |page| tree[&page].1), "about/team");
    }
}
