<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { TypeSettings } from '@/shared/types';

// Which content types members may post, and the limits (modules/submissions/src/admin/types.rs).
const props = defineProps<{ types: TypeSettings[] }>();

const { t } = useI18n();

const forms = Object.fromEntries(
    props.types.map((type) => [
        type.key,
        useForm({ open: type.open, review: type.review, per_day: type.perDay, open_limit: type.openLimit }),
    ]),
);

function save(type: TypeSettings): void {
    forms[type.key]!.put(route('submissions.admin.types.update', { type: type.key }), { preserveScroll: true });
}
</script>

<template>
    <PageMeta :title="t('What members can post')" />
    <div class="max-w-3xl space-y-4">
        <UButton
            :to="route('submissions.admin.index')"
            :label="t('Submissions')"
            icon="i-lucide-arrow-left"
            color="neutral"
            variant="ghost"
            size="sm"
        />
        <p class="text-sm text-muted">
            {{
                t(
                    'Members post entries of the types you open here from their account. Pages are never open to members.',
                )
            }}
        </p>

        <UCard v-for="type in types" :key="type.key">
            <form class="space-y-4" @submit.prevent="save(type)">
                <div class="flex flex-wrap items-center justify-between gap-2">
                    <h2 class="font-semibold text-highlighted">{{ type.plural }}</h2>
                    <span class="text-sm text-muted">{{
                        t(':count entries by members', { count: type.entries })
                    }}</span>
                </div>
                <UAlert
                    v-if="type.unhandled.length"
                    color="neutral"
                    variant="subtle"
                    icon="i-lucide-info"
                    :title="
                        t('Members can’t fill in :fields, so this type can’t be opened to them.', {
                            fields: type.unhandled.join(', '),
                        })
                    "
                />
                <template v-else>
                    <USwitch v-model="forms[type.key]!.open" :label="t('Members can post these')" />
                    <USwitch
                        v-model="forms[type.key]!.review"
                        :label="t('Staff approve each one before it goes live')"
                        :disabled="!forms[type.key]!.open"
                    />
                    <div class="grid gap-4 sm:grid-cols-2">
                        <UFormField
                            :label="t('New ones a member may start a day')"
                            :error="forms[type.key]!.errors.per_day"
                        >
                            <UInputNumber v-model="forms[type.key]!.per_day" :min="1" :max="100" />
                        </UFormField>
                        <UFormField
                            :label="t('Ones not live yet a member may have')"
                            :error="forms[type.key]!.errors.open_limit"
                        >
                            <UInputNumber v-model="forms[type.key]!.open_limit" :min="1" :max="100" />
                        </UFormField>
                    </div>
                    <p v-if="forms[type.key]!.errors.open" class="text-sm text-error">
                        {{ forms[type.key]!.errors.open }}
                    </p>
                    <UButton type="submit" :label="t('Save')" :loading="forms[type.key]!.processing" />
                </template>
            </form>
        </UCard>
    </div>
</template>
