<script setup lang="ts">
import { Button } from '@/site/components/ui/button';
import { useI18n } from '@/shared/i18n';

// Under pages of the types chosen in Settings → PDF, from the pdf module's `page_section`
// (modules/pdf/src/pages.rs): a link to the page as a PDF, in the language it's read in.
defineProps<{ data: { url: string } }>();

const { t } = useI18n();
</script>

<template>
    <div class="flex justify-end print:hidden">
        <Button as="a" :href="data.url" variant="outline" size="sm" target="_blank" rel="noopener">
            {{ t('Download as PDF') }}
        </Button>
    </div>
</template>
