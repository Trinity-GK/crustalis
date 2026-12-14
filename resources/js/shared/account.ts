/**
 * Where "my account" links go: the profile when the accounts module is installed, else two-factor
 * setup, the one account page the kernel keeps.
 */
export function accountHome(props: { accountPages: boolean }): string {
    return props.accountPages ? '/settings/profile' : '/settings/two-factor';
}
