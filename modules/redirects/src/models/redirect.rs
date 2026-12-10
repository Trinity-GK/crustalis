use laravel::db::col;
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use ts_rs::TS;

use cms_kernel::config::cms::AppRole;

/// A redirect staff added: requests for `from_path` that nothing else answers go to `to` (a path on
/// this site, or any http(s) URL). See `not_found` for when it applies.
#[model(table = "redirects", hooks)]
#[derive(TS)]
#[ts(export)]
pub struct SiteRedirect {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub from_path: String,
    pub to: String,
    /// 301 (permanent) or 302 (temporary).
    pub status: i64,
    pub note: Option<String>,
    pub hits: i64,
    #[ts(type = "string | null")]
    pub last_hit_at: Option<Timestamp>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

/// A public path that answered 404, with how often and when it was last asked for.
#[model(hooks)]
#[derive(TS)]
#[ts(export)]
pub struct NotFoundPath {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub path: String,
    pub hits: i64,
    /// First seen.
    #[ts(type = "string")]
    pub created_at: Timestamp,
    /// Last seen.
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(SiteRedirect);
cms_kernel::site_owned!(NotFoundPath);

/// 404s not seen for this long are pruned by `cms:prune`.
pub const NOT_FOUND_RETENTION_DAYS: i64 = 30;

/// Distinct 404 paths kept at most: anyone can ask for any path, so new ones past this are dropped
/// (known ones still count) rather than letting the table grow without bound.
pub const NOT_FOUND_MAX_PATHS: u64 = 5000;

/// Paths a redirect may never take over: the admin, sign-in and account screens, and the
/// machinery the site and its services rely on.
const SYSTEM_PREFIXES: [&str; 26] = [
    "/admin",
    "/login",
    "/logout",
    "/register",
    "/forgot-password",
    "/reset-password",
    "/verify-email",
    "/confirm-password",
    "/two-factor",
    "/magic-link",
    "/passkeys",
    "/auth",
    "/settings",
    "/dashboard",
    "/impersonate",
    "/api",
    "/up",
    "/health",
    "/csp-reports",
    "/consent",
    "/preview",
    "/build",
    "/storage",
    "/img",
    "/broadcasting",
    "/sw.js",
];

impl SiteRedirect {
    pub async fn for_path(path: &str) -> laravel::Result<Option<Self>> {
        Self::on_site().filter(Self::from_path.eq(path)).first().await
    }

    /// Counts one use.
    pub async fn hit(&self) -> laravel::Result<()> {
        laravel::db::table("redirects")
            .filter(col("id").eq(self.id))
            .update(laravel::db::values! { hits: col("hits") + 1, last_hit_at: laravel::now().timestamp() })
            .await?;

        Ok(())
    }

    /// Whether `to` is a path on this site rather than another site's URL.
    pub fn is_local(to: &str) -> bool {
        to.starts_with('/') && !to.starts_with("//") && !to.starts_with("/\\")
    }
}

/// A request path as redirects store it: no query or fragment, no trailing slash, at most 255
/// characters. `None` for what isn't a path.
pub fn normalize_path(raw: &str) -> Option<String> {
    let path = raw.trim().split(['?', '#']).next()?;
    if !path.starts_with('/') || path.starts_with("//") || path.contains('\\') || path.chars().any(char::is_whitespace)
    {
        return None;
    }
    let path = match path.len() > 1 {
        true => path.trim_end_matches('/'),
        false => path,
    };

    (path.chars().count() <= 255).then(|| path.to_owned())
}

/// Whether a redirect from `path` would shadow the admin or the site's machinery.
pub fn is_system_path(path: &str) -> bool {
    AppRole::All.is_admin_path(path)
        || SYSTEM_PREFIXES.iter().any(|prefix| {
            path == *prefix || path.starts_with(&format!("{prefix}/")) || path.starts_with(&format!("{prefix}?"))
        })
}

impl NotFoundPath {
    /// Counts one more 404 for `path`.
    pub async fn record(path: &str) -> laravel::Result<()> {
        let updated = laravel::db::table("not_found_paths")
            .filter(col("site_id").eq(cms_kernel::support::sites::current_id()))
            .filter(col("path").eq(path))
            .update(laravel::db::values! { hits: col("hits") + 1, updated_at: laravel::now().timestamp() })
            .await?;

        if updated == 0 && Self::on_site().count().await? < NOT_FOUND_MAX_PATHS {
            // Two requests at once may both get here; the unique index keeps one row.
            let _ = create!(NotFoundPath { path: path, hits: 1i64 }).await;
        }

        Ok(())
    }

    /// Deletes paths not seen for [`NOT_FOUND_RETENTION_DAYS`].
    pub async fn prune() -> laravel::Result<u64> {
        let cutoff = laravel::now().minus(NOT_FOUND_RETENTION_DAYS.days()).timestamp();

        Self::query().filter(Self::updated_at.lt(cutoff)).delete().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_normalized() {
        assert_eq!(normalize_path("/old/page/?utm=1#x").as_deref(), Some("/old/page"));
        assert_eq!(normalize_path("/").as_deref(), Some("/"));
        for bad in ["old", "//evil.example", "/a b", "/a\\b", "https://x.example/"] {
            assert_eq!(normalize_path(bad), None, "{bad}");
        }
    }

    #[test]
    fn system_paths_are_protected() {
        for path in [
            "/admin",
            "/admin/pages",
            "/login",
            "/settings/profile",
            "/up",
            "/api/pages",
            "/storage/x.png",
        ] {
            assert!(is_system_path(path), "{path}");
        }
        for path in ["/old-page", "/administrator-guide", "/updates", "/pages/about"] {
            assert!(!is_system_path(path), "{path}");
        }
    }
}
