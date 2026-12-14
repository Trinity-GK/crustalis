use laravel::model::model;
use laravel::time::Timestamp;
use ts_rs::TS;

pub const KIND_PERSONAL: &str = "personal";
pub const KIND_INTEGRATION: &str = "integration";

/// Whether `entry`, an address or a CIDR range, covers `ip`. An IPv4 address that reached us
/// as IPv6 (`::ffff:203.0.113.7`) counts as itself.
pub fn matches_ip(entry: &str, ip: std::net::IpAddr) -> bool {
    let ip = match ip {
        std::net::IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, std::net::IpAddr::V4),
        v4 => v4,
    };
    if let Ok(range) = entry.parse::<ipnet::IpNet>() {
        return range.contains(&ip);
    }
    entry.parse::<std::net::IpAddr>().is_ok_and(|single| single == ip)
}

/// Whether `entry` is an address or a CIDR range.
pub fn is_ip_entry(entry: &str) -> bool {
    entry.parse::<ipnet::IpNet>().is_ok() || entry.parse::<std::net::IpAddr>().is_ok()
}

/// An API token: a person's own, or an integration's (its service account's, made by staff). Only a
/// SHA-256 hash of the token is stored; the plain text is shown once, at creation.
#[model]
#[derive(TS)]
#[ts(export)]
pub struct PersonalAccessToken {
    pub id: u64,
    pub user_id: u64,
    /// The site the token was made on, and the only one it works on. `None` for tokens made before
    /// 2.1, which work on every site.
    pub site_id: Option<u64>,
    pub name: String,
    #[serde(skip)]
    pub token_hash: String,
    /// The first characters of the token, so users can tell their tokens apart.
    pub prefix: String,
    /// A JSON array of abilities, like `["pages:read"]`.
    pub abilities: String,
    /// `personal`, or `integration` for a service account's token.
    #[default]
    pub kind: String,
    /// A JSON array of addresses and ranges (`203.0.113.7`, `10.0.0.0/8`) it works from; `None`
    /// for anywhere.
    pub allowed_ips: Option<String>,
    #[ts(type = "string | null")]
    pub last_used_at: Option<Timestamp>,
    #[ts(type = "string | null")]
    pub expires_at: Option<Timestamp>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

impl PersonalAccessToken {
    pub fn can(&self, ability: &str) -> bool {
        crate::guard::grants(&self.scopes(), ability)
    }

    pub fn scopes(&self) -> Vec<String> {
        serde_json::from_str(&self.abilities).unwrap_or_default()
    }

    /// Whether the token may be used on `site`.
    pub fn serves_site(&self, site: u64) -> bool {
        self.site_id.is_none_or(|own| own == site)
    }

    /// Revokes every token a user has. A new password means anything issued under the old one
    /// may be in the wrong hands, so tokens go with the old sessions.
    pub async fn revoke_all(user_id: u64) -> laravel::Result<u64> {
        Self::query().filter(Self::user_id.eq(user_id)).delete().await
    }

    pub fn is_integration(&self) -> bool {
        self.kind == KIND_INTEGRATION
    }

    /// The addresses and ranges it works from; empty for anywhere.
    pub fn allowed(&self) -> Vec<String> {
        self.allowed_ips
            .as_deref()
            .and_then(|json| serde_json::from_str(json).ok())
            .unwrap_or_default()
    }

    /// Whether a request from `ip` may use it.
    pub fn allows_ip(&self, ip: std::net::IpAddr) -> bool {
        let allowed = self.allowed();
        allowed.is_empty() || allowed.iter().any(|entry| matches_ip(entry, ip))
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at
            .is_some_and(|expires| expires <= laravel::now().timestamp())
    }
}
