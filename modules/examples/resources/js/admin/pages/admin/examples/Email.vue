<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { computed } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import ExampleSource from '../../../components/ExampleSource.vue';

// The email module's screens are the demo: this page says where each part is and how a module sends
// a template email. It needs the email module installed (`npm run module:add email`).
const page = usePage();
const installed = computed(() => (page.props.modules.email as { enabled?: boolean } | undefined)?.enabled === true);

// A literal placeholder, kept out of the template so Vue doesn't read its braces.
const placeholder = '{{ style.button }}';
const urlPlaceholder = '{{ url }}';

const sending = `use cms_module_email::mjml::Values;
use cms_module_email::sending::{self, Outgoing};

sending::send(Outgoing {
    to: user.email.clone(),
    user_id: Some(user.id),
    template: "message".to_owned(),      // the template's key on this site
    locale: user.locale.clone(),
    values: Values::new()
        .text("heading", "Your export is ready")
        .text("text", "It's waiting in your account.")
        .text("button", "Download")
        .text("url", url),
    source: "reviews".to_owned(),        // shown in the send log
    ..Outgoing::default()                // reference, subject, tracking, UTM tags
})
.await?;`;
</script>

<template>
    <PageMeta title="Example: email templates" />

    <UAlert
        v-if="!installed"
        class="mb-4 max-w-4xl"
        color="warning"
        variant="subtle"
        title="The email module isn't installed"
        description="Run npm run module:add email and restart to try this demo."
    />

    <div class="grid max-w-4xl gap-4 md:grid-cols-2">
        <UCard class="md:col-span-2">
            <p class="mb-1 font-medium">Templates in MJML, with a live preview</p>
            <p class="text-sm text-muted">
                <Link href="/admin/email" class="underline underline-offset-4">Admin → Email</Link> lists the site's
                templates; a new site starts with <code>message</code> and <code>newsletter</code>. Open one and change
                the MJML: the preview on the right is compiled on the server with <code>mrml</code> and redrawn in a
                sandboxed frame. Switch between Desktop and Mobile, fill in the sample values, and press
                <strong>Send a test to me</strong>.
            </p>
        </UCard>

        <UCard>
            <p class="mb-1 font-medium">One style for every email</p>
            <p class="text-sm text-muted">
                <Link href="/admin/settings/modules/email" class="underline underline-offset-4"
                    >Admin → Settings → Email</Link
                >
                has the logo, colours, font, button shape, width, footer and postal address. Templates use them as
                <code>{{ placeholder }}</code> and so on, so changing the button colour there restyles every template.
            </p>
        </UCard>

        <UCard>
            <p class="mb-1 font-medium">Versions per language</p>
            <p class="text-sm text-muted">
                Every save is a new version in one language, with a note. Pick another language to write its
                translation, which starts as a copy of the default one, and use <strong>Restore</strong> on an older
                version to bring it back as the newest.
            </p>
        </UCard>

        <UCard class="md:col-span-2">
            <p class="mb-1 font-medium">Sending one from a module</p>
            <p class="mb-2 text-sm text-muted">
                A module that depends on <code>cms-module-email</code> sends by the template's key. The email is
                rendered for the recipient's language, logged without the address, and sent from the queue within the
                site's rate. An address on the suppression list isn't sent to: the log says <strong>Suppressed</strong>.
                Marketing email gets the module's unsubscribe link unless it brings its own
                <code>unsubscribe_url</code>.
            </p>
            <pre class="overflow-x-auto rounded bg-elevated p-3 text-xs"><code>{{ sending }}</code></pre>
        </UCard>

        <UCard>
            <p class="mb-1 font-medium">Unsubscribing and the suppression list</p>
            <p class="text-sm text-muted">
                Make a marketing template, send yourself a test and open its unsubscribe link: the page asks first, then
                adds your address to
                <Link href="/admin/email/suppressions" class="underline underline-offset-4"
                    >Admin → Email → Suppressions</Link
                >
                as a hash. Send another test: it's refused, and the
                <Link href="/admin/email/sends" class="underline underline-offset-4">sending log</Link> says why. Take
                the address off the list to get email again.
            </p>
        </UCard>

        <UCard>
            <p class="mb-1 font-medium">Bounces</p>
            <p class="text-sm text-muted">
                <Link href="/admin/email/bounces" class="underline underline-offset-4">Admin → Email → Bounces</Link>
                shows a webhook address and secret for the main mail provider and each backup, or takes an IMAP mailbox
                for SMTP. A hard bounce or a spam complaint suppresses the address; soft bounces do once they repeat.
                The tests in
                <code>modules/email/tests</code> post signed reports from each provider.
            </p>
        </UCard>

        <UCard>
            <p class="mb-1 font-medium">The MJML compiler</p>
            <p class="text-sm text-muted">
                Templates compile on the server with <code>mrml</code>. For a component it doesn't support,
                <Link href="/admin/email/compiler" class="underline underline-offset-4"
                    >Admin → Email → MJML compiler</Link
                >
                switches to the official MJML API with an application id and secret. What it compiles is cached, so a
                campaign calls it once; <code>modules/email/src/compiler.rs</code> falls back to the built-in compiler
                when the API doesn't answer.
            </p>
        </UCard>

        <UCard class="md:col-span-2">
            <p class="mb-1 font-medium">Account emails in the site's style</p>
            <p class="text-sm text-muted">
                Ask for a password reset from the login page: the email comes in the site's style, with the logo and
                footer from Settings. Set <strong>Account emails</strong> there to <em>Editable</em> and
                <Link href="/admin/email" class="underline underline-offset-4">Admin → Email</Link> lists
                <code>core.reset-password</code> and the other account emails to rewrite. Remove
                <code>{{ urlPlaceholder }}</code> and saving refuses; a version that can't be made sends the built-in
                email. The kernel's mailer asks the module for these emails, so they still go out when the module is
                off.
            </p>
        </UCard>

        <UCard class="md:col-span-2">
            <p class="mb-1 font-medium">Campaigns, and opens and clicks</p>
            <p class="text-sm text-muted">
                The newsletter's campaigns go through these templates. Tag a few subscribers under
                <Link href="/admin/newsletter" class="underline underline-offset-4">Admin → Newsletter</Link>, then
                write a campaign for that tag: the editor counts the audience as you choose, and the preview shows the
                email in its template for each language. Schedule it a minute ahead and the queue sends it in batches;
                pause and resume it to see it carry on where it stopped. With tracking on <em>Counts only</em> (Admin →
                Settings → Email), its links go through <code>/email/c/…</code> and an image at <code>/email/o/…</code>
                counts opens, and the campaign shows how many, never who. Before it's sent, the campaign warns if the
                sender's domain has no DKIM or DMARC record;
                <Link href="/admin/settings/email" class="underline underline-offset-4"
                    >Admin → Settings → Email delivery</Link
                >
                shows all three records for each provider.
            </p>
        </UCard>

        <UCard class="md:col-span-2">
            <p class="mb-1 font-medium">Members who opt in</p>
            <p class="text-sm text-muted">
                Switch on <em>Offer the newsletter to members</em> under
                <Link href="/admin/settings/modules/newsletter" class="underline underline-offset-4"
                    >Admin → Settings → Newsletter</Link
                >, then sign up on the site in a private window: the form has an unticked
                <em>Email me news and offers</em> box. Tick it and confirm the address with the link the site sends, and
                the subscriber shows up under Admin → Newsletter with the source <code>account</code>. The same switch
                is under Settings → Profile. In the campaign editor, <em>Save this audience</em> keeps a language and
                filters to pick again later, and <em>Written in → MJML</em> turns the campaign into the whole email to
                edit; <em>Save as template</em> on its page keeps it under Admin → Email.
            </p>
        </UCard>
    </div>

    <ExampleSource
        :files="[
            'modules/email/src/sending.rs                (send, render, DeliverEmail)',
            'modules/email/src/account_mail.rs           (the account emails, restyled for the kernel mailer)',
            'modules/email/src/unsubscribe.rs            (the signed unsubscribe link and page)',
            'modules/email/src/bounces.rs, mailbox.rs    (provider webhooks, the SMTP bounce mailbox)',
            'modules/email/src/tracking.rs               (opens, clicks and UTM tags)',
            'modules/newsletter/src/delivery.rs          (campaign batches, pause and resume, safety stops)',
            'modules/newsletter/src/members.rs           (the opt-in on the sign-up form and the profile page)',
            'modules/email/src/mjml.rs                   (compiling, placeholders, the preview line)',
            'modules/email/src/style.rs, starters.rs     (the email style and the starter templates)',
            'modules/email/resources/js/admin/pages/admin/email/Template.vue',
            'docs/features/email.md',
        ]"
    />
</template>
