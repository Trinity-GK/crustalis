<script setup lang="ts">
// "Sign in with a passkey" under the admin's login form (modules/passkeys): shown when the server
// offers passkeys and this browser can use them.
import { usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import { useI18n } from '@/shared/i18n';
import { usePasskeys } from '../passkeys';

const props = defineProps<{ on: 'login' | 'register' }>();

const { t } = useI18n();
const page = usePage();
const passkey = usePasskeys();
const error = ref<string | undefined>();
const shown = computed(() => props.on === 'login' && Boolean(page.props.modules.passkeys) && passkey.available.value);

function signIn(): Promise<void> {
    error.value = undefined;
    return passkey.signIn((errors) => (error.value = errors.credential));
}
</script>

<template>
    <template v-if="shown">
        <UButton
            :label="t('Sign in with a passkey')"
            icon="i-lucide-fingerprint"
            color="neutral"
            variant="outline"
            block
            class="mt-2"
            :loading="passkey.busy.value"
            @click="signIn"
        />
        <p v-if="error" class="mt-1 text-sm text-error">{{ error }}</p>
        <p v-else-if="passkey.failed.value" class="mt-1 text-sm text-error">{{ t(`That didn't work. Try again.`) }}</p>
    </template>
</template>
