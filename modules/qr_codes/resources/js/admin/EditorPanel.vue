<script setup lang="ts">
// A page's QR codes in its editor (modules/qr_codes/src/admin.rs). Each code is a short address,
// /q/{code}, that leads to the page wherever it moves, counted as its own campaign in analytics.
import { router } from '@inertiajs/vue3';
import { computed, reactive, ref } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { QrCodeRow } from '@/shared/types';

// From the module's `editor_panel` (modules/qr_codes/src/lib.rs).
const props = defineProps<{
    pageId: number;
    data: { codes: QrCodeRow[]; live: boolean; locales: string[]; contentLocale: string };
}>();

const { t } = useI18n();

// The select can't offer an empty value, so the page's own language is `OWN` here and `''` sent.
const OWN = 'own';
const form = reactive({ campaign: '', locale: OWN });
const errors = ref<Record<string, string>>({});
const making = ref(false);

const languages = computed(() => [
    { label: t('The page’s own language'), value: OWN },
    ...props.data.locales.map((locale) => ({ label: locale.toUpperCase(), value: locale })),
]);

function image(code: QrCodeRow, format: 'svg' | 'png'): string {
    return `${route('qr_codes.admin.show', { code: code.id })}?format=${format}`;
}

function make(): void {
    router.post(
        route('qr_codes.admin.store'),
        { page_id: props.pageId, campaign: form.campaign, locale: form.locale === OWN ? '' : form.locale },
        {
            preserveScroll: true,
            preserveState: true,
            onStart: () => (making.value = true),
            onError: (problems) => (errors.value = problems),
            onSuccess: () => {
                errors.value = {};
                form.campaign = '';
            },
            onFinish: () => (making.value = false),
        },
    );
}
</script>

<template>
    <UCard class="mt-8 max-w-3xl">
        <template #header>
            <p class="font-medium text-highlighted">{{ t('QR codes') }}</p>
            <p class="text-sm text-muted">
                {{
                    t(
                        'A code leads to this page even after its address changes. Visits through it count as their own campaign in analytics.',
                    )
                }}
            </p>
        </template>

        <UAlert
            v-if="!data.live"
            class="mb-4"
            color="warning"
            variant="subtle"
            icon="i-lucide-triangle-alert"
            :title="t('Codes lead nowhere until this page is published.')"
        />

        <ul v-if="data.codes.length" class="mb-6 divide-y divide-default">
            <li v-for="code in data.codes" :key="code.id" class="flex items-center gap-4 py-3">
                <img
                    :src="image(code, 'svg')"
                    :alt="t('QR code for :address', { address: code.shortUrl })"
                    class="size-20 shrink-0 rounded border border-default bg-white"
                    width="80"
                    height="80"
                />
                <div class="min-w-0 flex-1 text-sm">
                    <p class="font-medium break-all text-highlighted">{{ code.shortUrl }}</p>
                    <p class="text-muted">
                        {{ t('Campaign: :name', { name: code.campaign }) }}
                        <template v-if="code.locale"> · {{ code.locale.toUpperCase() }}</template>
                        · <LocalTime :value="code.createdAt" />
                    </p>
                </div>
                <div class="flex shrink-0 items-center gap-1">
                    <UButton
                        :href="image(code, 'svg')"
                        download
                        label="SVG"
                        icon="i-lucide-download"
                        size="sm"
                        color="neutral"
                        variant="outline"
                        :aria-label="t('Download :address as SVG', { address: code.shortUrl })"
                    />
                    <UButton
                        :href="image(code, 'png')"
                        download
                        label="PNG"
                        icon="i-lucide-download"
                        size="sm"
                        color="neutral"
                        variant="outline"
                        :aria-label="t('Download :address as PNG', { address: code.shortUrl })"
                    />
                    <ConfirmDelete
                        :url="route('qr_codes.admin.destroy', { code: code.id })"
                        :title="t('Remove the code :code?', { code: code.code })"
                        :description="t(`Printed copies of it will lead nowhere. This can’t be undone.`)"
                    />
                </div>
            </li>
        </ul>

        <form class="flex flex-wrap items-end gap-3" @submit.prevent="make">
            <UFormField :label="t('Campaign')" :error="errors.campaign" :hint="t('Optional')" class="min-w-56 flex-1">
                <UInput v-model="form.campaign" :placeholder="t('such as spring flyer')" class="w-full" />
            </UFormField>
            <UFormField v-if="data.locales.length > 1" :label="t('Language')" :error="errors.locale">
                <USelect v-model="form.locale" :items="languages" class="w-56" />
            </UFormField>
            <UButton type="submit" :label="t('Make a code')" icon="i-lucide-qr-code" :loading="making" />
        </form>
    </UCard>
</template>
