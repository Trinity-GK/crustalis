<script setup lang="ts">
// An opening-hours field: times for each day of the week (none: closed), and dates that differ,
// such as holidays. Times that end before they start go on past midnight.
import { computed } from 'vue';
import type { Hours, Span } from '@modules/pages/resources/js/admin/lib/content-fields';
import { DAYS, type Day, dayName } from '@modules/pages/resources/js/places';
import { useI18n } from '@/shared/i18n';

defineProps<{ disabled?: boolean }>();
const value = defineModel<Hours | null>({ required: true });

const { t, locale } = useI18n();
const hours = computed<Hours>(() => value.value ?? {});
const week = computed(() => hours.value.week ?? {});
const exceptions = computed(() => hours.value.exceptions ?? []);

function setWeek(day: Day, spans: Span[]): void {
    value.value = { ...hours.value, week: { ...week.value, [day]: spans } };
}

function setSpan(spans: Span[], index: number, at: 0 | 1, time: string): Span[] {
    return spans.map((span, i) => (i === index ? (at === 0 ? [time, span[1]] : [span[0], time]) : span));
}

/** Monday's times on Tuesday to Friday. */
function copyMonday(): void {
    const monday = week.value.mon ?? [];
    value.value = {
        ...hours.value,
        week: { ...week.value, tue: [...monday], wed: [...monday], thu: [...monday], fri: [...monday] },
    };
}

function setExceptions(next: Array<{ date: string; hours: Span[] }>): void {
    value.value = { ...hours.value, exceptions: next };
}

function setException(index: number, change: Partial<{ date: string; hours: Span[] }>): void {
    setExceptions(exceptions.value.map((exception, i) => (i === index ? { ...exception, ...change } : exception)));
}
</script>

<template>
    <div class="flex flex-col gap-4">
        <table class="w-full text-sm">
            <tbody>
                <tr v-for="(day, index) in DAYS" :key="day" class="align-top">
                    <th scope="row" class="w-28 py-1.5 pe-3 text-start font-medium">
                        {{ dayName(index, locale) }}
                    </th>
                    <td class="py-1">
                        <div class="flex flex-col gap-1.5">
                            <p v-if="!(week[day] ?? []).length" class="py-1 text-muted">{{ t('Closed') }}</p>
                            <div v-for="(span, at) in week[day] ?? []" :key="at" class="flex items-center gap-1.5">
                                <UInput
                                    type="time"
                                    :model-value="span[0]"
                                    :aria-label="t(`Opens on :day`, { day: dayName(index, locale) })"
                                    class="w-28"
                                    :disabled
                                    @update:model-value="
                                        (time: string) => setWeek(day, setSpan(week[day] ?? [], at, 0, time))
                                    "
                                />
                                <span class="text-muted">–</span>
                                <UInput
                                    type="time"
                                    :model-value="span[1]"
                                    :aria-label="t(`Closes on :day`, { day: dayName(index, locale) })"
                                    class="w-28"
                                    :disabled
                                    @update:model-value="
                                        (time: string) => setWeek(day, setSpan(week[day] ?? [], at, 1, time))
                                    "
                                />
                                <UButton
                                    icon="i-lucide-x"
                                    size="xs"
                                    variant="ghost"
                                    color="neutral"
                                    :aria-label="t('Remove these times')"
                                    :disabled
                                    @click="
                                        setWeek(
                                            day,
                                            (week[day] ?? []).filter((_, i) => i !== at),
                                        )
                                    "
                                />
                            </div>
                        </div>
                    </td>
                    <td class="w-24 py-1 text-end">
                        <UButton
                            v-if="(week[day] ?? []).length < 4"
                            icon="i-lucide-plus"
                            size="xs"
                            variant="ghost"
                            color="neutral"
                            :label="t('Times')"
                            :aria-label="t(`Add times on :day`, { day: dayName(index, locale) })"
                            :disabled
                            @click="setWeek(day, [...(week[day] ?? []), ['09:00', '17:00']])"
                        />
                    </td>
                </tr>
            </tbody>
        </table>
        <div class="flex flex-wrap items-center gap-2">
            <UButton
                size="xs"
                variant="outline"
                color="neutral"
                icon="i-lucide-copy"
                :label="t('Copy Monday to Tuesday–Friday')"
                :disabled
                @click="copyMonday"
            />
            <span class="text-xs text-muted">{{ t('Times that end before they start go on past midnight.') }}</span>
        </div>

        <div class="flex flex-col gap-2">
            <p class="text-sm font-medium">{{ t('Dates that differ') }}</p>
            <div
                v-for="(exception, index) in exceptions"
                :key="index"
                class="flex flex-wrap items-center gap-1.5 rounded-md border border-default p-2"
            >
                <UInput
                    type="date"
                    :model-value="exception.date"
                    :aria-label="t('Date')"
                    class="w-40"
                    :disabled
                    @update:model-value="(date: string) => setException(index, { date })"
                />
                <span v-if="!exception.hours.length" class="text-sm text-muted">{{ t('Closed') }}</span>
                <template v-for="(span, at) in exception.hours" :key="at">
                    <UInput
                        type="time"
                        :model-value="span[0]"
                        :aria-label="t('Opens')"
                        class="w-28"
                        :disabled
                        @update:model-value="
                            (time: string) => setException(index, { hours: setSpan(exception.hours, at, 0, time) })
                        "
                    />
                    <span class="text-muted">–</span>
                    <UInput
                        type="time"
                        :model-value="span[1]"
                        :aria-label="t('Closes')"
                        class="w-28"
                        :disabled
                        @update:model-value="
                            (time: string) => setException(index, { hours: setSpan(exception.hours, at, 1, time) })
                        "
                    />
                </template>
                <UButton
                    v-if="!exception.hours.length"
                    size="xs"
                    variant="ghost"
                    color="neutral"
                    icon="i-lucide-clock"
                    :label="t('Open, at other times')"
                    :disabled
                    @click="setException(index, { hours: [['10:00', '14:00']] })"
                />
                <UButton
                    v-else
                    size="xs"
                    variant="ghost"
                    color="neutral"
                    :label="t('Closed all day')"
                    :disabled
                    @click="setException(index, { hours: [] })"
                />
                <UButton
                    icon="i-lucide-trash-2"
                    size="xs"
                    variant="ghost"
                    color="neutral"
                    class="ms-auto"
                    :aria-label="t('Remove this date')"
                    :disabled
                    @click="setExceptions(exceptions.filter((_, i) => i !== index))"
                />
            </div>
            <UButton
                size="xs"
                variant="outline"
                color="neutral"
                icon="i-lucide-calendar-plus"
                class="self-start"
                :label="t('Add a date')"
                :disabled
                @click="setExceptions([...exceptions, { date: '', hours: [] }])"
            />
        </div>
    </div>
</template>
