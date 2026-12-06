<script setup lang="ts">
import { usePage } from '@inertiajs/vue3';
import { watch } from 'vue';

const page = usePage();
const toast = useToast();

watch(
    () => page.flash,
    (flash) => {
        if (typeof flash?.toast === 'string') {
            toast.add({ title: flash.toast, color: 'success', icon: 'i-lucide-circle-check' });
        }
    },
    { immediate: true },
);
</script>

<template>
    <span hidden />
</template>
