<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import { useForm } from '@inertiajs/vue3';
import { ref } from 'vue';
import SocialButtons from '@/admin/components/SocialButtons.vue';
import { useI18n } from '@/shared/i18n';
import { usePasskeys } from '@/shared/passkeys';

defineProps<{ socialProviders: string[]; magicLinks: boolean; passkeys: boolean }>();

const form = useForm({ email: '', password: '', remember: false });

function submit(): void {
    form.post('/login', { onFinish: () => form.reset('password') });
}

const { t } = useI18n();

const passkey = usePasskeys();
const passkeyError = ref<string | undefined>();

function signInWithPasskey(): Promise<void> {
    passkeyError.value = undefined;
    return passkey.signIn((errors) => (passkeyError.value = errors.credential));
}
</script>

<template>
    <PageMeta :title="t('Sign in')" :description="t('Staff only. Every sign-in needs your 2FA code or a passkey.')" />
    <form class="space-y-4" @submit.prevent="submit">
        <UFormField :label="t('Email')" name="email" :error="form.errors.email">
            <UInput v-model="form.email" type="email" autocomplete="username" class="w-full" required autofocus />
        </UFormField>

        <UFormField :label="t('Password')" name="password" :error="form.errors.password">
            <UInput v-model="form.password" type="password" autocomplete="current-password" class="w-full" required />
        </UFormField>

        <div class="flex items-center justify-between">
            <UCheckbox v-model="form.remember" :label="t('Remember me')" />
            <ULink to="/forgot-password" class="text-sm text-muted hover:text-default">{{
                t('Forgot password?')
            }}</ULink>
        </div>

        <UButton type="submit" :label="t('Sign in')" block :loading="form.processing" />
    </form>
    <template v-if="passkeys && passkey.available.value">
        <UButton
            :label="t('Sign in with a passkey')"
            icon="i-lucide-fingerprint"
            color="neutral"
            variant="outline"
            block
            class="mt-2"
            :loading="passkey.busy.value"
            @click="signInWithPasskey"
        />
        <p v-if="passkeyError" class="mt-1 text-sm text-error">{{ passkeyError }}</p>
        <p v-else-if="passkey.failed.value" class="mt-1 text-sm text-error">{{ t(`That didn't work. Try again.`) }}</p>
    </template>
    <UButton
        v-if="magicLinks"
        :label="t('Email me a sign-in link instead')"
        to="/login/link"
        color="neutral"
        variant="ghost"
        block
        class="mt-2"
    />
    <SocialButtons :providers="socialProviders" />
</template>
