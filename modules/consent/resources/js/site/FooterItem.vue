<script setup lang="ts">
// The footer's "Privacy choices" link and the banner that asks before third-party scripts load
// (modules/consent/src/consent.rs). Shown only when the admin has
// active scripts, and again whenever that list changes. "Reject all" is as easy as "Accept all".
// The choice lives in a first-party cookie and is recorded anonymously; scripts the visitor agreed
// to are added by this (nonced) code, which the content security policy trusts. Withdrawing consent
// reloads the page, since a script can't be unloaded.
import { useHttp, usePage } from '@inertiajs/vue3';
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { Button } from '@/site/components/ui/button';
import { Checkbox } from '@/site/components/ui/checkbox';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { SiteConsent } from '@/shared/types';

type Category = 'analytics' | 'marketing';
interface Choice {
    version: string;
    visitor: string;
    analytics: boolean;
    marketing: boolean;
}

const COOKIE = 'cms_consent';
const OPEN_EVENT = 'consent:open';

const page = usePage();
const { t } = useI18n();
const consent = computed(() => page.props.modules.consent as SiteConsent | undefined);
const categories = computed(() => [...new Set(consent.value?.scripts.map((script) => script.category))] as Category[]);

const open = ref(false);
const picked = ref<Record<Category, boolean>>({ analytics: false, marketing: false });
const record = useHttp<Omit<Choice, never>, { recorded: boolean }>('post', route('consent.site.store'), {
    version: '',
    visitor: '',
    analytics: false,
    marketing: false,
});

function read(): Choice | null {
    const raw = document.cookie
        .split('; ')
        .find((part) => part.startsWith(`${COOKIE}=`))
        ?.slice(COOKIE.length + 1);
    const [version, flags, visitor] = decodeURIComponent(raw ?? '').split('.');
    if (!version || !flags || !visitor) {
        return null;
    }
    return { version, visitor, analytics: flags[0] === '1', marketing: flags[1] === '1' };
}

function write(choice: Choice): void {
    const flags = `${choice.analytics ? 1 : 0}${choice.marketing ? 1 : 0}`;
    const secure = location.protocol === 'https:' ? '; Secure' : '';
    document.cookie = `${COOKIE}=${encodeURIComponent(`${choice.version}.${flags}.${choice.visitor}`)}; Max-Age=31536000; Path=/; SameSite=Lax${secure}`;
}

function load(choice: Choice): void {
    for (const script of consent.value?.scripts ?? []) {
        const allowed = choice[script.category as Category] === true;
        const id = `consent-script-${script.id}`;
        if (allowed && !document.getElementById(id)) {
            const element = document.createElement('script');
            element.id = id;
            element.src = script.url;
            element.async = true;
            element.referrerPolicy = 'strict-origin-when-cross-origin';
            document.head.append(element);
        }
    }
}

function choose(analytics: boolean, marketing: boolean): void {
    if (!consent.value) {
        return;
    }
    const before = read();
    const choice: Choice = {
        version: consent.value.version,
        visitor: before?.visitor ?? crypto.randomUUID(),
        analytics,
        marketing,
    };
    write(choice);
    Object.assign(record, choice);
    void record.submit().catch(() => undefined);
    open.value = false;

    const withdrawn = (before?.analytics && !analytics) || (before?.marketing && !marketing);
    if (withdrawn) {
        location.reload();
    } else {
        load(choice);
    }
}

function reopen(): void {
    const current = read();
    picked.value = { analytics: current?.analytics ?? false, marketing: current?.marketing ?? false };
    open.value = true;
}

onMounted(() => {
    window.addEventListener(OPEN_EVENT, reopen);
    if (!consent.value) {
        return;
    }
    const current = read();
    if (current?.version === consent.value.version) {
        load(current);
    } else {
        open.value = true;
    }
});

onBeforeUnmount(() => window.removeEventListener(OPEN_EVENT, reopen));
</script>

<template>
    <button v-if="consent" type="button" class="text-left hover:text-foreground" @click="reopen">
        {{ t('Privacy choices') }}
    </button>
    <section
        v-if="consent && open"
        role="dialog"
        aria-labelledby="consent-title"
        class="fixed inset-x-4 bottom-4 z-50 mx-auto max-w-xl rounded-lg border bg-background p-5 shadow-lg"
    >
        <h2 id="consent-title" class="font-semibold">{{ t('Your privacy') }}</h2>
        <p class="mt-1 text-sm text-muted-foreground">
            {{ t('This site would like to load the services below. Nothing loads until you choose.') }}
        </p>

        <div class="mt-4 space-y-3">
            <div v-for="category in categories" :key="category" class="flex items-start gap-3">
                <Checkbox :id="`consent-${category}`" v-model="picked[category]" />
                <div class="grid gap-0.5">
                    <Label :for="`consent-${category}`">
                        {{ category === 'analytics' ? t('Analytics') : t('Marketing') }}
                    </Label>
                    <p class="text-xs text-muted-foreground">
                        {{
                            consent.scripts
                                .filter((script) => script.category === category)
                                .map((script) => script.name)
                                .join(', ')
                        }}
                    </p>
                </div>
            </div>
        </div>

        <div class="mt-5 flex flex-wrap gap-2">
            <Button variant="outline" @click="choose(false, false)">{{ t('Reject all') }}</Button>
            <Button variant="outline" @click="choose(picked.analytics, picked.marketing)">
                {{ t('Save choices') }}
            </Button>
            <Button @click="choose(true, true)">{{ t('Accept all') }}</Button>
        </div>
    </section>
</template>
