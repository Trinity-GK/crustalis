<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import ExampleSource from '../../../components/ExampleSource.vue';
import { useSiteUrl } from '@/admin/lib/site';
import { route } from '@/shared/routes';

// What a module adds to content, each a constant or a hook in modules/examples/src/lib.rs. The demos
// are the real screens: this page says where each one shows up and how to try it.
const siteUrl = useSiteUrl();
const recipes = route('pages.admin.entries.index', { content_type: 'recipe' });

const kinds = [
    ['Text', 'Serves'],
    ['Number', 'Minutes'],
    ['Toggle', 'Vegetarian'],
    ['Choice', 'Difficulty'],
    ['Media (many)', 'Photos'],
    ['Reference (many)', 'Related recipes'],
    ['Link', 'Source'],
    ['Colour', 'Card colour'],
    ['Money', 'Cost per serving'],
    ['Markdown', 'Tips'],
    ['Group', 'Ingredients'],
];
</script>

<template>
    <PageMeta title="Example: content modelling" />

    <div class="grid max-w-4xl gap-4 md:grid-cols-2">
        <UCard class="md:col-span-2">
            <p class="mb-1 font-medium">A content type with its own fields</p>
            <p class="text-sm text-muted">
                <code>RECIPE</code> is a <code>ContentType</code> listed in <code>PageHooks::content_types</code>. The
                kernel gives it <Link :href="recipes" class="underline underline-offset-4">its list and editor</Link>, a
                sidebar entry, five permissions and its pages on the site at
                <a :href="siteUrl('/recipes')" target="_blank" class="underline underline-offset-4">/recipes</a>. Its
                fields use one of each kind; each is checked on the server, edited with its own input and shown on the
                recipe's page:
            </p>
            <ul class="mt-2 grid gap-x-6 gap-y-1 text-sm text-muted sm:grid-cols-3">
                <li v-for="[kind, label] in kinds" :key="kind">
                    <span class="text-highlighted">{{ kind }}</span>: {{ label }}
                </li>
            </ul>
        </UCard>

        <UCard class="md:col-span-2">
            <p class="mb-1 font-medium">The same, without code</p>
            <p class="text-sm text-muted">
                <Link href="/admin/content-model" class="underline underline-offset-4">Admin → Content model</Link>
                defines a type for this site from the admin: names, an address, an icon and fields of the same kinds,
                groups included. Try a "Questions" type with an Answer (Markdown) and a Topic (Choice): it gets the same
                list, editor, permissions and pages as Recipes. A "Venues" type with a Phone number, a Postal address
                and Opening hours shows whether each venue is open now, in the site's time zone, and tells search
                engines it's a local business; with the maps module its address can go on a map. Assistants can define
                one with
                <code>content_types_define</code>. Code-declared types like <code>RECIPE</code> suit types a module
                ships; defined ones suit a single site's needs. Globals are defined there too: one set of fields for the
                whole site, such as the demo's <code>company</code>, filled in under
                <Link href="/admin/globals" class="underline underline-offset-4">Admin → Globals</Link> and shown on
                <a :href="siteUrl('/examples')" target="_blank" class="underline underline-offset-4">/examples</a>.
            </p>
        </UCard>

        <UCard>
            <p class="mb-1 font-medium">Translations and history</p>
            <p class="text-sm text-muted">
                Open a recipe and pick a language tab: the title, body and the text fields (Serves, Tips) have a copy
                per language, and so does the Ingredients list, which starts from the original's entries. Numbers, files
                and links are shared. Every save keeps a revision with its fields; Restore brings them back.
            </p>
        </UCard>

        <UCard>
            <p class="mb-1 font-medium">Fields on every page</p>
            <p class="text-sm text-muted">
                <code>PageHooks::page_fields</code> adds an Examples section to
                <Link :href="route('pages.admin.pages.index')" class="underline underline-offset-4"
                    >each page's form</Link
                >: Featured, Subtitle and Tone. A writer's change to them waits for approval with the rest of the page.
            </p>
        </UCard>

        <UCard>
            <p class="mb-1 font-medium">A content check</p>
            <p class="text-sm text-muted">
                <code>PageHooks::content_checks</code> warns about "lorem ipsum" left in a body. Type it into a page and
                the editor's checks panel shows the warning before you publish.
            </p>
        </UCard>

        <UCard>
            <p class="mb-1 font-medium">A block</p>
            <p class="text-sm text-muted">
                <code>PageHooks::blocks</code> turns a <code>```testimonial</code> fence (<code>quote:</code> and
                <code>author:</code> lines) in a page body into a quote, rendered and escaped on the server.
            </p>
        </UCard>

        <UCard class="md:col-span-2">
            <p class="mb-1 font-medium">An AI tool</p>
            <p class="text-sm text-muted">
                <code>Module::tools</code> offers <code>examples_recipes_find</code> to assistants connected under
                <a href="/settings/ai-assistants" class="underline underline-offset-4">Settings → AI assistants</a>
                (the mcp module): recipes by cooking time and whether they're vegetarian. Ask your assistant for a quick
                vegetarian recipe; it reads the rest with <code>content_get</code>, and translates or restores with the
                core's tools, under your permissions.
            </p>
        </UCard>
    </div>

    <ExampleSource
        :files="[
            'modules/examples/src/lib.rs                 (RECIPE, PAGE_FIELDS, content_checks, BLOCKS)',
            'modules/examples/src/tools.rs               (examples_recipes_find)',
            'src/support/content_types.rs                (field kinds and their checks)',
            'src/support/content_model.rs                (types defined in the admin)',
            'src/support/globals.rs                      (globals, and the globals prop of site pages)',
            'resources/js/admin/components/ContentFieldInput.vue, ContentFieldGroup.vue, resources/js/site/components/TypeFields.vue',
            'docs/content-types.md, docs/modules.md, docs/ai-assistants.md',
        ]"
    />
</template>
