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
