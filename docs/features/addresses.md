# Addresses

The `routes` module manages how the site's addresses are built. It covers three things:

- **Languages in addresses.** It can give the default language a prefix too (`/en/pages/about`), or give a language another name than its code (`/jp/…` instead of `/ja/…`). A page whose address names a language also shows the interface in that language.
- **Slugs.** It sets the rules for slugs made from titles: the longest slug, words to leave out, and what a title without Latin letters gets.
- **Mistyped addresses.** An address that finds nothing is tried again without a trailing slash, doubled slashes and capital letters.

Without the module, addresses work as before: the default language has no prefix, other languages use their code (`/ja/pages/about`), and slugs follow the built-in rules below.

## Addresses and languages

Pages are written in the site's default language and live at `/pages/{path}`, posts at `/blog/{path}`, and other content types under their own prefix. A translation adds its language in front: `/ja/pages/{path}` ([Translations](translations.md)). The routes module changes that prefix:

| `.env` | Addresses |
| --- | --- |
| *(nothing set)* | `/pages/about`, `/ja/pages/about` |
| `ROUTES_LANGUAGE_NAMES=ja:jp` | `/pages/about`, `/jp/pages/about` |
| `ROUTES_LANGUAGE_PREFIX=all` | `/en/pages/about`, `/ja/pages/about` |
| both | `/en/pages/about`, `/jp/pages/about` |

Old addresses keep working. Every other form of an item's address answers with a permanent redirect (`301`) to the current one:

- `/ja/…` once Japanese is named `jp`.
- `/pages/…` once every language has a prefix.
- `/en/pages/…` while the default language has none.

Links in the site, the language switcher, `hreflang` tags, the sitemap, feeds, search results, menus and webhooks all use the current form.

**The interface follows the address.** On `/jp/pages/about` the site's buttons and menus are in Japanese too, whatever the visitor chose before. This applies to that page only: it doesn't change their choice. Addresses without a language (the home page, `/search`) keep the visitor's language. Set `ROUTES_ADDRESS_LANGUAGE=false` to always keep the visitor's choice.

The language rules are set in `.env`, not in the admin. Every address depends on them, so every process (the site, the admin, the queue worker that sends webhooks and builds feeds) must build the same ones. After changing them, restart the site. On its first start with new rules it marks every site's cached content out of date, so the new addresses show at once.

## Slugs

A slug is the last part of an item's address: `about` in `/pages/about`. In the editor the **Slug** follows the **Title** as you type, until you change it yourself. Slugs are lowercase letters `a`–`z`, digits and single dashes.

- Accented letters are spelled out: `Crème brûlée` becomes `creme-brulee`, `Straße` becomes `strasse`.
- Full-width letters and digits count as Latin ones: `ＡＢＣ` becomes `abc`.
- Other scripts are left out. A title with no Latin letters or digits at all, such as `会社概要`, gets a fallback, because a reading of kanji can't be guessed. Type a slug of your own for those, such as `company`.

The same rules make the slugs for the AI assistant's new pages, for imports and for the demo content.

**In the admin.** **Admin → Settings → Routes** has the slug rules for the current site:

| Setting | Default | Effect |
| --- | --- | --- |
| **Slug for a title without Latin letters** | The type and random letters | `page-k3x9q2ab`, or today's date: `2026-12-14` |
| **Longest slug** | 80 | 20 to 200 characters. A longer slug ends at the last whole word that fits |
| **Words to leave out of slugs** | *(none)* | Separated by commas, such as `a, an, the, of`. A title made only of them keeps them |
| **Tidy mistyped addresses** | On | See below |

Without the module, slugs can be up to 200 characters, keep every word, and fall back to the type and random letters.

These rules only make suggestions. A slug staff type is kept as it is, and existing slugs never change.

## Mistyped addresses

When a content item's address finds nothing, the module tries it tidied:

- Lowercased: `/Pages/About` becomes `/pages/about`, `/JA/Blog/Launch` becomes `/ja/blog/launch`.
- Doubled slashes collapsed and a trailing slash dropped: `//pages/about/` becomes `/pages/about`.

When a live item is at the tidied address, the visitor is redirected there (`301`), with the query string. Otherwise the address stays a `404`, counted by the [404 log](redirects.md) if that module is installed, rather than becoming a redirect to another `404`. Only `GET` and `HEAD` requests on the public site are tidied, and only when nothing answered, so a working page never costs anything. Other addresses (`/Search`, `/old-page/`) are left as they are. Switch tidying off with **Tidy mistyped addresses**.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `ROUTES_ENABLED` | `true` | Apply the language rules below, the slug settings and tidying. `false` makes addresses work as without the module |
| `ROUTES_LANGUAGE_PREFIX` | `others` | `others`: only languages other than the default have a prefix. `all`: every language has one |
| `ROUTES_LANGUAGE_NAMES` | *(empty)* | Other names for languages in addresses, as `code:name` pairs separated by commas: `ja:jp,zh:cn` |
| `ROUTES_ADDRESS_LANGUAGE` | `true` | Show the interface in the language an item's address names |

A name must be 2 to 20 lowercase letters, digits and dashes, starting and ending with a letter or digit. It must belong to a language in `APP_LOCALES` and can't be:

- another language's code.
- another language's name.
- the start of other addresses: a content type's prefix (`pages`, `blog`…) or one of the site's own (`admin`, `api`, `login`, `search`…).

In turn, a content type defined in the admin can't take a language's name as its address.

A name that breaks these rules is left out, so its language keeps its code. `laravel doctor` and **Admin → System** report it, along with an unknown `ROUTES_LANGUAGE_PREFIX`.

Remove the module with `npm run module:remove routes`. It has no tables. Addresses go back to the defaults: `/en/…` redirects to the address without it, but a language's name (`/jp/…`) no longer answers. The same goes for `ROUTES_ENABLED=false`.

## For developers

The pages module builds and serves every content address with [addresses.rs](../../modules/pages/src/support/addresses.rs), and makes slugs with [slugs.rs](../../modules/pages/src/support/slugs.rs). Both ask the installed modules for their rules through two [`PageHooks`](../modules.md#page-hooks) methods, which the routes module implements ([lib.rs](../../modules/routes/src/lib.rs)):

```rust
impl PageHooks for Routes {
    fn language_addresses(&self) -> Option<LanguageAddresses> {
        Some(language::rules(laravel::config().section::<RoutesConfig>()))
    }

    fn slug_rules(&self) -> SlugRulesFuture<'_> {
        Box::pin(async { /* read from the module's settings */ })
    }
}
```

Build an item's address with `Page::url_in(locale, address)` or `ContentType::path(locale, address)`, never by formatting the language in yourself: they apply the rules. `addresses::locale_of(segment)` reads a first path segment back into a language. Make slugs with `slugs::generate(title, kind)` (the site's rules) or `slugs::from_title(title, &SlugRules::default())` (the built-in ones).

The editor asks `GET /admin/slug-suggestions?title=…&content_type=…` for its suggestion (`SlugSuggestion { slug, fallback }`). It needs `PagePolicy::view_any` and allows 240 requests a minute.

The interface language comes from the kernel's `i18n::use_address_language(locale)`. Module web middleware calls it before the kernel's `set_locale` runs, and it applies to that request only. The module's middleware ([language.rs](../../modules/routes/src/language.rs), [tidy.rs](../../modules/routes/src/tidy.rs)) runs for public requests only and checks `ROUTES_ENABLED` itself.

## Limits and gotchas

- Slugs are ASCII only. A title in Japanese or another non-Latin script gets the fallback unless staff type a slug.
- The language rules are per installation. On a [multi-site](multi-site.md) installation every site uses the same names. A site that doesn't offer a language ignores its name.
- Changing the language rules changes every translated address at once. A language's code always redirects to its name, but an earlier name doesn't: after renaming `jp` to `nihon`, `/jp/…` is a `404`. Search engines also take a while to catch up. Choose names before launch.
- Tidying lowercases ASCII letters only, and leaves percent-encoded addresses as they are. It only tidies content items' addresses, because only for those can it tell that the tidy address answers.

## See also

- [Translations](translations.md), [Languages](../languages.md), ROUTES rules in [Business rules](../business-rules.md#addresses)
- [modules/routes/src](../../modules/routes/src), [modules/pages/src/support/addresses.rs](../../modules/pages/src/support/addresses.rs), [modules/pages/src/support/slugs.rs](../../modules/pages/src/support/slugs.rs)
