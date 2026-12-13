<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import ListPagination from '@/admin/components/ListPagination.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { ContactMessage, Paginated } from '@/shared/types';

defineProps<{ inbox: Paginated<ContactMessage>; unread: number }>();

const { t } = useI18n();
</script>

<template>
    <PageMeta :title="t('Messages')" />

    <p class="mb-4 text-sm text-muted">
        {{ unread ? t(':count unread', { count: String(unread) }) : t('Everything is read.') }}
    </p>

    <UCard :ui="{ body: 'p-0 sm:p-0' }" class="max-w-4xl">
        <ul class="divide-y divide-default">
            <li v-for="message in inbox.data" :key="message.id">
                <Link
                    :href="route('contact.admin.show', { contact_message: message.id })"
                    class="flex items-start gap-3 px-4 py-3 hover:bg-elevated/50"
                >
                    <span
                        class="mt-1.5 size-2 shrink-0 rounded-full"
                        :class="message.read_at ? 'bg-transparent' : 'bg-primary'"
                        :aria-label="message.read_at ? undefined : t('Unread')"
                    />
                    <div class="min-w-0 flex-1">
                        <p class="flex justify-between gap-4">
                            <span :class="message.read_at ? '' : 'font-semibold'">
                                <UBadge
                                    v-if="message.form"
                                    :label="t('Form')"
                                    variant="subtle"
                                    size="sm"
                                    class="me-1"
                                />{{ message.name }}</span
                            >
                            <span class="shrink-0 text-xs text-muted"><LocalTime :value="message.created_at" /></span>
                        </p>
                        <p class="truncate text-sm text-muted">{{ message.message }}</p>
                    </div>
                </Link>
            </li>
            <li v-if="inbox.data.length === 0" class="px-4 py-10 text-center text-sm text-muted">
                {{ t('No messages yet. They arrive from the contact form at /contact.') }}
            </li>
        </ul>
    </UCard>
    <ListPagination :list="inbox" :per-page="25" class="max-w-4xl" />
</template>
