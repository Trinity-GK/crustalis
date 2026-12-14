//! What a token may do: scopes named `<resource>:<action>`, such as `pages:read` or `pages:write`.
//! The api module declares the scopes of the features it serves itself (the pages, media and
//! comments modules can't depend on this one), and other modules add theirs with [`ApiHooks`]. The
//! token form, the settings screen and the checks all read [`all`].

use laravel::config::Config;
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{Module, enabled, hooks};
use cms_module_media::MANAGE as MEDIA_MANAGE;
use cms_module_pages::permissions::{PAGES_DELETE, PAGES_EDIT, PAGES_PUBLISH};

use crate::settings::ApiSettings;

/// A scope a token can hold.
#[derive(Debug, Clone, Copy)]
pub struct Scope {
    /// `<resource>:<action>`, where the action is `read`, `write`, `publish`, `delete` or a
    /// resource's own, such as `moderate`.
    pub key: &'static str,
    pub title: &'static str,
    /// What it allows, for the token form.
    pub description: &'static str,
    /// What the token's owner must hold on the site for the scope to be offered and to work.
    /// `None`: anyone signed in.
    pub permission: Option<Permission>,
}

impl Scope {
    /// The part before the colon, such as `pages`.
    pub fn resource(&self) -> &'static str {
        resource_of(self.key)
    }

    /// Whether the scope changes anything. Write scopes are off until staff allow writing to their
    /// resource, and their tokens must expire.
    pub fn writes(&self) -> bool {
        !self.key.ends_with(":read")
    }
}

pub fn resource_of(key: &str) -> &str {
    key.split_once(':').map_or(key, |(resource, _)| resource)
}

/// Lets a module add scopes for its own API routes. Register it in `Module::extend` with
/// `extensions.add::<dyn ApiHooks>(self)`; the module's crate depends on `cms-module-api`.
pub trait ApiHooks: Sync {
    fn api_scopes(&self) -> &'static [Scope];
}

const BUILT_IN: &[Scope] = &[
    Scope {
        key: "profile:read",
        title: "Read your profile",
        description: "Your name, email address and role.",
        permission: None,
    },
    Scope {
        key: "pages:read",
        title: "Read pages and posts",
        description: "Pages and posts that are live on the site, and for staff, the items they may see in the admin, drafts included.",
        permission: None,
    },
    Scope {
        key: "pages:write",
        title: "Write pages and posts",
        description: "Create, change and translate pages and posts. Without pages:publish, changes to live ones wait for an editor's approval.",
        permission: Some(PAGES_EDIT),
    },
    Scope {
        key: "pages:publish",
        title: "Publish",
        description: "Publish, schedule and unpublish pages and posts, as your role allows in the editor.",
        permission: Some(PAGES_PUBLISH),
    },
    Scope {
        key: "pages:delete",
        title: "Move to the trash",
        description: "Move pages and posts to the trash, where they can be restored.",
        permission: Some(PAGES_DELETE),
    },
    Scope {
        key: "media:write",
        title: "Upload files",
        description: "Add images and documents to the media library, with the library's checks.",
        permission: Some(MEDIA_MANAGE),
    },
];

/// Scopes of endpoints the api module serves for a module that may be switched off: offered and
/// accepted only while that module is on.
const FOR_MODULES: &[(&str, Scope)] = &[(
    "comments",
    Scope {
        key: "comments:moderate",
        title: "Moderate comments",
        description: "See the comments waiting for moderation, approve them, mark them as spam or hold them again.",
        permission: Some(Permission::Module("comments.moderate")),
    },
)];

/// Every scope of the API and of the modules switched on in `config`, in the order they're offered.
pub fn all(config: &Config) -> Vec<Scope> {
    let modules: Vec<&'static dyn Module> = enabled(config);
    let mut scopes = BUILT_IN.to_vec();
    scopes.extend(
        FOR_MODULES
            .iter()
            .filter(|(name, _)| modules.iter().any(|module| module.name() == *name))
            .map(|(_, scope)| *scope),
    );
    for (_, module) in hooks::<dyn ApiHooks>(&modules) {
        scopes.extend(module.api_scopes().iter().copied());
    }
    scopes
}

pub fn find(key: &str) -> Option<Scope> {
    all(&laravel::config()).into_iter().find(|scope| scope.key == key)
}

/// A scope as the token form shows it.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ApiScope")]
#[serde(rename_all = "camelCase")]
pub struct Offered {
    pub key: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub writes: bool,
}

/// The scopes `user` may put on a new token on this site: those whose permission they hold, and of
/// the write scopes only those whose resource staff allow writing to, when their role may make
/// write tokens (Admin → Settings → API).
pub async fn offered_to(user: &User, settings: &ApiSettings) -> laravel::Result<Vec<Offered>> {
    let may_write = settings.writing && settings.write_roles.contains(&user.role_here().await?);
    let mut offered = Vec::new();
    for scope in all(&laravel::config()) {
        if scope.writes() && !(may_write && settings.resources.iter().any(|allowed| allowed == scope.resource())) {
            continue;
        }
        if let Some(permission) = scope.permission
            && !user.can_do(permission).await?
        {
            continue;
        }
        offered.push(Offered {
            key: scope.key,
            title: scope.title,
            description: scope.description,
            writes: scope.writes(),
        });
    }
    Ok(offered)
}

/// Every scope, as the settings screen offers them to apps: all of them, since what an app gets
/// is narrowed again by what each person may grant.
pub fn listed(config: &Config) -> Vec<Offered> {
    all(config)
        .into_iter()
        .map(|scope| Offered {
            key: scope.key,
            title: scope.title,
            description: scope.description,
            writes: scope.writes(),
        })
        .collect()
}

/// The resources that have write scopes, for the settings screen's list of what may be written.
pub fn writable_resources(config: &Config) -> Vec<&'static str> {
    let mut resources: Vec<&'static str> = Vec::new();
    for scope in all(config) {
        if scope.writes() && !resources.contains(&scope.resource()) {
            resources.push(scope.resource());
        }
    }
    resources
}
