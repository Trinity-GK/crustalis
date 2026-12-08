<script setup lang="ts">
import Icon from '@/shared/components/Icon.vue';
import { usePage } from '@inertiajs/vue3';
import { computed } from 'vue';
import { Alert, AlertDescription } from '@/site/components/ui/alert';

const page = usePage();
const message = computed(() => page.flash.toast ?? page.props.status);
</script>

<template>
    <Alert v-if="message" class="border-primary/20 bg-accent text-accent-foreground" role="status">
        <Icon name="lucide:circle-check" />
        <AlertDescription class="text-accent-foreground">{{ message }}</AlertDescription>
    </Alert>
</template>
