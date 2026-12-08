use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Cms {
    /// Which half of the app this process serves: `site` (public site and customer accounts), `admin`
    /// (the admin panel), or `all` (every route, for tests). Each runs as its own container.
    #[env("APP_ROLE", default = "site")]
    pub app_role: String,

    /// The public site's base URL, for links from the admin panel (like "View page").
    #[env("SITE_URL")]
    pub site_url: Option<String>,

    /// The admin panel's base URL, for the "Admin" link staff see on the public site.
    #[env("ADMIN_URL")]
    pub admin_url: Option<String>,

    /// Whether visitors may create their own accounts. Admins can always create users.
    #[env("REGISTRATION_ENABLED", default = true)]
    pub registration_enabled: bool,

    /// Whether people must confirm their email address (by a link sent to it) before they use their
    /// account: the dashboard, API tokens and the admin panel. Changing the address asks again.
    #[env("REQUIRE_EMAIL_VERIFICATION", default = true)]
    pub require_email_verification: bool,

    /// Whether people may ask for a one-time sign-in link by email instead of typing their password.
    #[env("MAGIC_LINKS_ENABLED", default = true)]
    pub magic_links_enabled: bool,

    /// The providers people may sign in with, comma separated: `google`, `github`, `microsoft`.
    /// Each also needs its `{PROVIDER}_CLIENT_ID` and `{PROVIDER}_CLIENT_SECRET`.
    #[env("SOCIAL_PROVIDERS", separator = ",")]
    pub social_providers: Vec<String>,

    /// How long support staff may view the site as a customer before the session ends by itself.
    #[env("IMPERSONATION_MINUTES", default = 60)]
    pub impersonation_minutes: i64,

    /// Whether new passwords are checked against Have I Been Pwned's list of breached passwords
    /// (only the first five characters of the password's SHA-1 hash are sent).
    #[env("PASSWORD_BREACH_CHECK", default = true)]
    pub password_breach_check: bool,

    /// Cloudflare Turnstile keys. With both set, sign-up and the contact form also ask for a
    /// Turnstile check on top of the built-in honeypot.
    #[env("TURNSTILE_SITE_KEY")]
    pub turnstile_site_key: Option<String>,
    #[env("TURNSTILE_SECRET_KEY")]
    pub turnstile_secret_key: Option<String>,

    /// Whether editors and admins must confirm 2FA before they can open the admin panel.
    #[env("REQUIRE_STAFF_2FA", default = true)]
    pub require_staff_two_factor: bool,

    /// The load balancers or reverse proxies in front of the app (IPs or CIDR ranges, comma
    /// separated, or `*`). Only their `X-Forwarded-*` headers are believed, so client IPs in the
    /// audit log and per-IP rate limits are the visitor's, not the proxy's.
    #[env("TRUSTED_PROXIES", separator = ",")]
    pub trusted_proxies: Vec<String>,

    /// Where the public site's server-side rendering (SSR) server listens, when it runs apart from
    /// the app (its own container). Unset, the app uses `node bootstrap/ssr/app.js` on this machine.
    #[env("SSR_URL")]
    pub ssr_url: Option<String>,

    /// The disk new uploads go to: `public` (local, served at `/storage`) or an object store such as
    /// `s3` (S3, R2, MinIO, Spaces…), which every instance can read.
    #[env("MEDIA_DISK", default = "public")]
    pub media_disk: String,

    /// The public address of media on an object store or behind a CDN, such as
    /// `https://cdn.example.com`. Files are served from `{MEDIA_URL}/media/…`.
    #[env("MEDIA_URL")]
    pub media_url: Option<String>,

    /// A CDN address for the built frontend (`public/build`), such as `https://assets.example.com`.
    /// Unset, assets come from the app itself, which a CDN in front of the whole site can cache too.
    #[env("ASSET_URL")]
    pub asset_url: Option<String>,

    /// Whether the example pages are served: `/examples` on the site and `/admin/examples` for
    /// staff, one working demo per feature. Off unless set, so production has no such routes.
    #[env("EXAMPLES_ENABLED", default = false)]
    pub examples_enabled: bool,
}

impl Cms {
    /// Where media on `disk` is served from: `/storage` for the local public disk (relative, so it
    /// works on both services), otherwise `MEDIA_URL`.
    pub fn media_base(&self, disk: &str) -> String {
        match (disk, &self.media_url) {
            ("public", _) | (_, None) => "/storage".to_owned(),
            (_, Some(url)) => url.trim_end_matches('/').to_owned(),
        }
    }

    /// The origin media is served from when it isn't this site, for the content security policy.
    pub fn media_origin(&self) -> Option<String> {
        origin(self.media_url.as_deref()?)
    }

    /// The origin built assets are served from when it isn't this site.
    pub fn asset_origin(&self) -> Option<String> {
        origin(self.asset_url.as_deref()?)
    }

    /// `ASSET_URL` without a trailing slash, or empty when assets come from the app.
    pub fn asset_base(&self) -> String {
        self.asset_url
            .as_deref()
            .map(|url| url.trim().trim_end_matches('/').to_owned())
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppRole {
    Site,
    Admin,
    All,
}

impl AppRole {
    pub fn current() -> Self {
        laravel::config().section::<Cms>().role()
    }

    pub fn serves_site(self) -> bool {
        matches!(self, Self::Site | Self::All)
    }

    pub fn serves_admin(self) -> bool {
        matches!(self, Self::Admin | Self::All)
    }

    /// Whether a page at `path` belongs to the admin frontend bundle.
    pub fn is_admin_path(self, path: &str) -> bool {
        match self {
            Self::Admin => true,
            Self::Site => false,
            Self::All => path == "/admin" || path.starts_with("/admin/") || path.starts_with("/admin?"),
        }
    }
}

impl Cms {
    pub fn role(&self) -> AppRole {
        match self.app_role.trim().to_ascii_lowercase().as_str() {
            "admin" => AppRole::Admin,
            "all" => AppRole::All,
            _ => AppRole::Site,
        }
    }
}

/// `https://cdn.example.com` from `https://cdn.example.com/some/path`.
fn origin(url: &str) -> Option<String> {
    let url = url.trim();
    let (scheme, rest) = url
        .strip_prefix("https://")
        .map(|rest| ("https://", rest))
        .or_else(|| url.strip_prefix("http://").map(|rest| ("http://", rest)))?;
    let host = rest.split('/').next().filter(|host| !host.is_empty())?;

    Some(format!("{scheme}{host}"))
}
