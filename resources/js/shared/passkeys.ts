// Passkeys in the browser: the server sends WebAuthn options as JSON, the browser turns them into a
// credential, and the credential goes back as JSON. Only modern browsers (with the JSON helpers)
// are offered passkeys; checked after mount, as the server render has no `window`.
import { router, useHttp } from '@inertiajs/vue3';
import { onMounted, ref } from 'vue';

function supported(): boolean {
    return (
        typeof window !== 'undefined' &&
        typeof window.PublicKeyCredential?.parseCreationOptionsFromJSON === 'function' &&
        typeof window.PublicKeyCredential?.parseRequestOptionsFromJSON === 'function'
    );
}

/** The browser cancelled or timed out (the person closed the prompt): not worth an error. */
function cancelled(error: unknown): boolean {
    return error instanceof DOMException && (error.name === 'NotAllowedError' || error.name === 'AbortError');
}

export function usePasskeys() {
    const available = ref(false);
    const busy = ref(false);
    const failed = ref(false);
    onMounted(() => (available.value = supported()));

    const signInOptions = useHttp<Record<string, never>, PublicKeyCredentialRequestOptionsJSON>(
        'post',
        '/login/passkey/options',
        {},
    );
    const registrationOptions = useHttp<Record<string, never>, PublicKeyCredentialCreationOptionsJSON>(
        'post',
        '/settings/passkeys/options',
        {},
    );

    async function run(step: () => Promise<void>): Promise<void> {
        busy.value = true;
        failed.value = false;
        try {
            await step();
        } catch (error) {
            failed.value = !cancelled(error);
        } finally {
            busy.value = false;
        }
    }

    /** Asks the browser for one of this site's passkeys and signs in with it. */
    function signIn(onError: (errors: Record<string, string>) => void): Promise<void> {
        return run(async () => {
            const publicKey = PublicKeyCredential.parseRequestOptionsFromJSON(await signInOptions.submit());
            const credential = (await navigator.credentials.get({ publicKey })) as PublicKeyCredential | null;
            if (!credential) return;

            router.post('/login/passkey', { credential: JSON.stringify(credential.toJSON()) }, { onError });
        });
    }

    /** Creates a passkey on this device and adds it to the account as `name`. */
    function register(name: string, onError: (errors: Record<string, string>) => void): Promise<void> {
        return run(async () => {
            const publicKey = PublicKeyCredential.parseCreationOptionsFromJSON(await registrationOptions.submit());
            const credential = (await navigator.credentials.create({ publicKey })) as PublicKeyCredential | null;
            if (!credential) return;

            router.post(
                '/settings/passkeys',
                { name, credential: JSON.stringify(credential.toJSON()) },
                { preserveScroll: true, onError },
            );
        });
    }

    return { available, busy, failed, signIn, register };
}
