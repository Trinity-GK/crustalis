<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { AssistantWorkflow } from '@/shared/types';

const props = defineProps<{ workflow: AssistantWorkflow | null }>();

const { t } = useI18n();

// Precognition: each field is checked against the Rust rules (WorkflowInput) as it loses focus.
const form = useForm(
    props.workflow ? 'put' : 'post',
    props.workflow
        ? route('assistant.admin.workflows.update', { assistant_workflow: props.workflow.id })
        : route('assistant.admin.workflows.store'),
    {
        name: props.workflow?.name ?? '',
        instructions: props.workflow?.instructions ?? '',
    },
);
</script>

<template>
    <PageMeta :title="workflow ? t('Edit workflow') : t('New workflow')" />
    <form class="max-w-2xl space-y-5" novalidate @submit.prevent="form.submit()">
        <UFormField
            :label="t('Name')"
            name="name"
            required
            :help="t('Shown as a button in the assistant.')"
            :error="form.errors.name"
        >
            <UInput v-model="form.name" class="w-full" maxlength="100" @blur="form.validate('name')" />
        </UFormField>
        <UFormField
            :label="t('Instructions')"
            name="instructions"
            required
            :help="
                t(
                    'What the assistant should do, step by step, as you’d tell a colleague. “This page” means the page open when it starts.',
                )
            "
            :error="form.errors.instructions"
        >
            <UTextarea
                v-model="form.instructions"
                class="w-full"
                :rows="10"
                maxlength="10000"
                @blur="form.validate('instructions')"
            />
        </UFormField>
        <UButton type="submit" :label="t('Save')" :loading="form.processing" />
    </form>
</template>
