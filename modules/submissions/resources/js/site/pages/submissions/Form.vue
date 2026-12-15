<script setup lang="ts">
import { Link, router, useForm } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import InputError from '@/site/components/InputError.vue';
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { Alert, AlertDescription, AlertTitle } from '@/site/components/ui/alert';
import { Button } from '@/site/components/ui/button';
import { Checkbox } from '@/site/components/ui/checkbox';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';
import type { ContentField, ContentType, MemberEntry, MemberPicture } from '@/shared/types';

// Server side: modules/submissions/src/entries.rs (pictures: pictures.rs). Only fields the server
// lets members fill in reach this form (fields::handled).
const props = defineProps<{
    contentType: ContentType;
    review: boolean;
    entry: MemberEntry | null;
    pictures: MemberPicture[];
}>();

const { t } = useI18n();

// What a field holds in the form: text for most kinds, a number, yes or no, or picture ids.
type Value = string | number | boolean | number[] | null;

function initial(field: ContentField): Value {
    const value = props.entry?.values[field.key] as Value | undefined;
    if (field.kind === 'toggle') return value === true;
    if (field.kind === 'media') {
        const ids = Array.isArray(value) ? value : typeof value === 'number' ? [value] : [];
        return field.many ? ids : (ids[0] ?? null);
    }
    return value ?? '';
}

const form = useForm({
    content_type: props.contentType.key,
    title: props.entry?.title ?? '',
    summary: props.entry?.summary ?? '',
    body: props.entry?.body ?? '',
    fields: Object.fromEntries(props.contentType.fields.map((field) => [field.key, initial(field)])) as Record<
        string,
        Value
    >,
    send: false,
});

const editable = computed(() => !props.entry?.removed);
// A draft or a sent-back entry can be kept as it is; anything else is sent whenever it's saved.
const keepable = computed(() => !props.entry || ['draft', 'returned'].includes(props.entry.state));
const sendLabel = computed(() => (props.review ? t(`Send for review`) : t(`Publish`)));

function save(send: boolean): void {
    form.send = send;
    const options = { preserveScroll: true };
    if (props.entry) form.put(`/submissions/${props.entry.id}`, options);
    else form.post('/submissions', options);
}

function withdraw(): void {
    if (!props.entry || !window.confirm(t(`Withdraw this entry? It's deleted and can't be brought back.`))) return;
    router.delete(`/submissions/${props.entry.id}`);
}

function picked(field: ContentField, id: number): boolean {
    const value = form.fields[field.key];
    return Array.isArray(value) ? value.includes(id) : value === id;
}

function pick(field: ContentField & { kind: 'media' }, id: number, on: boolean): void {
    if (!field.many) {
        form.fields[field.key] = on ? id : null;
        return;
    }
    const ids = (form.fields[field.key] as number[]).filter((known) => known !== id);
    form.fields[field.key] = on ? [...ids, id] : ids;
}

const body = ref<HTMLTextAreaElement>();

function insert(picture: MemberPicture): void {
    const text = `![${picture.name.replace(/[[\]]/g, '')}](${picture.url})`;
    const at = body.value?.selectionStart ?? form.body.length;
    const before = form.body.slice(0, at);
    const gap = before === '' || before.endsWith('\n\n') ? '' : before.endsWith('\n') ? '\n' : '\n\n';
    form.body = `${before}${gap}${text}\n\n${form.body.slice(at)}`;
}

const file = ref<HTMLInputElement>();
const upload = useForm({ picture: null as File | null });

function uploadPicture(event: Event): void {
    upload.picture = (event.target as HTMLInputElement).files?.[0] ?? null;
    if (!upload.picture) return;
    upload.post('/submissions/pictures', {
        preserveScroll: true,
        preserveState: true,
        forceFormData: true,
        onFinish: () => {
            upload.reset();
            if (file.value) file.value.value = '';
        },
    });
}

const deleting = useForm({});

function deletePicture(picture: MemberPicture): void {
    if (!window.confirm(t(`Delete this picture?`))) return;
    deleting.delete(`/submissions/pictures/${picture.id}`, { preserveScroll: true, preserveState: true });
}

const fieldError = (key: string) => (form.errors as Record<string, string | undefined>)[`fields.${key}`];
</script>

<template>
    <SiteLayout :title="entry ? entry.title : t(`New :type`, { type: t(contentType.singular).toLowerCase() })" noindex>
        <p class="text-sm">
            <Link href="/submissions" class="text-primary underline-offset-4 hover:underline">{{
                t(`Your submissions`)
            }}</Link>
        </p>
        <h1 class="mt-2 text-3xl font-semibold tracking-tight">
            {{ entry ? entry.title : t(`New :type`, { type: t(contentType.singular).toLowerCase() }) }}
        </h1>

        <Alert v-if="entry?.removed" variant="destructive" class="mt-6">
            <AlertTitle>{{ t(`Staff removed this entry`) }}</AlertTitle>
            <AlertDescription>{{ t(`It's off the site and can't be changed. You can withdraw it.`) }}</AlertDescription>
        </Alert>
        <Alert v-else-if="entry?.state === 'returned'" variant="destructive" class="mt-6">
            <AlertTitle>{{ t(`Staff sent this back`) }}</AlertTitle>
            <AlertDescription>
                {{ entry.reason ?? t(`It's off the site until staff approve it again.`) }}
            </AlertDescription>
        </Alert>
        <Alert v-else-if="entry?.state === 'waiting'" class="mt-6">
            <AlertTitle>{{ t(`Waiting for review`) }}</AlertTitle>
            <AlertDescription>{{ t(`Staff will look at it soon. You can still change it.`) }}</AlertDescription>
        </Alert>
        <p v-else-if="entry?.state === 'live' && entry.url" class="mt-6 text-sm">
            {{ t(`It's live at`) }}
            <a :href="entry.url" class="text-primary underline-offset-4 hover:underline">{{ entry.url }}</a>.
            <template v-if="review">{{ t(`Changes wait for review, and it's off the site until then.`) }}</template>
        </p>

        <form class="mt-8 grid max-w-2xl gap-5" novalidate @submit.prevent="save(true)">
            <fieldset :disabled="!editable" class="grid gap-5">
                <div class="grid gap-2">
                    <Label for="title">{{ t(`Title`) }}</Label>
                    <Input
                        id="title"
                        v-model="form.title"
                        maxlength="255"
                        required
                        :aria-invalid="Boolean(form.errors.title)"
                    />
                    <InputError :message="form.errors.title" />
                </div>

                <div class="grid gap-2">
                    <Label for="summary">{{ t(`Summary`) }}</Label>
                    <textarea
                        id="summary"
                        v-model="form.summary"
                        rows="2"
                        maxlength="500"
                        class="rounded-md border bg-background px-3 py-2 text-sm"
                        :aria-invalid="Boolean(form.errors.summary)"
                    />
                    <InputError :message="form.errors.summary" />
                </div>

                <div class="grid gap-2">
                    <Label for="body">{{ t(`Text`) }}</Label>
                    <textarea
                        id="body"
                        ref="body"
                        v-model="form.body"
                        rows="12"
                        maxlength="20000"
                        class="rounded-md border bg-background px-3 py-2 font-mono text-sm"
                        :aria-invalid="Boolean(form.errors.body)"
                        aria-describedby="body-hint"
                    />
                    <p id="body-hint" class="text-xs text-muted-foreground">
                        {{ t(`Markdown: **bold**, *italic*, [a link](https://…), ## a heading. Add pictures below.`) }}
                    </p>
                    <InputError :message="form.errors.body" />
                </div>

                <div v-for="field in contentType.fields" :key="field.key" class="grid gap-2">
                    <Label v-if="field.kind === 'toggle'" class="font-normal">
                        <Checkbox
                            :model-value="form.fields[field.key] === true"
                            @update:model-value="form.fields[field.key] = $event === true"
                        />
                        {{ t(field.label) }}
                    </Label>
                    <template v-else-if="field.kind === 'media'">
                        <span class="text-sm font-medium">
                            {{ t(field.label) }}<span v-if="field.required" aria-hidden="true"> *</span>
                        </span>
                        <p v-if="!pictures.length" class="text-sm text-muted-foreground">
                            {{ t(`Upload pictures below, then choose them here.`) }}
                        </p>
                        <div v-else class="flex flex-wrap gap-2">
                            <label
                                v-for="picture in pictures"
                                :key="picture.id"
                                class="relative cursor-pointer rounded-md border p-1 has-[:checked]:ring-2 has-[:checked]:ring-primary"
                            >
                                <input
                                    :type="field.many ? 'checkbox' : 'radio'"
                                    :name="`field-${field.key}`"
                                    class="sr-only"
                                    :checked="picked(field, picture.id)"
                                    @change="pick(field, picture.id, ($event.target as HTMLInputElement).checked)"
                                />
                                <img :src="picture.thumb" :alt="picture.name" class="size-20 rounded object-cover" />
                            </label>
                            <Button
                                v-if="!field.many && form.fields[field.key] !== null"
                                type="button"
                                variant="ghost"
                                size="sm"
                                @click="form.fields[field.key] = null"
                            >
                                {{ t(`None`) }}
                            </Button>
                        </div>
                    </template>
                    <template v-else>
                        <Label :for="`field-${field.key}`">
                            {{ t(field.label) }}<span v-if="field.required" aria-hidden="true"> *</span>
                        </Label>
                        <textarea
                            v-if="field.kind === 'long_text' || field.kind === 'markdown'"
                            :id="`field-${field.key}`"
                            v-model="form.fields[field.key] as string"
                            rows="4"
                            :maxlength="field.max"
                            class="rounded-md border bg-background px-3 py-2 text-sm"
                            :aria-invalid="Boolean(fieldError(field.key))"
                        />
                        <select
                            v-else-if="field.kind === 'choice'"
                            :id="`field-${field.key}`"
                            v-model="form.fields[field.key]"
                            class="h-9 rounded-md border bg-background px-2"
                            :aria-invalid="Boolean(fieldError(field.key))"
                        >
                            <option value="">{{ t(`Choose…`) }}</option>
                            <option v-for="[value, label] in field.options" :key="value" :value="value">
                                {{ t(label) }}
                            </option>
                        </select>
                        <input
                            v-else-if="field.kind === 'colour'"
                            :id="`field-${field.key}`"
                            v-model="form.fields[field.key]"
                            type="color"
                            class="h-9 w-16 rounded-md border bg-background"
                        />
                        <Input
                            v-else
                            :id="`field-${field.key}`"
                            v-model="form.fields[field.key] as string"
                            :type="
                                field.kind === 'number'
                                    ? 'number'
                                    : field.kind === 'date'
                                      ? 'date'
                                      : field.kind === 'date_time'
                                        ? 'datetime-local'
                                        : field.kind === 'phone'
                                          ? 'tel'
                                          : 'text'
                            "
                            :inputmode="field.kind === 'link' ? 'url' : undefined"
                            :min="field.kind === 'number' ? field.min : undefined"
                            :max="field.kind === 'number' ? field.max : undefined"
                            :maxlength="field.kind === 'text' ? field.max : undefined"
                            :aria-invalid="Boolean(fieldError(field.key))"
                        />
                    </template>
                    <InputError :message="fieldError(field.key)" />
                </div>
            </fieldset>

            <div v-if="editable" class="flex flex-wrap gap-2">
                <Button
                    v-if="keepable"
                    type="button"
                    variant="outline"
                    :disabled="form.processing"
                    @click="save(false)"
                >
                    {{ t(`Save draft`) }}
                </Button>
                <Button type="submit" :disabled="form.processing">
                    {{ keepable ? sendLabel : review ? t(`Save and send for review`) : t(`Save`) }}
                </Button>
            </div>
            <p v-if="editable && keepable && review" class="text-sm text-muted-foreground">
                {{ t(`Staff look at it before it appears on the site.`) }}
            </p>
        </form>

        <section v-if="editable" class="mt-10 grid max-w-2xl gap-3" aria-labelledby="pictures-heading">
            <h2 id="pictures-heading" class="font-medium">{{ t(`Your pictures`) }}</h2>
            <p class="text-sm text-muted-foreground">
                {{ t(`JPEG, PNG, GIF or WebP, up to 5 MB. Where and with what a photo was taken is removed.`) }}
            </p>
            <div>
                <!-- The browser's own control speaks the browser's language: the button speaks the site's. -->
                <input
                    ref="file"
                    type="file"
                    accept="image/jpeg,image/png,image/gif,image/webp"
                    class="sr-only"
                    tabindex="-1"
                    aria-hidden="true"
                    :disabled="upload.processing"
                    @change="uploadPicture"
                />
                <Button type="button" variant="outline" size="sm" :disabled="upload.processing" @click="file?.click()">
                    {{ upload.processing ? t(`Uploading…`) : t(`Upload a picture`) }}
                </Button>
                <InputError :message="upload.errors.picture" />
                <InputError :message="(deleting.errors as Record<string, string | undefined>).picture" />
            </div>
            <ul v-if="pictures.length" class="grid grid-cols-2 gap-3 sm:grid-cols-4">
                <li v-for="picture in pictures" :key="picture.id" class="grid min-w-0 gap-1">
                    <img
                        :src="picture.thumb"
                        :alt="picture.name"
                        class="aspect-square w-full rounded-md object-cover"
                    />
                    <span class="truncate text-xs text-muted-foreground">{{ picture.name }}</span>
                    <div class="flex flex-wrap gap-1">
                        <Button type="button" variant="outline" size="sm" @click="insert(picture)">{{
                            t(`Put in text`)
                        }}</Button>
                        <Button
                            type="button"
                            variant="ghost"
                            size="sm"
                            :disabled="deleting.processing"
                            @click="deletePicture(picture)"
                        >
                            {{ t(`Delete`) }}
                        </Button>
                    </div>
                </li>
            </ul>
        </section>

        <section v-if="entry" class="mt-10 max-w-2xl border-t pt-6">
            <Button type="button" variant="destructive" size="sm" @click="withdraw">{{ t(`Withdraw entry`) }}</Button>
        </section>
    </SiteLayout>
</template>
