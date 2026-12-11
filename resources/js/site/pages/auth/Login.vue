<script setup lang="ts">
import Icon from '@/shared/components/Icon.vue';
import { Link, useForm, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import InputError from '@/site/components/InputError.vue';
import ModuleLoginOptions from '@/site/components/ModuleLoginOptions.vue';
import AuthLayout from '@/site/layouts/AuthLayout.vue';
import { Button } from '@/site/components/ui/button';
import { Checkbox } from '@/site/components/ui/checkbox';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';
import { usePasskeys } from '@/shared/passkeys';

defineProps<{ passkeys: boolean }>();

const { t } = useI18n();

const page = usePage();
const form = useForm({ email: '', password: '', remember: false });

const roles = computed<Record<string, string>>(() => ({ admin: t(`Admin`), editor: t(`Editor`), writer: t(`Writer`) }));

/** Fills the form with one of the showcase's demo accounts. */
function useAccount(email: string, password: string): void {
    form.email = email;
    form.password = password;
}

function submit(): void {
    form.post('/login', { onFinish: () => form.reset('password') });
}

const passkey = usePasskeys();
const passkeyError = ref<string | undefined>();

function signInWithPasskey(): Promise<void> {
    passkeyError.value = undefined;
    return passkey.signIn((errors) => (passkeyError.value = errors.credential));
}
</script>

<template>
    <AuthLayout :title="t(`Log in`)" :description="t(`Enter your email and password to continue.`)">
        <div v-if="page.props.showcase" class="mb-6 grid gap-3 rounded-md border p-4 text-sm">
            <p>{{ t(`This is a showcase on made-up data. Sign in as one of these to look around:`) }}</p>
            <div class="flex flex-wrap gap-2">
                <Button
                    v-for="account in page.props.showcase.accounts"
                    :key="account.email"
                    type="button"
                    variant="outline"
                    size="sm"
                    @click="useAccount(account.email, page.props.showcase.password)"
                >
                    {{ roles[account.role] ?? account.role }}
                </Button>
            </div>
            <p class="text-muted-foreground">{{ t(`Password:`) }} <code>{{ page.props.showcase.password }}</code></p>
        </div>
        <form class="grid gap-4" @submit.prevent="submit">
            <div class="grid gap-2">
                <Label for="email">{{ t(`Email`) }}</Label>
                <Input
                    id="email"
                    v-model="form.email"
                    type="email"
                    autocomplete="username"
                    required
                    autofocus
                    :aria-invalid="Boolean(form.errors.email)"
                />
                <InputError :message="form.errors.email" />
            </div>

            <div class="grid gap-2">
                <div class="flex items-center justify-between">
                    <Label for="password">{{ t(`Password`) }}</Label>
                    <Link prefetch href="/forgot-password" class="text-sm text-muted-foreground hover:text-foreground">
                        {{ t(`Forgot password?`) }}
                    </Link>
                </div>
                <Input
                    id="password"
                    v-model="form.password"
                    type="password"
                    autocomplete="current-password"
                    required
                    :aria-invalid="Boolean(form.errors.password)"
                />
                <InputError :message="form.errors.password" />
            </div>

            <Label class="font-normal">
                <Checkbox v-model="form.remember" />
                {{ t(`Remember me on this device`) }}
            </Label>

            <Button type="submit" class="w-full" :disabled="form.processing">{{ t(`Log in`) }}</Button>
        </form>

        <template v-if="passkeys && passkey.available.value">
            <Button variant="outline" class="mt-2 w-full" :disabled="passkey.busy.value" @click="signInWithPasskey">
                <Icon name="lucide:fingerprint" />
                {{ t(`Sign in with a passkey`) }}
            </Button>
            <InputError :message="passkeyError" class="mt-1" />
            <InputError v-if="passkey.failed.value" :message="t(`That didn't work. Try again.`)" class="mt-1" />
        </template>

        <ModuleLoginOptions on="login" />

        <template #footer>
            <p v-if="page.props.canRegister" class="text-sm text-muted-foreground">
                {{ t(`New here?`) }}
                <Link prefetch href="/register" class="font-medium text-primary hover:underline">{{
                    t(`Create an account`)
                }}</Link>
            </p>
        </template>
    </AuthLayout>
</template>
