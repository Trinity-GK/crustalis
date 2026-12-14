---
name: cms-admin-feature
description: Recipe for adding a staff screen or CRUD resource to the admin panel of this CMS (route, permission, policy, handler, Nuxt UI page, navigation, audit log, toasts, translations, tests). Use when asked to add or change anything under /admin.
---

# Adding an admin feature

Follow `cms-conventions` throughout. Model a real example on `modules/admin/src/settings.rs` (form) and `modules/accounts/src/admin/users.rs` (list + CRUD), with pages in each module's `resources/js/admin/pages/admin/`. The admin panel itself is the `admin` module; a module's screens register only while it serves the admin (`role.serves_admin()`).

## 1. Permission and policy

- Add a variant to `Permission` (key like `reports.view`) if existing ones don't fit; it appears in the roles editor. Grant it to the built-in roles in the roles migration/seed only if they should have it.
- Put a `#[policy]` struct next to the model; check with `user.authorize(ReportPolicy::view, &report).await?`. The UI hiding a button is never the check.

## 2. Routes (`admin()` in `src/routes/web.rs`)

```rust
route
    .middleware(require_permission(Permission::ReportsView))
    .group(|route| {
        route.get("/reports", admin::reports::index);
        route.post("/reports", admin::reports::store).middleware(precognitive);
    });
```

- Sensitive actions (other users' data, destructive admin changes): add `require_password` (sudo mode).
- Uploads and expensive endpoints: add `Throttle::per_minute(n).bucket("name")`.
- Route params must match the handler's model argument name (`{page_change}` for `page_change: PageChange`).

## 3. Handler

- Lists: paginate (`.paginate(20).await?.with_query_string()`), filters via `#[laravel::query]` + `Query<T>`.
- Forms: `#[laravel::input]` struct holds the only copy of the rules; take `Form<T>` (from `crate::http::precognition`) for live validation.
- After a change: `Entry::new("report.created", format!("Created report “{}”", name)).by(user.id).on("report", id).record().await;` then `inertia::flash("toast", "Report created.")?;` and `Ok(redirect!(index))`.
- Every new audit description needs a Japanese pattern in `server.json` and an entry in `tests/kernel/audit_translations.rs`.
- Data that updates while open: a live prop (see `cms-realtime`).

## 4. Vue page (Nuxt UI, components auto-imported)

```vue
<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import PageActions from '@/admin/components/PageActions.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { Report } from '@/shared/types';

defineProps<{ reports: Report[] }>();
const { t } = useI18n();
const form = useForm('post', route('admin.reports.store'), { name: '' });
</script>

<template>
    <PageMeta :title="t('Reports')" />
    <PageActions><UButton :label="t('New report')" icon="i-lucide-plus" /></PageActions>
    <form @submit.prevent="form.submit({ preserveScroll: true })">
        <UFormField :label="t('Name')" name="name" :error="form.errors.name">
            <UInput v-model="form.name" @blur="form.validate('name')" />
        </UFormField>
    </form>
</template>
```

- The persistent `AdminLayout` is applied automatically by page name; don't wrap pages in it.
- After approve/restore-style actions that replace server state, visit with `preserveState: false`.

## 5. Navigation

For one of the admin module's own screens, add an `entry(…)` in `modules/admin/resources/js/admin/layouts/AdminLayout.vue`, exposing the flag in `Can` (`src/http/middleware/handle_inertia_requests.rs`). For a site's own staff page, return the entry from `resources/js/admin/nav.ts`, a `ModuleNav` like a module's. For a module's screen, return the entry from the module's `resources/js/admin/nav.ts`, checking `props.auth.permissions` (docs/modules.md, "Admin sidebar"); the pages module's nav.ts is the example.

## 6. Tests (`tests/<area>.rs`)

Cover: allowed role succeeds, missing permission gets 403, validation errors (`assert_invalid`), the audit entry, and the rule in `docs/business-rules.md` (add a rule ID and name the test after it). Staff users in tests: `User::factory().editor().with_two_factor().create().await?`. Tests that open `/admin` screens carry `#[cfg(module = "admin")]` (or gate their file at its `mod` line): the `minimal` and `headless` presets run the tests without the admin module.

## 7. AI tools

Whatever an editor can do on the new screen, an AI assistant connected through the mcp module should be able to do too, unless it handles credentials or sign-in. Put the work in one function with no HTTP types (the pages module's `support::translating::save`, `menu_items::add`), which the handler and the tool both call. Then add a `Tool` (core: `src/tools/`; module: its `tools.rs`, listed in `Module::tools`) as [module-api.md](../../../docs/module-api.md#ai-tools) describes, list it in `docs/ai-assistants.md`, and test it with `app::tools::call`. A module that deliberately offers no tools goes under "Modules without tools" in that doc, with its reason; `mcp_19` checks.

Then run `cms-verify`.
