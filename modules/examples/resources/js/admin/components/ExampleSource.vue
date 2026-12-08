<script setup lang="ts">
// The files an example is made of, so it can be read and copied.
defineProps<{ files: string[] }>();
</script>

<template>
    <div class="mt-6 rounded-md border border-default p-4 text-sm">
        <p class="mb-2 font-medium">Source</p>
        <ul class="space-y-1 font-mono text-xs text-muted">
            <li v-for="file in files" :key="file">{{ file }}</li>
        </ul>
    </div>
</template>
