<script setup lang="ts">
// Buttons for the header of the persistent layout (its `#admin-page-actions` slot). They're rendered
// by the page, so they come and go with it.
</script>

<template>
    <Teleport defer to="#admin-page-actions">
        <slot />
    </Teleport>
</template>
