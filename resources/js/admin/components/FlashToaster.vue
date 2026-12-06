<script setup lang="ts">
import { usePage } from '@inertiajs/vue3';
import { watch } from 'vue';

const page = usePage();
const toast = useToast();

watch(
    () => [page.flash?.toast, page.props.status] as const,
    ([flashed, status]) => {
        const message = typeof flashed === 'string' ? flashed : status;

        if (message) {
            toast.add({ title: message, color: 'success', icon: 'i-lucide-circle-check' });
        }
    },
    { immediate: true },
);
</script>

<template>
    <span hidden />
</template>
