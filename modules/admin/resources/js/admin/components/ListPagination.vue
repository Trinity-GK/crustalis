<script setup lang="ts">
// Pages of a paginated list, keeping the list's other query parameters (filters, search).
defineProps<{ list: { current_page: number; last_page: number; total: number }; perPage: number }>();

function pageUrl(page: number): string {
    const url = new URL(window.location.href);
    url.searchParams.set('page', String(page));
    return url.pathname + url.search;
}
</script>

<template>
    <div v-if="list.last_page > 1" class="mt-4 flex justify-center">
        <UPagination :page="list.current_page" :total="list.total" :items-per-page="perPage" :to="pageUrl" />
    </div>
</template>
