<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { ref } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { NewsletterCampaign } from '@/shared/types';

// `html` is the server's sanitised Markdown, the same the email shows.
const props = defineProps<{ campaign: NewsletterCampaign; html: string; audience: number }>();

const { t } = useI18n();
const confirming = ref(false);

function test(): void {
    router.post(
        route('newsletter.admin.deliveries.test', { campaign: props.campaign.id }),
        {},
        { preserveScroll: true },
    );
}

function send(): void {
    router.post(
        route('newsletter.admin.deliveries.store', { campaign: props.campaign.id }),
        {},
        { preserveScroll: true, onFinish: () => (confirming.value = false) },
    );
}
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
        <template v-if="campaign.status === 'draft'">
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
                @click="test"
            />
            <UButton :label="t('Send')" icon="i-lucide-send" @click="confirming = true" />
            <ConfirmDelete
                :url="route('newsletter.admin.campaigns.destroy', { campaign: campaign.id })"
                :title="t('Delete this campaign?')"
                :description="campaign.subject"
            />
        </template>
    </PageActions>

    <div class="mb-6 grid max-w-3xl gap-3 sm:grid-cols-4">
        <UCard>
            <p class="text-sm text-muted">{{ t('Recipients') }}</p>
            <p class="text-2xl font-semibold tabular-nums">{{ audience }}</p>
        </UCard>
        <UCard>
            <p class="text-sm text-muted">{{ t('Sent') }}</p>
            <p class="text-2xl font-semibold tabular-nums">{{ campaign.sent_count }}</p>
        </UCard>
        <UCard>
            <p class="text-sm text-muted">{{ t('Failed') }}</p>
            <p class="text-2xl font-semibold tabular-nums">{{ campaign.failed_count }}</p>
        </UCard>
        <UCard>
            <p class="text-sm text-muted">{{ t('Unsubscribed') }}</p>
            <p class="text-2xl font-semibold tabular-nums">{{ campaign.unsubscribed_count }}</p>
        </UCard>
    </div>

    <UCard class="max-w-3xl">
        <template #header>
            <p class="text-sm text-muted">{{ t('Subject') }}</p>
            <p class="font-semibold">{{ campaign.subject }}</p>
        </template>
        <!-- eslint-disable-next-line vue/no-v-html -- sanitised on the server -->
        <div class="prose max-w-none dark:prose-invert" v-html="html" />
    </UCard>

    <UModal v-model:open="confirming" :title="t('Send this campaign?')">
        <template #body>
            {{
                t("It goes to :count confirmed subscribers, in batches. You can't stop or edit it afterwards.", {
                    count: audience,
                })
            }}
        </template>
        <template #footer>
            <div class="flex w-full justify-end gap-2">
                <UButton :label="t('Cancel')" color="neutral" variant="ghost" @click="confirming = false" />
                <UButton :label="t('Send')" icon="i-lucide-send" @click="send" />
            </div>
        </template>
    </UModal>
</template>
