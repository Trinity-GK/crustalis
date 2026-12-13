<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';

const { t } = useI18n();

const form = useForm('post', route('feature_flags.admin.experiments.store'), { key: '', name: '', goal: '' });

// Kept out of the template: a fence in a template string trips up the formatter.
const example = '```experiment\nkey: hero\n---\n## Book a table tonight\n---\n## Dinner is waiting\n```';

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="t('New experiment')" />

    <form class="max-w-2xl space-y-5" @submit.prevent="form.submit()">
        <UFormField :label="t('Name')" name="name" required :error="form.errors.name">
            <UInput v-model="form.name" class="w-full" maxlength="255" />
        </UFormField>

        <UFormField
            :label="t('Key')"
            name="key"
            required
            :help="t('The experiment block on the page names it, such as hero.')"
            :error="form.errors.key"
        >
            <UInput v-model="form.key" class="w-full font-mono" maxlength="64" />
        </UFormField>

        <UFormField
            :label="t('Goal')"
            name="goal"
            required
            :help="
                t(
                    'What counts as a success: a page reached, such as /contact/thanks; a link clicked, by its full address; a button’s data-goal name; or a form sent, as form:contact.',
                )
            "
            :error="form.errors.goal"
        >
            <UInput v-model="form.goal" class="w-full font-mono" maxlength="255" />
        </UFormField>

        <div class="rounded-lg border border-default p-4 text-sm">
            <p class="mb-2 text-muted">
                {{ t('Then add a block with the versions to a page. A line of --- starts each next version:') }}
            </p>
            <pre class="overflow-x-auto font-mono text-xs">{{ example }}</pre>
            <p class="mt-2 text-muted">
                {{
                    t(
                        'Visitors who agreed to analytics, and signed-in people, each see one version and keep it. Everyone else sees the first. Staff aren’t counted.',
                    )
                }}
            </p>
        </div>

        <div class="flex gap-2">
            <UButton type="submit" :label="t('Start experiment')" :loading="form.processing" />
            <UButton :label="t('Back')" color="neutral" variant="ghost" :to="route('feature_flags.admin.index')" />
        </div>
    </form>
</template>
