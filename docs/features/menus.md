# Menus

The site has two menus: the **Main menu** in the header and the **Footer menu**. Each link points at a page or an address, has a label in each language, an optional icon, and can have a submenu one level deep. Page links follow their page: they use its current address in the visitor's language, and disappear while the page isn't live.

## In the admin

**Add a link**

1. Open **Admin → Menus** and pick the **Main menu** or **Footer menu** tab.
2. In **Add an item**, choose what it links to: a **Page** (**Choose a page**) or a **Link** ("A path like /contact, or https://… or mailto:…").
3. Under **Show under**, keep **Top level**, or pick a top-level item to put the link in its submenu.
4. Fill in **Label**. Each other language has a **Label in :language** field; leave it empty to use the label above.
5. Optionally pick an **Icon**, and tick **Open in a new tab**.
6. Press **Add item**. When editing an item, the button is **Save item**.

**Reorder** with **Move up** and **Move down**. **Edit** changes an item; the bin removes it ("Its submenu is removed with it. The pages they link to stay as they are.").

Until the main menu has items, the header shows a Home link ("Empty: the site shows a Home link until you add items."). An item whose page was deleted shows as **Page removed**. **Choose a page** marks drafts with **(Draft)**; a link to one stays hidden on the site until the page is live.

Header submenus are dropdowns. In the footer, submenu links are listed inline after their parent.

## Settings

Menus have no environment settings. Permission: **Edit the site's menus** (`menus.manage`).

## For developers

Every site page gets the menus in the shared `menus` prop, already in the visitor's language and with links to pages that aren't live left out ([src/support/menus.rs](../../src/support/menus.rs)). The site layout reads it like this:

```ts
// The main menu from the admin (Menus), or a Home link until it has items.
const navigation = computed<MenuLinkData[]>(() =>
    page.props.menus?.main.length
        ? page.props.menus.main
        : [{ label: t('Home'), url: '/', external: false, newTab: false, icon: null, children: [] }],
);
// The footer lists submenus inline, after their parent.
const footerLinks = computed(() => (page.props.menus?.footer ?? []).flatMap((link) => [link, ...link.children]));
```

Each `MenuLink` has `label`, `url`, `external` (it leaves the site, so render a plain `<a>` rather than an Inertia `<Link>`), `newTab`, `icon` and `children`. Icons render with `<Icon :name="link.icon" />`.

In Rust, `menus::for_site(locale)` returns the same `SiteMenus`. It's built through the [page cache](page-cache.md), so a menu edit or any page change refreshes it:

```rust
use cms_kernel::support::{i18n, menus};

let menus = menus::for_site(&i18n::current()).await?;
let first = menus.main.first().map(|link| link.url.clone());
```

**Icons.** Editors pick from [src/support/content_icons.json](../../src/support/content_icons.json) with the admin's icon picker. The build bundles that list and the server refuses any other name. To offer another icon, add its name to the list and rebuild.

## Limits and gotchas

- A label is at most 80 characters.
- A link must be an existing page, a path on the site, an `http(s)` address or `mailto:`. `javascript:` and protocol-relative `//` links are refused.
- Submenus are one level deep. An item with a submenu stays at the top level ("This item has a submenu of its own, so it stays at the top level."). Moving an item to the other menu takes its submenu along.
- Menus are per site in a [multi-site](multi-site.md) installation.
- Every change is in the [audit log](audit-log.md).

## See also

- [Content → Menus](../content.md#menus) and the MENU rules in [Business rules](../business-rules.md#menus)
- [src/http/handlers/admin/menu_items.rs](../../src/http/handlers/admin/menu_items.rs), [resources/js/admin/pages/admin/Menus.vue](../../resources/js/admin/pages/admin/Menus.vue), [resources/js/site/layouts/SiteLayout.vue](../../resources/js/site/layouts/SiteLayout.vue)
