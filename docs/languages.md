# Languages

English and Japanese ship by default. `APP_LOCALES` lists the offered languages, `APP_LOCALE` the default (the language pages are written in).

## Which language a visitor gets

1. The language a page's address names (`/ja/pages/about`), for that page only, with the [routes module](features/addresses.md)
2. Their choice in this session (the language switcher)
3. A signed-in user's saved language (choosing one while signed in saves it)
4. The best match for the browser's `Accept-Language`
5. `APP_LOCALE`

The routes module can also give a language another name in addresses (`/jp/…`) and the default language a prefix (`/en/…`): see [Addresses](features/addresses.md).

## Catalogs

`resources/lang/<locale>/`:

| File | Holds |
| --- | --- |
| `site.json`, `admin.json` | Interface strings, used as `t('Log in')` in Vue; each bundle gets only its own |
| `server.json` | `attributes` (field names) and `messages`: validation templates, notices, toasts, email text, audit log patterns |

Keys are the English text, so a missing translation shows English. Parameters use `:name`, as in `t('Edit: :title', { title })`.

Server messages: [i18n.rs](../src/support/i18n.rs) matches each validation error back to its English template (`"The :attribute field is required."`) and fills in the translated field name. Catalogs load at startup; restart after editing.

`npm run translations:check` fails when a `t()` string has no translation or a translation drops or invents a `:placeholder`. CI runs it.

## Adding a language

1. Copy `resources/lang/ja` to `resources/lang/<code>` and translate.
2. Add the code to `APP_LOCALES`.
3. Add its name to `LANGUAGE_NAMES` in [i18n.ts](../resources/js/shared/i18n.ts).

## Translated pages

See [Content](content.md#translations). Password reset email uses the user's saved language or the page's.
