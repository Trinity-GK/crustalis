# Translations

A page is written in the site's default language (`APP_LOCALE`) and can have one translation for each other language in `APP_LOCALES`. A translation has its own title, slug, excerpt and body, and lives at `/{locale}/pages/{path}`, for example `/ja/pages/about`. Publishing and the trash follow the original page. The [routes module](addresses.md) can name a language differently in addresses (`/jp/pages/about`) and give the default language a prefix (`/en/pages/about`).

The interface itself (buttons, menus, messages) is translated separately; see [Languages](../languages.md).

## In the admin

1. Save the page in the default language first: the language tabs appear once it exists.
2. In the editor, the tabs above the form are named after the languages. A tick marks a language that already has a translation.
3. Open a language's tab. Until there is one it says "No :language version yet" (for example "No Japanese version yet").
4. Fill in **Title**, **Slug**, **Excerpt** (optional) and **Body**, and press **Save translation**.
5. **View** opens the translation on the site (once the page is published). To remove the translation, press the bin button next to **Save translation** and confirm "Remove the Japanese translation?". Readers in Japanese then see the original page again.

The translation is live exactly when the original is. A writer's translation of a live page waits for approval like any other edit ([Approvals and checks](approvals.md)), and only a publisher may remove a live translation.

**Menus** have a label per language too: **Label in :language** under each item in **Admin → Menus** ([Menus](menus.md)).

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `APP_LOCALE` | `en` | The language pages are written in, at `/pages/…` |
| `APP_LOCALES` | `en,ja` | The languages offered. Each one besides `APP_LOCALE` gets a tab in the editor |

`APP_LOCALES` is the list for the whole installation. On a [multi-site](multi-site.md) installation each site can offer fewer of them, and write its pages in another one first: Admin → System → Sites sets its languages (`sites.locales`) and default language (`sites.default_locale`). Code reads the current site's languages with `i18n::locales()`.

To add a language, copy `resources/lang/ja` to `resources/lang/<code>` and translate it, add the code to `APP_LOCALES`, and add its name to `LANGUAGE_NAMES` in [i18n.ts](../../resources/js/shared/i18n.ts) ([Languages](../languages.md#adding-a-language)).

## For developers

A page's translations are `PageTranslation` rows. `LocalizedPage::best` picks the visitor's language when there's a translation and the original otherwise; the home page, search and menus use it:

```rust
use cms_module_pages::models::{LocalizedPage, PageTranslation};
use cms_kernel::support::i18n;

let translations = PageTranslation::of(&page).await?;
let shown = LocalizedPage::best(page, &translations, &i18n::current());
```

The address of a translation uses the parents' translated slugs where they have them. `Page::url_in(locale, address)` builds it for any content type, so posts get `/ja/blog/{slug}`, with the language named as the [routes module](addresses.md) says.

Writes go through `PUT /admin/pages/{page}/translations/{locale}` and `DELETE` on the same path ([page_translations.rs](../../modules/pages/src/admin/page_translations.rs)). The handler refuses the site's default language and any language the site doesn't offer, and a slug already used by another translation in that language.

## Limits and gotchas

- A translation's slug is unique within its language only.
- Each translation keeps its own [revisions](revisions.md), listed under its language tab in the editor.
- A translation uses its own title and excerpt for search results and link previews, not the original's search title and meta description. It shares the share image and the "Hide from search engines" switch.
- The sitemap lists every version with `hreflang` alternates, and each version links to the others.
- Removing a language from `APP_LOCALES` doesn't delete its translations. Remove them in the editor first if they shouldn't stay reachable.

## See also

- [Content: translations](../content.md#translations), [Languages](../languages.md), PAGE-10 and PAGE-11 in [Business rules](../business-rules.md#pages-content)
- [modules/pages/src/models/page_translation.rs](../../modules/pages/src/models/page_translation.rs), [modules/pages/resources/js/admin/components/PageTranslationForm.vue](../../modules/pages/resources/js/admin/components/PageTranslationForm.vue)
