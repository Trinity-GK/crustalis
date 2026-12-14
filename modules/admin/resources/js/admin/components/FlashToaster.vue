<script setup lang="ts">
import { usePage } from '@inertiajs/vue3';
import { watch } from 'vue';

const page = usePage();
const toast = useToast();

const show = (title: string) => toast.add({ title, color: 'success', icon: 'i-lucide-circle-check' });

// Each visit brings a new flash object, so watching the object toasts once per visit, even for the
// same message twice in a row. (A getter building a new array fired again whenever props changed
// too, which showed every toast twice.)
watch(
    () => page.flash,
    (flash) => {
        if (typeof flash?.toast === 'string') show(flash.toast);
    },
    { immediate: true },
);
watch(
    () => page.props.status,
    (status) => {
        if (status && typeof page.flash?.toast !== 'string') show(status);
    },
    { immediate: true },
);
</script>

<template>
    <span hidden />
</template>
