<script setup lang="ts">
// The trap field is hidden from people (and screen readers) but bots fill it in. The token proves the
// form was on screen for a couple of seconds. See src/support/honeypot.rs.
defineProps<{ field: string }>();

const trap = defineModel<string>('trap', { default: '' });
</script>

<template>
    <div class="absolute -left-[10000px] h-px w-px overflow-hidden" aria-hidden="true">
        <label :for="field">Leave this empty</label>
        <input :id="field" v-model="trap" :name="field" type="text" tabindex="-1" autocomplete="off" />
    </div>
</template>
