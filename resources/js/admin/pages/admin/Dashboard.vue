<script setup lang="ts">
import AdminLayout from '@/admin/layouts/AdminLayout.vue';

const props = defineProps<{ stats: { users: number; pages: number; published: number } }>();

const cards = [
    { label: 'Users', value: props.stats.users, icon: 'i-lucide-users' },
    { label: 'Pages', value: props.stats.pages, icon: 'i-lucide-file-text' },
    { label: 'Published', value: props.stats.published, icon: 'i-lucide-globe' },
];
</script>

<template>
    <AdminLayout title="Overview">
        <div class="grid gap-4 sm:grid-cols-3">
            <UCard v-for="card in cards" :key="card.label">
                <div class="flex items-center gap-3">
                    <UIcon :name="card.icon" class="size-6 text-primary" />
                    <div>
                        <p class="text-sm text-muted">{{ card.label }}</p>
                        <p class="text-2xl font-semibold text-highlighted">{{ card.value }}</p>
                    </div>
                </div>
            </UCard>
        </div>
    </AdminLayout>
</template>
