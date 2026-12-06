<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import InputError from '@/site/components/InputError.vue';
import AuthLayout from '@/site/layouts/AuthLayout.vue';
import { Button } from '@/site/components/ui/button';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';

const form = useForm({ name: '', email: '', password: '', password_confirmation: '' });

function submit(): void {
    form.post('/register', { onFinish: () => form.reset('password', 'password_confirmation') });
}
</script>

<template>
    <AuthLayout title="Create an account" description="It takes less than a minute.">
        <form class="grid gap-4" @submit.prevent="submit">
            <div class="grid gap-2">
                <Label for="name">Name</Label>
                <Input
                    id="name"
                    v-model="form.name"
                    autocomplete="name"
                    maxlength="255"
                    required
                    autofocus
                    :aria-invalid="Boolean(form.errors.name)"
                />
                <InputError :message="form.errors.name" />
            </div>

            <div class="grid gap-2">
                <Label for="email">Email</Label>
                <Input
                    id="email"
                    v-model="form.email"
                    type="email"
                    autocomplete="username"
                    maxlength="255"
                    required
                    :aria-invalid="Boolean(form.errors.email)"
                />
                <InputError :message="form.errors.email" />
            </div>

            <div class="grid gap-2">
                <Label for="password">Password</Label>
                <Input
                    id="password"
                    v-model="form.password"
                    type="password"
                    autocomplete="new-password"
                    minlength="12"
                    required
                    :aria-invalid="Boolean(form.errors.password)"
                />
                <p class="text-xs text-muted-foreground">
                    At least 12 characters, with upper and lower case letters and a number.
                </p>
                <InputError :message="form.errors.password" />
            </div>

            <div class="grid gap-2">
                <Label for="password_confirmation">Confirm password</Label>
                <Input
                    id="password_confirmation"
                    v-model="form.password_confirmation"
                    type="password"
                    autocomplete="new-password"
                    required
                />
            </div>

            <Button type="submit" class="w-full" :disabled="form.processing">Create account</Button>
        </form>

        <template #footer>
            <p class="text-sm text-muted-foreground">
                Already have an account?
                <Link href="/login" class="font-medium text-primary hover:underline">Log in</Link>
            </p>
        </template>
    </AuthLayout>
</template>
