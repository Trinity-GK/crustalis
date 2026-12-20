use std::collections::BTreeSet;

use laravel::auth::{Access, Authenticatable, MustVerifyEmail, RememberToken, policy};
use laravel::crypt::Encrypted;
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::SiteRole;
use crate::models::role::{Permission, SUPER_ROLE, permissions_for};
use crate::support::two_factor;
use ts_rs::TS;

/// Why staff who signed in with only the password can't add a second factor (`owes_passkey_sign_in`).
pub const PASSKEY_FIRST: &str = "Sign in with your passkey first: this session signed in with the password alone.";

/// Who signed in with a passkey in this browser session: the session key, and the request context
/// key `ensure_account_is_active` copies it to (0 when nobody did) for [`User::owes_two_factor`].
pub const PASSKEY_SESSION: &str = "auth.passkey_user";

#[model]
#[derive(Authenticatable, MustVerifyEmail, TS)]
#[ts(export)]
pub struct User {
    pub id: u64,
    pub name: String,
    pub email: String,
    #[ts(type = "string | null")]
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    /// The key of the user's role in the `roles` table.
    #[default]
    pub role: String,
    #[ts(type = "string | null")]
    pub suspended_at: Option<Timestamp>,
    /// An account that acts on its own, such as an API integration: it has a role and shows in
    /// the audit log by name, but never signs in ([`User::may_sign_in`]).
    #[default]
    pub service_account: bool,
    #[serde(skip)]
    pub two_factor_secret: Option<Encrypted<String>>,
    #[serde(skip)]
    pub two_factor_recovery_codes: Option<Encrypted<Vec<String>>>,
    #[ts(type = "string | null")]
    pub two_factor_confirmed_at: Option<Timestamp>,
    #[serde(skip)]
    pub two_factor_last_step: Option<i64>,
    /// The language the user chose, for pages and email when they have no session choice.
    pub locale: Option<String>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

impl User {
    /// Admins hold every permission, including ones added in later versions.
    pub fn is_admin(&self) -> bool {
        self.role == SUPER_ROLE
    }

    pub async fn can_do(&self, permission: Permission) -> laravel::Result<bool> {
        if self.is_admin() {
            return Ok(true);
        }

        Ok(permissions_for(self.role_here().await?).await?.contains(&permission))
    }

    /// Whether they hold `permission` on every site. Things that reach the whole installation (its
    /// mail provider, backups, plugins, accounts and roles, which apply everywhere) need this: a
    /// role given for one site mustn't reach the others.
    pub async fn can_do_everywhere(&self, permission: Permission) -> laravel::Result<bool> {
        if self.is_admin() {
            return Ok(true);
        }

        Ok(self.permissions_everywhere().await?.contains(&permission))
    }

    /// Every role they hold: their role everywhere (`users.role`) and each site's own.
    pub async fn roles_anywhere(&self) -> laravel::Result<Vec<String>> {
        let mut roles = vec![self.role.clone()];
        let own = Box::pin(
            SiteRole::query()
                .filter(SiteRole::user_id.eq(self.id))
                .pluck(SiteRole::role),
        )
        .await?;
        for role in own {
            if !roles.contains(&role) {
                roles.push(role);
            }
        }

        Ok(roles)
    }

    /// The permissions they hold on every site (admins: none listed, see [`is_admin`](Self::is_admin)).
    pub async fn permissions_everywhere(&self) -> laravel::Result<BTreeSet<Permission>> {
        let mut everywhere: Option<BTreeSet<Permission>> = None;
        for role in self.roles_anywhere().await? {
            let permissions = permissions_for(role).await?;
            everywhere = Some(match everywhere {
                Some(held) => held.intersection(&permissions).copied().collect(),
                None => permissions.as_ref().clone(),
            });
        }

        Ok(everywhere.unwrap_or_default())
    }

    /// The permissions they hold on at least one site.
    pub async fn permissions_anywhere(&self) -> laravel::Result<BTreeSet<Permission>> {
        let mut anywhere = BTreeSet::new();
        for role in self.roles_anywhere().await? {
            anywhere.extend(permissions_for(role).await?.iter().copied());
        }

        Ok(anywhere)
    }

    /// Their role on the site the request is for (see [`role_on`](Self::role_on)).
    pub async fn role_here(&self) -> laravel::Result<String> {
        self.role_on(crate::support::sites::current_id()).await
    }

    /// Their role on `site`: the one set for that site, or else their role everywhere
    /// (`users.role`). Admins are admins on every site.
    pub async fn role_on(&self, site: u64) -> laravel::Result<String> {
        if self.is_admin() {
            return Ok(self.role.clone());
        }

        // Boxed: permission checks run inside deep request futures, which mustn't grow on the stack.
        let own = Box::pin(
            SiteRole::query()
                .filter(SiteRole::site_id.eq(site) & SiteRole::user_id.eq(self.id))
                .first(),
        )
        .await?;

        Ok(own.map_or_else(|| self.role.clone(), |own| own.role))
    }

    /// Whether they may open the admin while it works on `site`.
    pub async fn is_staff_on(&self, site: u64) -> laravel::Result<bool> {
        if self.is_admin() {
            return Ok(true);
        }

        Ok(permissions_for(self.role_on(site).await?)
            .await?
            .contains(&Permission::AdminAccess))
    }

    /// Staff are users who may open the admin panel.
    pub async fn is_staff(&self) -> laravel::Result<bool> {
        self.can_do(Permission::AdminAccess).await
    }

    /// Whether this user holds every permission `role_key` grants on every site, so making it
    /// someone's role everywhere (`users.role`) isn't an escalation anywhere.
    pub async fn may_grant_role(&self, role_key: &str) -> laravel::Result<bool> {
        if self.is_admin() {
            return Ok(true);
        }

        if role_key == SUPER_ROLE {
            return Ok(false);
        }

        let mine = self.permissions_everywhere().await?;
        let theirs = permissions_for(role_key.to_owned()).await?;

        Ok(theirs.is_subset(&mine))
    }

    /// Staff who still have to set up 2FA (`REQUIRE_STAFF_2FA`) before they may use anything
    /// staff-only: the admin panel, and the live channels that go with it.
    ///
    /// A passkey counts as the second factor when it's how this browser session signed in: someone
    /// with only the password still owes one. Outside a browser session (an AI assistant's token,
    /// issued from a session that passed this check) having a passkey is enough.
    pub async fn owes_two_factor(&self) -> laravel::Result<bool> {
        let enforced = laravel::config()
            .section::<crate::config::cms::Cms>()
            .require_staff_two_factor;
        if !enforced || self.has_two_factor() || !self.is_staff().await? {
            return Ok(false);
        }

        let passkey_session = match laravel::context::get_hidden::<u64>(PASSKEY_SESSION) {
            Some(user_id) => user_id == self.id,
            None => true,
        };

        Ok(!(passkey_session && self.has_passkey().await?))
    }

    /// Turns two-factor sign-in off: the secret, the recovery codes and the last code used go.
    pub async fn disable_two_factor(&mut self) -> laravel::Result<()> {
        laravel::model::update!(self {
            two_factor_secret: None::<Encrypted<String>>,
            two_factor_recovery_codes: None::<Encrypted<Vec<String>>>,
            two_factor_confirmed_at: None::<Timestamp>,
            two_factor_last_step: None::<i64>,
        })
        .await?;

        Ok(())
    }

    /// Staff whose second factor is a passkey, in a session that signed in with the password alone.
    /// The password mustn't be enough to add another second factor (an authenticator app, another
    /// passkey) or a token: they sign in with their passkey first.
    pub async fn owes_passkey_sign_in(&self) -> laravel::Result<bool> {
        Ok(self.owes_two_factor().await? && self.has_passkey().await?)
    }

    /// Whether they have a passkey, or another way in a module counts as two factors
    /// (`AccountHooks::key_sign_in`).
    pub async fn has_passkey(&self) -> laravel::Result<bool> {
        crate::modules::key_sign_in(self).await
    }

    /// Whether this user may manage `other`'s account (their details, password, 2FA, suspension):
    /// only with strictly more power here than `other` has on any site, so two managers can't take
    /// over each other's accounts, nor one site's manager someone with power on another site. Admins
    /// outrank everyone, other admins included, so someone can always recover an account.
    pub async fn outranks(&self, other: &User) -> laravel::Result<bool> {
        if self.is_admin() {
            return Ok(true);
        }

        if other.is_admin() {
            return Ok(false);
        }

        // An account is the same on every site, so what they can do on any site counts.
        let mine = permissions_for(self.role_here().await?).await?;
        let theirs = other.permissions_anywhere().await?;

        Ok(theirs.is_subset(&mine) && theirs.len() < mine.len())
    }

    /// Whether this user holds every one of `permissions` on every site (admins hold them all).
    /// Roles apply on every site, so what a role may grant is measured by this.
    pub async fn holds_all(&self, permissions: &BTreeSet<Permission>) -> laravel::Result<bool> {
        if self.is_admin() {
            return Ok(true);
        }

        let mine = self.permissions_everywhere().await?;

        Ok(permissions.is_subset(&mine))
    }

    /// Their address, lowercased, once they've proven it's theirs. Data stored by address (contact
    /// messages, guest comments, newsletter subscriptions) belongs to an account only through this:
    /// anyone can sign up with someone else's address without confirming it.
    pub fn verified_email(&self) -> Option<String> {
        self.email_verified_at.map(|_| self.email.to_lowercase())
    }

    /// The owner of the address has just proven it (through a sign-in provider or a reset link) on
    /// an account that was never confirmed. Whoever made the account may not have been them, so
    /// nothing they set up survives: password, "remember me", two-factor, passkeys, the ways in that
    /// modules keep (`AccountHooks::reclaim`, such as linked accounts), other sessions, and, through
    /// `PasswordChanged`, API tokens. The account is then confirmed.
    pub async fn reclaim(&mut self) -> laravel::Result<()> {
        let password = laravel::str::random(64);
        laravel::model::update!(self {
            password: password.as_str(),
            remember_token: None::<RememberToken>,
            two_factor_secret: None::<Encrypted<String>>,
            two_factor_recovery_codes: None::<Encrypted<Vec<String>>>,
            two_factor_confirmed_at: None::<Timestamp>,
            email_verified_at: laravel::now(),
        })
        .await?;
        crate::modules::reclaim(self).await?;
        laravel::db::table("sessions")
            .filter(laravel::db::col("user_id").eq(self.id))
            .delete()
            .await?;
        crate::emit!(crate::events::PasswordChanged { user_id: self.id });
        crate::emit!(crate::events::SignedOutElsewhere { user_id: self.id });
        Ok(())
    }

    /// Deletes the account with everything kept about the person: what each installed module keeps
    /// (`AccountHooks::forget`), their sessions on every device, and the account (passkeys, linked accounts
    /// and API tokens go with it). All or nothing.
    pub async fn erase(self) -> laravel::Result<()> {
        laravel::db::transaction(async |_| {
            crate::modules::forget(&self).await?;
            laravel::db::table("sessions")
                .filter(laravel::db::col("user_id").eq(self.id))
                .delete()
                .await?;
            self.delete().await?;
            Ok(())
        })
        .await
    }

    pub fn is_suspended(&self) -> bool {
        self.suspended_at.is_some()
    }

    /// Whether the account may have a session: not suspended, and a person rather than a service
    /// account. Every way of signing in asks this.
    pub fn may_sign_in(&self) -> bool {
        !self.is_suspended() && !self.service_account
    }

    pub fn has_two_factor(&self) -> bool {
        self.two_factor_confirmed_at.is_some() && self.two_factor_secret.is_some()
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(&user.name)
    }
}

pub struct UserPolicy;

#[policy]
impl UserPolicy {
    pub async fn view_any(user: &User) -> laravel::Result<bool> {
        user.can_do(Permission::UsersManage).await
    }

    pub async fn create(user: &User) -> laravel::Result<bool> {
        user.can_do(Permission::UsersManage).await
    }

    pub async fn update(user: &User, target: &User) -> laravel::Result<Access> {
        if !user.can_do(Permission::UsersManage).await? {
            return Ok(Access::deny("This action is unauthorized."));
        }

        // Managing someone with as much power as you would let you take over their account...
        if user.id != target.id && !user.outranks(target).await? {
            return Ok(Access::deny(
                "You can only manage users with fewer permissions than you.",
            ));
        }

        Ok(Access::allow())
    }

    pub async fn delete(user: &User, target: &User) -> laravel::Result<Access> {
        if user.id == target.id {
            return Ok(Access::deny("You can't delete your own account from the admin panel."));
        }

        Self::update(user, target).await
    }

    pub async fn reset_two_factor(user: &User, target: &User) -> laravel::Result<Access> {
        if user.id == target.id {
            return Ok(Access::deny("Turn off your own 2FA from your account settings."));
        }

        Self::update(user, target).await
    }

    pub async fn impersonate(user: &User, target: &User) -> laravel::Result<Access> {
        if user.is_suspended() || !user.can_do(Permission::UsersImpersonate).await? || user.id == target.id {
            return Ok(Access::deny("This action is unauthorized."));
        }

        if target.is_staff().await? {
            return Ok(Access::deny("Staff accounts can't be impersonated."));
        }

        if target.is_suspended() {
            return Ok(Access::deny("Suspended accounts can't be impersonated."));
        }

        if target.service_account {
            return Ok(Access::deny("Service accounts can't be impersonated."));
        }

        Ok(Access::allow())
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }

    pub fn admin(self) -> Self {
        self.role("admin")
    }

    pub fn editor(self) -> Self {
        self.role("editor")
    }

    pub fn role(self, key: &'static str) -> Self {
        self.state(move |user, _| user.role(key))
    }

    pub fn suspended(self) -> Self {
        self.state(|user, _| user.suspended_at(laravel::now()))
    }

    pub fn with_two_factor(self) -> Self {
        self.state(|user, _| {
            user.two_factor_secret(two_factor::generate_secret())
                .two_factor_recovery_codes(two_factor::generate_recovery_codes())
                .two_factor_confirmed_at(laravel::now())
        })
    }
}
