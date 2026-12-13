<script setup lang="ts">
import { useForm, usePage } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { useI18n } from '@/shared/i18n';
import type { RateLimit } from '@/shared/types';

const props = defineProps<{ rateLimit: RateLimit | null }>();

const { t } = useI18n();

const form = useForm(
    props.rateLimit ? 'put' : 'post',
    props.rateLimit ? `/admin/rate-limits/${props.rateLimit.id}` : '/admin/rate-limits',
    {
        // A link can suggest the address (`?path=/contact`, from the empty list).
        path: props.rateLimit?.path ?? new URLSearchParams(usePage().url.split('?')[1] ?? '').get('path') ?? '',
        method: props.rateLimit?.method ?? 'any',
        max_requests: props.rateLimit?.max_requests ?? 60,
        per: props.rateLimit?.per ?? 'minute',
        note: props.rateLimit?.note ?? '',
    },
);

const methods = [
    { label: t('All'), value: 'any' },
    { label: t('Reading (GET)'), value: 'get' },
    { label: t('Sending (POST)'), value: 'post' },
];

const periods = [
    { label: t('A minute'), value: 'minute' },
    { label: t('An hour'), value: 'hour' },
    { label: t('A day'), value: 'day' },
];

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="rateLimit ? t('Edit rate limit') : t('New rate limit')" />

    <form class="max-w-2xl space-y-5" @submit.prevent="form.submit({ preserveScroll: true })">
        <UFormField
            :label="t('Address')"
            name="path"
            required
            :help="
                t(
                    'A path on this site, like /contact. End it with /* for everything under it (/blog/*), or use /* for the whole site. The most specific limit applies.',
                )
            "
            :error="form.errors.path"
        >
            <UInput
                v-model="form.path"
                class="w-full font-mono"
                maxlength="255"
                placeholder="/contact"
                @blur="form.validate('path')"
            />
        </UFormField>
        <UFormField :label="t('Requests')" name="method" :error="form.errors.method">
            <USelect v-model="form.method" :items="methods" class="w-full" />
        </UFormField>
        <div class="flex flex-wrap items-start gap-3">
            <UFormField :label="t('Limit per visitor')" name="max_requests" required :error="form.errors.max_requests">
                <UInputNumber v-model="form.max_requests" :min="1" :max="100000" class="w-40" />
            </UFormField>
            <UFormField :label="t('Per')" name="per" :error="form.errors.per">
                <USelect v-model="form.per" :items="periods" class="w-40" />
            </UFormField>
        </div>
        <p class="text-sm text-muted">
            {{
                t(
                    "Each signed-in person, or each IP address for visitors who aren't signed in, is counted on its own. The admin, the API and the files pages load are never limited here.",
                )
            }}
        </p>
        <UFormField :label="t('Note')" name="note" :error="form.errors.note">
            <UTextarea v-model="form.note" class="w-full" :rows="2" maxlength="500" />
        </UFormField>
        <div class="flex gap-2">
            <UButton type="submit" :label="t('Save rate limit')" :loading="form.processing" />
            <UButton :label="t('Back')" color="neutral" variant="outline" to="/admin/rate-limits" />
        </div>
    </form>
</template>
