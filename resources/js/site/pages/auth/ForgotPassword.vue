<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import InputError from '@/site/components/InputError.vue';
import AuthLayout from '@/site/layouts/AuthLayout.vue';
import { Button } from '@/site/components/ui/button';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';

const form = useForm({ email: '' });
</script>

<template>
    <AuthLayout title="Forgot your password?" description="We'll email you a link to choose a new one.">
        <form class="grid gap-4" @submit.prevent="form.post('/forgot-password')">
            <div class="grid gap-2">
                <Label for="email">Email</Label>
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

            <Button type="submit" class="w-full" :disabled="form.processing">Email reset link</Button>
        </form>

        <template #footer>
            <Link href="/login" class="text-sm text-muted-foreground hover:text-foreground">Back to log in</Link>
        </template>
    </AuthLayout>
</template>
