<script setup lang="ts">
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { ContactMessage } from '@/shared/types';

const props = defineProps<{ message: ContactMessage }>();
const { t } = useI18n();

const replyUrl = props.message.email ? `mailto:${props.message.email}` : null;

// Sent by a form from the forms module: its answers, in the order of its fields.
const answers: { label: string; value: string }[] = props.message.fields ? JSON.parse(props.message.fields) : [];
</script>

<template>
    <PageMeta :title="t('Message from :name', { name: message.name })" />
    <PageActions>
        <UButton v-if="replyUrl" :label="t('Reply by email')" icon="i-lucide-reply" :href="replyUrl" />
        <ConfirmDelete
            :url="route('admin.contact_messages.destroy', { contact_message: message.id })"
            :title="t('Delete this message?')"
            :description="t('This can\'t be undone.')"
        />
    </PageActions>

    <UCard class="max-w-3xl">
        <p class="mb-1 font-medium">
            <UBadge
                v-if="message.form"
                :label="t('Form: :name', { name: message.form })"
                variant="subtle"
                class="me-2"
            />
            <template v-if="!message.form">{{ message.name }} </template>
            <template v-if="message.email">&lt;{{ message.email }}&gt;</template>
        </p>
        <p class="mb-4 text-sm text-muted"><LocalTime :value="message.created_at" /> · {{ message.locale }}</p>
        <dl v-if="answers.length" class="grid gap-3">
            <div v-for="(answer, index) in answers" :key="index">
                <dt class="text-sm text-muted">{{ answer.label }}</dt>
                <dd class="whitespace-pre-wrap">{{ answer.value || '—' }}</dd>
            </div>
        </dl>
        <p v-else class="whitespace-pre-wrap">{{ message.message }}</p>
    </UCard>

    <UButton
        class="mt-4"
        :label="t('Back to messages')"
        icon="i-lucide-arrow-left"
        color="neutral"
        variant="ghost"
        :to="route('admin.contact_messages.index')"
    />
</template>
