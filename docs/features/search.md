# Search

Search is the **search** module ([modules/search](../../modules/search)), installed by default and in the `blog` and `site` presets. Without it, or with `SEARCH_ENABLED=false`, there's no `/search` page and the header has no magnifier; pages stay indexed either way, so switching it back on needs no reindex.

`/search?q=…` (the magnifier in the site's header) searches live pages and posts: titles first, then excerpts and bodies. Visitors search in their language. Results show a plain-text snippet with the match highlighted. By default it runs on the database and needs no extra service.

## In the admin

Site search needs nothing from staff: a page is searchable once it's live, and drops out when it's unpublished or trashed.

Staff have a separate search: the admin's command palette (Ctrl+K, or ⌘K on a Mac, or **Search…** at the top of the sidebar) finds pages by title or slug, alongside screens and actions.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `SEARCH_ENABLED` | `true` | Serve `/search` and the header's search link |
| `SEARCH_ENGINE` | `database` | `database`, `meilisearch`, `typesense`, `turbopuffer` or `discard` |
| `SEARCH_QUEUE` | `false` | Sync a dedicated engine's index from the queue |
| `SEARCH_PREFIX` | | Prefix index names on a shared search service |

`database` uses a case-insensitive `LIKE`. For typo tolerance or many thousands of pages, switch to Meilisearch or Typesense; the code doesn't change. Their connection settings come from the framework, for example:

```ini
SEARCH_ENGINE=meilisearch
MEILISEARCH_HOST=http://127.0.0.1:7700
MEILISEARCH_KEY=masterKey
```

```ini
SEARCH_ENGINE=typesense
TYPESENSE_HOST=localhost
TYPESENSE_PORT=8108
TYPESENSE_PROTOCOL=http
TYPESENSE_API_KEY=xyz
```

See the framework's search docs (`~/.cargo/registry/src/*/laravel-rust-0.2.0/docs/search.md`) for every engine's settings.

## For developers

`Page` and `PageTranslation` are searchable models. Only published, untrashed pages are indexed ([modules/pages/src/models/page.rs](../../modules/pages/src/models/page.rs)):

```rust
impl Searchable for Page {
    fn indexed(query: Builder<Self>) -> Builder<Self> {
        query.filter(Self::status.eq(PageStatus::Published) & Self::deleted_at.is_null())
    }
}
```

The handler searches translations in the visitor's language first, then pages in their original language, and keeps only live ones ([modules/search/src/site.rs](../../modules/search/src/site.rs)):

```rust
let originals = CmsPage::search(q).limit(LIMIT).get().await?;
```

After switching to a dedicated engine, create its indexes and fill them with what's already in the database:

```sh
cargo run -- search:index
cargo run -- search:import
```

From then on, saves keep the index in step (through the queue with `SEARCH_QUEUE=true`).

## Limits and gotchas

- Queries under two characters return nothing. `%` and `_` match themselves.
- Result pages are `noindex`, and `/search` allows 60 requests a minute per visitor.
- Snippets are plain text, never HTML from page bodies.
- In a [multi-site](multi-site.md) installation the search index isn't filtered by site yet: the handler only shows live pages of the current site, but a dedicated engine holds every site's pages.
- Scheduled pages are indexed once published, but the handler shows only those whose time has come.

## See also

- [Content → Search](../content.md#search), [Configuration → Search](../configuration.md#search), the SEARCH rules in [Business rules](../business-rules.md#search)
- [modules/search/src/site.rs](../../modules/search/src/site.rs), [modules/pages/src/admin/page_search.rs](../../modules/pages/src/admin/page_search.rs)
