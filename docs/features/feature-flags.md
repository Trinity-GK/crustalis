# Feature flags and A/B tests

The `feature_flags` module lets staff switch features on without a deploy, and test versions of a block against a goal. It works like Pennant, GrowthBook or Vercel Flags, but no third party is involved and only counts are kept.

## Flags

Under **Admin → System → Flags** (needs `feature_flags.manage`; admins hold it), **New flag** asks for:

| Field | What it does |
| --- | --- |
| **Key** | What code and blocks ask for, such as `new-pricing`: lowercase letters, numbers, `-` and `_` |
| **Description** | A note for staff |
| **State** | **Off**, **On for everyone**, or **On for some** |
| **Roles** | With **On for some**: signed-in people with these roles |
| **Share of visitors** | With **On for some**: 0 to 100% of visitors |

A share is stable. Each visitor and flag draw one number from 0 to 9,999, the same every time, so raising a rollout from 20% to 50% keeps the first 20% and adds more. Signed-in people count as their account. Guests count only after agreeing to analytics in the consent banner, as the random ID in its cookie. Everyone else, and bots, get only what's on for everyone.

Flags belong to a site: each site of a [multi-site](multi-site.md) install has its own. Every change is in the audit log.

### In a page

A `flag` block shows its Markdown only while its flag is on for the visitor:

````markdown
```flag
key: new-pricing
Our **new prices** start on 1 March.
```
````

### In code and templates

```rust
if cms_module_feature_flags::active("new-pricing").await? {
    // …
}
```

A flag nobody created is off, and every flag is off while the module is. In Vue, `page.props.modules.feature_flags.flags` holds each flag's value for this visitor (`SiteFlags` in the generated types):

```vue
<NewPricing v-if="($page.props.modules.feature_flags as SiteFlags | undefined)?.flags['new-pricing']" />
```

A hidden button doesn't protect the route behind it: check the flag in the handler too.

## Experiments

**New experiment** asks for a name, a key and a goal, which is one of the [analytics goals](analytics.md#in-the-admin): the path of a page reached, such as `/contact/thanks`; a link clicked, by its full address; a `data-goal` name; or a form sent, as `form:contact`. Then put an `experiment` block with that key in a page. A line of `---` starts each next version, up to 10:

````markdown
```experiment
key: hero
---
## Book a table tonight
---
## Dinner is waiting
```
````

Versions are Markdown. For a block inside a version, open the experiment with four backticks.

Each counted visitor sees one version and keeps it. Counted visitors are signed-in people and visitors who agreed to analytics, as for flags. The rest see the first version. Staff see a version but aren't counted, and bots aren't either. The browser reports a view once per visitor, then a conversion if they reach the goal afterwards. The server works out the version from the visitor's number itself, so a browser can't pick one. Only counts are stored: visitors and conversions per version.

The experiment's page shows each version's visitors, conversions, rate and its **chance of beating A**, from a two-proportion z-test. Wait for a chance above 95% (or below 5%), with a few hundred visitors per version, before you choose. **Keep** ends the experiment. Each page with the block then gets that version's Markdown in place of the block, saved as an edit with the page before in its revisions. Removing an experiment deletes its counts, and its blocks show their first version.

Pages are built once for everyone, so a block holds all its versions and the module's script on the site picks one. Until it has, a flag's content is hidden and an experiment shows its first version, so a visitor in version B may glimpse A for a moment. The other versions are in the page's HTML: don't put anything secret in them.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `FEATURE_FLAGS_ENABLED` | `true` | Off: every flag is off and each experiment block shows its first version |

Remove it with `npm run module:remove feature_flags`. Its tables `feature_flags`, `experiments` and `experiment_results` stay.

## How it's built

- [modules/feature_flags/src/flags.rs](../../modules/feature_flags/src/flags.rs): who the visitor is, their numbers, and what's on for them.
- [blocks.rs](../../modules/feature_flags/src/blocks.rs): the blocks, and replacing a block with the kept version.
- [results.rs](../../modules/feature_flags/src/results.rs): counting and the chance of beating A.
- [FooterItem.vue](../../modules/feature_flags/resources/js/site/FooterItem.vue): the site script that picks versions and reports views and conversions.

These use three general module features: blocks may keep `data-<module>-…` attributes ([Markdown and blocks](markdown-and-blocks.md)), a module's `resources/css/site.css` is in the site bundle, and `Module::plain_cookies` lets the server read a cookie the browser writes ([Modules](../modules.md)).
