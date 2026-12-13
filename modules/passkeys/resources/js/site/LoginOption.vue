<script setup lang="ts">
// "Sign in with a passkey" under the site's login form (modules/passkeys): shown when the server
// offers passkeys and this browser can use them.
import { usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import Icon from '@/shared/components/Icon.vue';
import { useI18n } from '@/shared/i18n';
import InputError from '@/site/components/InputError.vue';
import { Button } from '@/site/components/ui/button';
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
        <Button variant="outline" class="mt-2 w-full" :disabled="passkey.busy.value" @click="signIn">
            <Icon name="lucide:fingerprint" />
            {{ t(`Sign in with a passkey`) }}
        </Button>
        <InputError :message="error" class="mt-1" />
        <InputError v-if="passkey.failed.value" :message="t(`That didn't work. Try again.`)" class="mt-1" />
    </template>
</template>
