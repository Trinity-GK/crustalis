<script setup lang="ts">
import { useForm, usePage } from '@inertiajs/vue3';
import { computed, nextTick, ref, useId } from 'vue';
import InputError from '@/site/components/InputError.vue';
import { Button } from '@/site/components/ui/button';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';

// "Report" next to something a module lets members report (Module::reportable, src/modules/reportable.rs).
// Shown only while the reports module runs and someone is signed in, so a module can always place it:
// without the reports module it isn't there. The form opens in place and posts to /reports.
const props = defineProps<{
    module: string;
    kind: string;
    subjectId: number;
}>();

type Reports = { enabled?: boolean; reasons?: { key: string; label: string }[] };

const { t } = useI18n();
const page = usePage();
const reports = computed(() => page.props.modules.reports as Reports | undefined);
const shown = computed(() => Boolean(reports.value?.enabled && page.props.auth.user));
const open = ref(false);
const sent = ref(false);
const id = useId();
const reason = ref<HTMLSelectElement>();

const form = useForm({
    module: props.module,
    kind: props.kind,
    subject_id: props.subjectId,
    reason: '',
    note: '',
});

async function start(): Promise<void> {
    open.value = true;
    await nextTick();
    reason.value?.focus();
}

function send(): void {
    form.post('/reports', {
        preserveScroll: true,
        onSuccess: () => {
            open.value = false;
            sent.value = true;
            form.reset('reason', 'note');
        },
    });
}
</script>

<template>
    <div v-if="shown" class="text-sm" :class="{ 'basis-full': open }">
        <p v-if="sent" class="text-muted-foreground" role="status">{{ t('Reported. Thanks.') }}</p>
        <button
            v-else-if="!open"
            type="button"
            class="text-muted-foreground underline-offset-4 hover:underline"
            :aria-expanded="false"
            @click="start"
        >
            {{ t('Report') }}
        </button>
        <form v-else class="mt-2 grid max-w-md gap-3 rounded-md border p-3" novalidate @submit.prevent="send">
            <div class="grid gap-1.5">
                <Label :for="`${id}-reason`">{{ t('What is wrong with it?') }}</Label>
                <select
                    :id="`${id}-reason`"
                    ref="reason"
                    v-model="form.reason"
                    class="h-9 rounded-md border bg-background px-2"
                    :aria-invalid="Boolean(form.errors.reason)"
                    required
                >
                    <option value="" disabled>{{ t('Choose a reason') }}</option>
                    <option v-for="choice in reports?.reasons ?? []" :key="choice.key" :value="choice.key">
                        {{ choice.label }}
                    </option>
                </select>
                <InputError :message="form.errors.reason" />
            </div>
            <div class="grid gap-1.5">
                <Label :for="`${id}-note`">{{ t('Anything staff should know (optional)') }}</Label>
                <textarea
                    :id="`${id}-note`"
                    v-model="form.note"
                    rows="3"
                    maxlength="1000"
                    class="rounded-md border bg-background px-2 py-1.5"
                    :aria-invalid="Boolean(form.errors.note)"
                />
                <InputError :message="form.errors.note ?? form.errors.subject_id" />
            </div>
            <p class="text-muted-foreground">
                {{ t("Staff see your report, but the person you report doesn't learn who sent it.") }}
            </p>
            <div class="flex gap-2">
                <Button type="submit" size="sm" :disabled="form.processing">{{ t('Send report') }}</Button>
                <Button type="button" size="sm" variant="ghost" @click="open = false">{{ t('Cancel') }}</Button>
            </div>
        </form>
    </div>
</template>
