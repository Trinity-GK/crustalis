<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { ref } from 'vue';
import InputError from '@/site/components/InputError.vue';
import SettingsLayout from '@/site/layouts/SettingsLayout.vue';
import { Button } from '@/site/components/ui/button';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';

defineProps<{ email: string }>();

const { t } = useI18n();
const confirming = ref(false);
const form = useForm({ password: '' });

function destroy(): void {
    form.delete('/settings/account', { preserveScroll: true, onFinish: () => form.reset() });
}
</script>

<template>
    <SettingsLayout
        :title="t(`Your data`)"
        :description="t(`Download what we keep about you, or delete your account.`)"
    >
        <section class="grid gap-3">
            <h2 class="font-medium">{{ t(`Download your data`) }}</h2>
            <p class="text-sm text-muted-foreground">
                {{
                    t(
                        `One JSON file with your profile, sessions, API tokens, account activity, and the pages, files and messages linked to you.`,
                    )
                }}
            </p>
            <div>
                <Button variant="outline" as-child>
                    <a href="/settings/account/export">{{ t(`Download (JSON)`) }}</a>
                </Button>
            </div>
        </section>

        <section class="mt-10 grid gap-3 rounded-lg border border-destructive/40 p-4">
            <h2 class="font-medium text-destructive">{{ t(`Delete your account`) }}</h2>
            <p class="text-sm text-muted-foreground">
                {{
                    t(
                        `This removes :email, your sessions, API tokens and messages for good. Pages you wrote stay, without your name. It can't be undone.`,
                        { email },
                    )
                }}
            </p>
            <div v-if="!confirming">
                <Button variant="destructive" @click="confirming = true">{{ t(`Delete account…`) }}</Button>
            </div>
            <form v-else class="grid gap-3" @submit.prevent="destroy">
                <div class="grid gap-2">
                    <Label for="password">{{ t(`Enter your password to confirm`) }}</Label>
                    <Input
                        id="password"
                        v-model="form.password"
                        type="password"
                        autocomplete="current-password"
                        required
                        autofocus
                        :aria-invalid="Boolean(form.errors.password)"
                    />
                    <InputError :message="form.errors.password" />
                </div>
                <div class="flex gap-2">
                    <Button type="submit" variant="destructive" :disabled="form.processing">{{
                        t(`Delete my account`)
                    }}</Button>
                    <Button type="button" variant="ghost" @click="confirming = false">{{ t(`Cancel`) }}</Button>
                </div>
            </form>
        </section>
    </SettingsLayout>
</template>
