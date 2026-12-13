<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { NewsletterAudience, NewsletterCampaign } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';
import Placeholders from '@/shared/components/Placeholders.vue';

// Server side: modules/newsletter/src/admin/campaigns.rs (show), deliveries.rs and pauses.rs.
// Each preview is the email in its template, compiled on the server and drawn in a sandboxed frame.
const props = defineProps<{
    campaign: NewsletterCampaign;
    html: string;
    audience: number;
    template: string | null;
    tags: string[];
    filter: NewsletterAudience;
    previews: { locale: string; html: string | null; error: string | null }[];
    counts: {
        sent: number;
        queued: number;
        failed: number;
        suppressed: number;
        bounced: number;
        complained: number;
        unsubscribed: number;
        opens: number;
        clicks: number;
        links: [string, number][];
    };
    stops: { after: number; bounces: number; complaints: number };
    postalAddress: boolean;
    senderDomain?: {
        domain: string;
        dkim: { status: 'found' | 'missing' | 'unknown' };
        dmarc: { status: 'found' | 'missing' | 'unknown' };
    } | null;
}>();

const { t, locale } = useI18n();
const confirming = ref(false);
const when = ref<'now' | 'later'>('now');
const sendAt = ref('');
const language = ref(props.previews[0]?.locale ?? '');
const preview = computed(() => props.previews.find((preview) => preview.locale === language.value));
const status = computed(() => props.campaign.status);
const tracked = computed(() => props.campaign.tracking !== 'off');
// Gmail and Yahoo require DKIM and DMARC of bulk senders (src/support/sender_domains.rs).
const missingRecords = computed(() =>
    props.senderDomain
        ? [
              props.senderDomain.dkim.status === 'missing' ? 'DKIM' : null,
              props.senderDomain.dmarc.status === 'missing' ? 'DMARC' : null,
          ].filter((record): record is string => record !== null)
        : [],
);

const statusLabel = computed(
    () =>
        ({
            draft: t('Draft'),
            scheduled: t('Scheduled'),
            sending: t('Sending'),
            paused: t('Paused'),
            sent: t('Sent'),
            cancelled: t('Cancelled'),
        })[status.value] ?? status.value,
);

const pauseReason = computed(() => {
    const reason = props.campaign.pause_reason;
    if (reason === 'bounces')
        return t(
            'It paused itself: more than :count in 100 of its emails bounced. Check the list before you resume; it then carries on without this check.',
            { count: props.stops.bounces },
        );
    if (reason === 'complaints')
        return t(
            'It paused itself: more than :count in 10,000 of its emails were marked as spam. Check the list before you resume; it then carries on without this check.',
            { count: props.stops.complaints },
        );
    if (reason) return t('It paused because an email couldn’t be sent: :error', { error: reason });
    return t('Paused. Resume it to carry on where it stopped.');
});

const rate = (part: number): string =>
    props.counts.sent > 0 ? `${((part / props.counts.sent) * 100).toFixed(1)}%` : '—';

const cards = computed(() => {
    if (status.value === 'draft' || status.value === 'scheduled')
        return [{ label: t('Recipients'), value: String(props.audience) }];
    const cards = [
        { label: t('Recipients'), value: String(props.audience) },
        { label: t('Sent'), value: String(props.counts.sent) },
        { label: t('Not sent: on the suppression list'), value: String(props.counts.suppressed) },
        { label: t('Bounced'), value: `${props.counts.bounced} (${rate(props.counts.bounced)})` },
        { label: t('Marked as spam'), value: `${props.counts.complained} (${rate(props.counts.complained)})` },
        { label: t('Unsubscribed'), value: String(props.counts.unsubscribed) },
    ];
    if (props.counts.queued > 0)
        cards.splice(2, 0, { label: t('Waiting to send'), value: String(props.counts.queued) });
    if (props.counts.failed > 0) cards.push({ label: t('Failed'), value: String(props.counts.failed) });
    if (tracked.value || props.counts.opens + props.counts.clicks > 0) {
        cards.push({ label: t('Opens'), value: String(props.counts.opens) });
        cards.push({ label: t('Clicks'), value: String(props.counts.clicks) });
    }
    return cards;
});

const sourceLabel = (source: string): string =>
    ({
        '/newsletter': t('The sign-up page'),
        block: t('A sign-up block on a page'),
        import: t('Imported'),
        account: t('Their account'),
    })[source] ?? source;

const audienceSummary = computed(() => {
    const parts = [props.campaign.locale ?? t('All languages')];
    if (props.tags.length) parts.push(t('tagged :tags', { tags: props.tags.join(', ') }));
    if (props.filter.sources.length)
        parts.push(t('signed up: :sources', { sources: props.filter.sources.map(sourceLabel).join(', ') }));
    if (props.filter.confirmedFrom) parts.push(t('confirmed from :date', { date: props.filter.confirmedFrom }));
    if (props.filter.confirmedUntil) parts.push(t('confirmed until :date', { date: props.filter.confirmedUntil }));
    return parts.join(' · ');
});

type CampaignRoute =
    | 'newsletter.admin.deliveries.test'
    | 'newsletter.admin.deliveries.store'
    | 'newsletter.admin.deliveries.destroy'
    | 'newsletter.admin.pauses.store'
    | 'newsletter.admin.pauses.destroy';

// The button whose request is on its way, for its spinner.
const busy = ref<CampaignRoute | 'template' | null>(null);

const visit = (
    method: 'post' | 'delete',
    name: CampaignRoute,
    data: Record<string, string | null> = {},
    onSuccess?: () => void,
): void =>
    router.visit(route(name, { campaign: props.campaign.id }), {
        method,
        data,
        preserveScroll: true,
        onStart: () => (busy.value = name),
        onFinish: () => (busy.value = null),
        onSuccess,
    });
const post = (name: CampaignRoute, data: Record<string, string | null> = {}, onSuccess?: () => void): void =>
    visit('post', name, data, onSuccess);
const remove = (name: CampaignRoute, onSuccess?: () => void): void => visit('delete', name, {}, onSuccess);

const toast = useToast();

function test(): void {
    post('newsletter.admin.deliveries.test', { locale: language.value || null });
}

// Keeps the campaign as a marketing template under Admin → Email (admin/campaign_templates.rs).
const naming = ref(false);
const templateName = ref('');

function startNaming(): void {
    templateName.value = props.campaign.subject;
    naming.value = true;
}

function saveAsTemplate(): void {
    const name = templateName.value.trim();
    if (!name) return;
    router.post(
        route('newsletter.admin.campaign_templates.store', { campaign: props.campaign.id }),
        { name },
        {
            preserveScroll: true,
            onStart: () => (busy.value = 'template'),
            onFinish: () => (busy.value = null),
            onSuccess: () => (naming.value = false),
            onError: (errors) => toast.add({ title: Object.values(errors)[0], color: 'error' }),
        },
    );
}

// The dialog stays open on a refused time, so the error shows next to the field.
const sendError = ref('');

function send(): void {
    sendError.value = '';
    const at = when.value === 'later' && sendAt.value ? new Date(sendAt.value).toISOString() : null;
    router.post(
        route('newsletter.admin.deliveries.store', { campaign: props.campaign.id }),
        { send_at: at },
        {
            preserveScroll: true,
            onStart: () => (busy.value = 'newsletter.admin.deliveries.store'),
            onFinish: () => (busy.value = null),
            onSuccess: () => (confirming.value = false),
            onError: (errors) => (sendError.value = errors.send_at ?? Object.values(errors)[0] ?? ''),
        },
    );
}

const cancelling = ref(false);

// While the batches go out the counts move: fetch them every few seconds until it stops.
let polling: ReturnType<typeof setInterval> | undefined;
watch(
    status,
    (now) => {
        clearInterval(polling);
        if (now === 'sending') {
            polling = setInterval(() => router.reload({ only: ['campaign', 'counts'] }), 5000);
        }
    },
    { immediate: true },
);
onBeforeUnmount(() => clearInterval(polling));
</script>

<template>
    <PageMeta :title="campaign.subject" />
    <PageActions>
        <UButton
            :label="t('Campaigns')"
            icon="i-lucide-arrow-left"
            color="neutral"
            variant="ghost"
            :to="route('newsletter.admin.campaigns.index')"
        />
        <template v-if="status === 'draft'">
            <UButton
                :label="t('Edit')"
                icon="i-lucide-pencil"
                color="neutral"
                variant="outline"
                :to="route('newsletter.admin.campaigns.edit', { campaign: campaign.id })"
            />
            <UButton
                :label="t('Send a test to me')"
                icon="i-lucide-flask-conical"
                color="neutral"
                variant="outline"
                :loading="busy === 'newsletter.admin.deliveries.test'"
                @click="test"
            />
            <UButton
                :label="t('Send')"
                icon="i-lucide-send"
                :disabled="!postalAddress || audience === 0"
                :title="audience === 0 ? t('Nobody is in this audience yet.') : undefined"
                @click="confirming = true"
            />
            <ConfirmDelete
                :url="route('newsletter.admin.campaigns.destroy', { campaign: campaign.id })"
                :title="t('Delete this campaign?')"
                :description="campaign.subject"
            />
        </template>
        <UButton
            :label="t('Save as template')"
            icon="i-lucide-layout-template"
            color="neutral"
            variant="ghost"
            @click="startNaming"
        />
        <UButton
            v-if="status === 'scheduled'"
            :label="t('Unschedule')"
            icon="i-lucide-calendar-x"
            color="neutral"
            variant="outline"
            :loading="busy === 'newsletter.admin.deliveries.destroy'"
            @click="remove('newsletter.admin.deliveries.destroy')"
        />
        <UButton
            v-if="status === 'sending'"
            :label="t('Pause')"
            icon="i-lucide-pause"
            color="neutral"
            variant="outline"
            :loading="busy === 'newsletter.admin.pauses.store'"
            @click="post('newsletter.admin.pauses.store')"
        />
        <UButton
            v-if="status === 'paused'"
            :label="t('Resume')"
            icon="i-lucide-play"
            :loading="busy === 'newsletter.admin.pauses.destroy'"
            @click="remove('newsletter.admin.pauses.destroy')"
        />
        <UButton
            v-if="status === 'sending' || status === 'paused'"
            :label="t('Cancel sending')"
            icon="i-lucide-octagon-x"
            color="error"
            variant="outline"
            @click="cancelling = true"
        />
    </PageActions>

    <div class="max-w-4xl space-y-4">
        <UAlert
            v-if="!postalAddress && status === 'draft'"
            color="warning"
            variant="subtle"
            icon="i-lucide-mail-warning"
            :title="t('Add the postal address under Admin → Settings → Email first: marketing email has to show one.')"
        />
        <UAlert
            v-if="senderDomain && missingRecords.length"
            color="warning"
            variant="subtle"
            icon="i-lucide-shield-alert"
            :title="
                t(':domain has no :records record, so Gmail and Yahoo may refuse this campaign or put it in spam.', {
                    domain: senderDomain.domain,
                    records: missingRecords.join(' / '),
                })
            "
            :description="t(`Add it where the domain's DNS is managed, as Admin → Settings → Email delivery explains.`)"
        />
        <UAlert
            v-if="status === 'paused'"
            :color="campaign.pause_reason ? 'warning' : 'neutral'"
            variant="subtle"
            icon="i-lucide-pause"
            :title="pauseReason"
        />
        <UAlert
            v-if="status === 'scheduled' && campaign.scheduled_at"
            color="info"
            variant="subtle"
            icon="i-lucide-calendar-clock"
        >
            <template #title>
                <Placeholders :text="t('Goes out :when.')">
                    <!-- In the browser's time zone, the one the time was chosen in. -->
                    <template #when>
                        <LocalTime
                            :value="campaign.scheduled_at"
                            :options="{ dateStyle: 'full', timeStyle: 'short' }"
                        />
                    </template>
                </Placeholders>
            </template>
        </UAlert>

        <div class="flex flex-wrap items-center gap-2 text-sm text-muted">
            <UBadge
                :color="
                    ({ scheduled: 'info', sending: 'primary', paused: 'warning', sent: 'success' } as const)[
                        status as 'sent'
                    ] ?? 'neutral'
                "
                variant="subtle"
                >{{ statusLabel }}</UBadge
            >
            <span>{{ audienceSummary }}</span>
            <span v-if="template">· {{ t('Template: :name', { name: template }) }}</span>
        </div>

        <div class="grid gap-3 sm:grid-cols-4">
            <UCard v-for="card in cards" :key="card.label">
                <p class="text-sm text-muted">{{ card.label }}</p>
                <p class="text-2xl font-semibold tabular-nums">{{ card.value }}</p>
            </UCard>
        </div>
        <p v-if="tracked && counts.sent > 0" class="text-sm text-muted">
            {{
                t(
                    'Opens are an estimate: many mail apps load images for everyone or for no one. Clicks are the figure to trust.',
                )
            }}
            {{
                t(
                    'A campaign pauses itself after :after emails if more than :bounces in 100 bounce or :complaints in 10,000 are marked as spam.',
                    stops,
                )
            }}
        </p>

        <UCard v-if="counts.links.length">
            <template #header>
                <p class="font-medium">{{ t('Clicks per link') }}</p>
            </template>
            <ul class="space-y-1 text-sm">
                <li v-for="[url, clicks] in counts.links" :key="url" class="flex justify-between gap-4">
                    <span class="truncate">{{ url }}</span>
                    <span class="tabular-nums">{{ clicks }}</span>
                </li>
            </ul>
        </UCard>

        <UCard>
            <template #header>
                <div class="flex flex-wrap items-center justify-between gap-2">
                    <div>
                        <p class="text-sm text-muted">{{ t('Subject') }}</p>
                        <p class="font-semibold">{{ campaign.subject }}</p>
                    </div>
                    <UTabs
                        v-if="previews.length > 1"
                        v-model="language"
                        :items="previews.map((preview) => ({ label: preview.locale, value: preview.locale }))"
                        :content="false"
                        size="xs"
                    />
                </div>
            </template>
            <UAlert v-if="preview?.error" color="error" variant="subtle" :title="preview.error" />
            <iframe
                v-else-if="preview?.html"
                :title="t('Preview')"
                sandbox=""
                :srcdoc="preview.html"
                class="h-[640px] w-full rounded bg-white"
            />
            <!-- eslint-disable-next-line vue/no-v-html -- sanitised on the server -->
            <div v-else class="prose max-w-none dark:prose-invert" v-html="html" />
        </UCard>
    </div>

    <UModal v-model:open="confirming" :title="t('Send this campaign?')">
        <template #body>
            <div class="space-y-4">
                <p>
                    {{
                        t(
                            'It goes to :count confirmed subscribers, in batches. You can pause or cancel it while it sends.',
                            {
                                count: audience,
                            },
                        )
                    }}
                </p>
                <URadioGroup
                    v-model="when"
                    :items="[
                        { label: t('Now'), value: 'now' },
                        { label: t('At a set time'), value: 'later' },
                    ]"
                />
                <UFormField v-if="when === 'later'" :error="sendError || undefined">
                    <UInput v-model="sendAt" type="datetime-local" class="w-64" />
                </UFormField>
                <UAlert v-else-if="sendError" color="error" variant="subtle" :title="sendError" />
            </div>
        </template>
        <template #footer>
            <div class="flex w-full justify-end gap-2">
                <UButton :label="t('Cancel')" color="neutral" variant="ghost" @click="confirming = false" />
                <UButton
                    :label="when === 'later' ? t('Schedule') : t('Send')"
                    :icon="when === 'later' ? 'i-lucide-calendar-clock' : 'i-lucide-send'"
                    :disabled="when === 'later' && !sendAt"
                    :loading="busy === 'newsletter.admin.deliveries.store'"
                    @click="send"
                />
            </div>
        </template>
    </UModal>

    <UModal
        v-model:open="cancelling"
        :title="t('Stop sending this campaign?')"
        :description="
            t(':sent have it already. The other :left won\'t get it, and it can\'t be restarted.', {
                sent: counts.sent,
                left: Math.max(audience - counts.sent - counts.suppressed, 0),
            })
        "
    >
        <template #footer>
            <div class="flex w-full justify-end gap-2">
                <UButton :label="t('Keep sending')" color="neutral" variant="outline" @click="cancelling = false" />
                <UButton
                    :label="t('Stop sending')"
                    color="error"
                    :loading="busy === 'newsletter.admin.deliveries.destroy'"
                    @click="remove('newsletter.admin.deliveries.destroy', () => (cancelling = false))"
                />
            </div>
        </template>
    </UModal>

    <UModal v-model:open="naming" :title="t('Save as template')">
        <template #body>
            <form id="name-template" @submit.prevent="saveAsTemplate">
                <UFormField
                    :label="t('Template name')"
                    :help="t('It appears under Admin → Email, ready for the next campaign.')"
                >
                    <UInput v-model="templateName" maxlength="255" class="w-full" autofocus />
                </UFormField>
            </form>
        </template>
        <template #footer>
            <div class="flex w-full justify-end gap-2">
                <UButton :label="t('Cancel')" color="neutral" variant="outline" @click="naming = false" />
                <UButton
                    type="submit"
                    form="name-template"
                    :label="t('Save')"
                    :disabled="!templateName.trim()"
                    :loading="busy === 'template'"
                />
            </div>
        </template>
    </UModal>
</template>
