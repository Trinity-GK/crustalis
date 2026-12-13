<script setup lang="ts">
import { router, useForm, useHttp } from '@inertiajs/vue3';
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import MarkdownEditor from '@modules/pages/resources/js/admin/components/MarkdownEditor.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { NewsletterAudience, NewsletterCampaign, NewsletterTag } from '@/shared/types';

// Server side: modules/newsletter/src/admin/campaigns.rs. `tracking` lists only the levels the
// site allows (Admin → Settings → Email); a campaign can track less, never more.
const props = defineProps<{
    campaign: NewsletterCampaign | null;
    filter: NewsletterAudience;
    languages: string[];
    templates: { key: string; name: string }[];
    tags: NewsletterTag[];
    sources: { value: string; label: string }[];
    tracking: string[];
    defaults: { tracking: string; utm: boolean };
    audiences: { id: number; name: string; locale: string | null; audience: NewsletterAudience }[];
}>();

const { t } = useI18n();

// Select options can't have an empty value, so "all languages" is `all` here and null on the server.
const form = useForm(
    props.campaign ? 'put' : 'post',
    props.campaign
        ? route('newsletter.admin.campaigns.update', { campaign: props.campaign.id })
        : route('newsletter.admin.campaigns.store'),
    {
        subject: props.campaign?.subject ?? '',
        body: props.campaign?.body ?? '',
        locale: props.campaign?.locale ?? 'all',
        template: props.campaign?.template_key ?? props.templates[0]?.key ?? 'newsletter',
        audience: {
            tags: [...props.filter.tags],
            sources: [...props.filter.sources],
            confirmedFrom: props.filter.confirmedFrom ?? '',
            confirmedUntil: props.filter.confirmedUntil ?? '',
        },
        tracking: props.campaign?.tracking ?? props.defaults.tracking,
        utm: props.campaign?.utm ?? props.defaults.utm,
        format: props.campaign?.format ?? 'markdown',
    },
);

const languages = computed(() => [
    { label: t('All languages'), value: 'all' },
    ...props.languages.map((code) => ({ label: code, value: code })),
]);
const templates = computed(() => props.templates.map((template) => ({ label: template.name, value: template.key })));
const tags = computed(() => props.tags.map((tag) => ({ label: tag.name, value: tag.id })));
const trackingLabels: Record<string, string> = {
    off: 'Off',
    counts: 'Counts only: opens and clicks, nothing about who',
    person: 'Per person: also who opened and clicked',
};
const tracking = computed(() => props.tracking.map((value) => ({ label: t(trackingLabels[value] ?? value), value })));

type Counted = {
    locale: string | null;
    audience: { tags: number[]; sources: string[]; confirmedFrom: string | null; confirmedUntil: string | null };
};

function counted(): Counted {
    return {
        locale: form.locale === 'all' ? null : form.locale,
        audience: {
            ...form.audience,
            confirmedFrom: form.audience.confirmedFrom || null,
            confirmedUntil: form.audience.confirmedUntil || null,
        },
    };
}

// The live count: how many confirmed subscribers the audience has now.
const counter = useHttp<Counted, { count: number }>('post', route('newsletter.admin.audience_counts.store'), counted());
const count = ref<number | null>(null);

async function recount(): Promise<void> {
    Object.assign(counter, counted());
    try {
        count.value = (await counter.submit()).count;
    } catch {
        // Offline or throttled: keep the last count; sending counts again.
    }
}

let timer: ReturnType<typeof setTimeout> | undefined;
watch(
    () => [form.locale, form.audience],
    () => {
        clearTimeout(timer);
        timer = setTimeout(recount, 300);
    },
    { deep: true },
);
onMounted(recount);
onBeforeUnmount(() => clearTimeout(timer));

// Switching to MJML starts from the template with the Markdown already in it (admin/campaign_mjml.rs);
// switching back can't turn MJML into Markdown, so it starts over.
const formats = computed(() => [
    { label: t('Markdown, in the template'), value: 'markdown' },
    { label: t('MJML, the whole email'), value: 'mjml' },
]);
const converter = useHttp<{ template: string; body: string; locale: string | null }, { mjml: string }>(
    'post',
    route('newsletter.admin.campaign_mjml.store'),
    { template: '', body: '', locale: null },
);

async function chooseFormat(format: string): Promise<void> {
    if (format === form.format) return;
    if (format === 'markdown') {
        if (form.body.trim() && !window.confirm(t('Switch back to Markdown? The MJML is cleared.'))) return;
        form.body = '';
        form.format = 'markdown';
        return;
    }
    Object.assign(converter, { template: form.template, body: form.body, locale: counted().locale });
    try {
        form.body = (await converter.submit()).mjml;
        form.format = 'mjml';
    } catch {
        form.setError('template', t('That template could not be opened as MJML.'));
    }
}

// Saved audiences (admin/audiences.rs): picking one fills in the language and filter below.
const savedId = ref<number | undefined>(undefined);
const saved = computed(() => props.audiences.map((audience) => ({ label: audience.name, value: audience.id })));

watch(savedId, (id) => {
    const chosen = props.audiences.find((audience) => audience.id === id);
    if (!chosen) return;
    form.locale = chosen.locale ?? 'all';
    form.audience = {
        tags: [...chosen.audience.tags],
        sources: [...chosen.audience.sources],
        confirmedFrom: chosen.audience.confirmedFrom ?? '',
        confirmedUntil: chosen.audience.confirmedUntil ?? '',
    };
});

// The audience dialogs: naming one to save, and confirming a deletion.
const audienceDialog = ref<'name' | 'delete' | null>(null);
const audienceName = ref('');
const currentAudience = computed(() => props.audiences.find((audience) => audience.id === savedId.value));

function startSavingAudience(): void {
    audienceName.value = currentAudience.value?.name ?? '';
    audienceDialog.value = 'name';
}

function saveAudience(): void {
    const name = audienceName.value.trim();
    if (!name) return;
    router.post(
        route('newsletter.admin.audiences.store'),
        { name, ...counted() },
        { preserveScroll: true, preserveState: true, onSuccess: () => (audienceDialog.value = null) },
    );
}

function deleteAudience(): void {
    const current = currentAudience.value;
    if (!current) return;
    router.delete(route('newsletter.admin.audiences.destroy', { saved_audience: current.id }), {
        preserveScroll: true,
        preserveState: true,
        onSuccess: () => {
            savedId.value = undefined;
            audienceDialog.value = null;
        },
    });
}

function save(): void {
    form.transform((data) => ({ ...data, ...counted() })).submit({ preserveScroll: true });
}

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="props.campaign ? t('Edit campaign') : t('New campaign')" />
    <form class="max-w-3xl space-y-5" novalidate @submit.prevent="save">
        <UFormField :label="t('Subject')" name="subject" required :error="form.errors.subject">
            <UInput v-model="form.subject" class="w-full" maxlength="200" @blur="form.validate('subject')" />
        </UFormField>
        <UFormField
            :label="t('Template')"
            name="template"
            :help="
                form.format === 'mjml'
                    ? t('Says what kind of email this is; the MJML below is what goes out.')
                    : t('A marketing template from Admin → Email. The body goes where it has {{ content }}.')
            "
            :error="form.errors.template"
        >
            <USelect v-model="form.template" :items="templates" class="w-64" />
        </UFormField>
        <UFormField :label="t('Written in')" name="format" :error="form.errors.format">
            <URadioGroup
                :model-value="form.format"
                :items="formats"
                orientation="horizontal"
                :disabled="converter.processing"
                @update:model-value="(value) => chooseFormat(String(value))"
            />
        </UFormField>
        <UFormField
            :label="t('Body')"
            name="body"
            required
            :help="
                form.format === 'mjml'
                    ? t(
                          'The whole email in MJML. Keep {{ unsubscribe_url }} in it; {{ subject }} and the style placeholders work too.',
                      )
                    : t('Markdown.')
            "
            :error="form.errors.body"
        >
            <UTextarea
                v-if="form.format === 'mjml'"
                v-model="form.body"
                :rows="28"
                autoresize
                class="w-full"
                :ui="{ base: 'font-mono text-xs' }"
                spellcheck="false"
            />
            <MarkdownEditor v-else v-model="form.body" :rows="18" />
        </UFormField>

        <UCard>
            <template #header>
                <div class="flex items-center justify-between gap-2">
                    <p class="font-medium">{{ t('Audience') }}</p>
                    <UBadge v-if="count !== null" color="neutral" variant="subtle">
                        {{ t(':count confirmed subscribers', { count }) }}
                    </UBadge>
                </div>
            </template>
            <div class="space-y-4">
                <div class="flex flex-wrap items-end gap-2">
                    <UFormField v-if="audiences.length" :label="t('Saved audience')">
                        <USelect
                            v-model="savedId"
                            :items="saved"
                            :placeholder="t('Pick one to fill in the fields below')"
                            class="w-72"
                        />
                    </UFormField>
                    <UButton
                        :label="t('Save this audience')"
                        icon="i-lucide-bookmark-plus"
                        color="neutral"
                        variant="outline"
                        @click="startSavingAudience"
                    />
                    <UButton
                        v-if="savedId !== undefined"
                        :label="t('Delete')"
                        icon="i-lucide-trash-2"
                        color="neutral"
                        variant="ghost"
                        @click="audienceDialog = 'delete'"
                    />
                </div>
                <UFormField
                    :label="t('Language')"
                    name="locale"
                    :help="t('Only confirmed subscribers in this language get it.')"
                    :error="form.errors.locale"
                >
                    <USelect v-model="form.locale" :items="languages" class="w-64" />
                </UFormField>
                <UFormField
                    :label="t('Tags')"
                    name="audience.tags"
                    :help="t('Subscribers with any of these tags. None chosen sends to everyone.')"
                >
                    <USelectMenu
                        v-model="form.audience.tags"
                        :items="tags"
                        value-key="value"
                        multiple
                        :placeholder="t('Everyone')"
                        class="w-full"
                    />
                </UFormField>
                <UFormField
                    :label="t('Signed up on')"
                    name="audience.sources"
                    :help="t('None chosen includes every way of signing up.')"
                >
                    <USelectMenu
                        v-model="form.audience.sources"
                        :items="sources"
                        value-key="value"
                        multiple
                        :placeholder="t('Anywhere')"
                        class="w-full"
                    />
                </UFormField>
                <div class="flex flex-wrap gap-4">
                    <UFormField
                        :label="t('Confirmed from')"
                        name="audience.confirmedFrom"
                        :error="form.errors.audience"
                    >
                        <UInput v-model="form.audience.confirmedFrom" type="date" class="w-48" />
                    </UFormField>
                    <UFormField :label="t('Confirmed until')" name="audience.confirmedUntil">
                        <UInput v-model="form.audience.confirmedUntil" type="date" class="w-48" />
                    </UFormField>
                </div>
            </div>
        </UCard>

        <UCard>
            <template #header>
                <p class="font-medium">{{ t('Tracking') }}</p>
            </template>
            <div class="space-y-4">
                <UFormField
                    :label="t('Opens and clicks')"
                    name="tracking"
                    :help="
                        t(
                            'Opens are an estimate: many mail apps load images for everyone or for no one. Clicks are the figure to trust.',
                        )
                    "
                    :error="form.errors.tracking"
                >
                    <USelect v-model="form.tracking" :items="tracking" class="w-full" />
                </UFormField>
                <UCheckbox
                    v-model="form.utm"
                    name="utm"
                    :label="t('Add UTM tags to links to the site')"
                    :description="t('So the site\'s analytics can tell visits from this campaign apart.')"
                />
            </div>
        </UCard>

        <div class="flex gap-2">
            <UButton type="submit" :label="t('Save and preview')" :loading="form.processing" />
            <UButton
                :label="t('Cancel')"
                color="neutral"
                variant="ghost"
                :to="
                    props.campaign
                        ? route('newsletter.admin.campaigns.show', { campaign: props.campaign.id })
                        : route('newsletter.admin.campaigns.index')
                "
            />
        </div>
    </form>

    <UModal
        :open="audienceDialog === 'name'"
        :title="t('Save this audience')"
        @update:open="(open: boolean) => !open && (audienceDialog = null)"
    >
        <template #body>
            <form id="name-audience" @submit.prevent="saveAudience">
                <UFormField :label="t('Name')" :help="t('Saving under an existing name replaces that audience.')">
                    <UInput v-model="audienceName" maxlength="100" class="w-full" autofocus />
                </UFormField>
            </form>
        </template>
        <template #footer>
            <div class="flex w-full justify-end gap-2">
                <UButton :label="t('Cancel')" color="neutral" variant="outline" @click="audienceDialog = null" />
                <UButton type="submit" form="name-audience" :label="t('Save')" :disabled="!audienceName.trim()" />
            </div>
        </template>
    </UModal>

    <UModal
        :open="audienceDialog === 'delete'"
        :title="t('Delete the saved audience “:name”?', { name: currentAudience?.name ?? '' })"
        :description="t('Campaigns already written keep their audience.')"
        @update:open="(open: boolean) => !open && (audienceDialog = null)"
    >
        <template #footer>
            <div class="flex w-full justify-end gap-2">
                <UButton :label="t('Cancel')" color="neutral" variant="outline" @click="audienceDialog = null" />
                <UButton :label="t('Delete')" color="error" @click="deleteAudience" />
            </div>
        </template>
    </UModal>
</template>
