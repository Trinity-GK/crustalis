//! Keeping outgoing requests off the private network the app runs in (SSRF), for everything that
//! fetches an address someone typed: webhooks, the importer's downloads, the link checker and
//! third-party scripts. Only `https://` addresses are accepted, names are resolved by a resolver that
//! drops private, loopback and other internal addresses, and IP literals are checked the same way.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use laravel::http::client::reqwest;
use laravel::validation::{Field, RuleError, ValidationRule};

/// The validation rule for a webhook's address: `#[validate(PublicHttpsUrl)]`.
pub struct PublicHttpsUrl;

impl ValidationRule for PublicHttpsUrl {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()).map(check_url) {
            Some(Err(reason)) => Err(field.reject(reason)),
            _ => Ok(()),
        }
    }
}

/// Why `url` may not receive webhooks, if it may not: it must be `https://` and not point at this
/// machine or a private network by name or by address.
pub fn check_url(url: &str) -> Result<(), &'static str> {
    let url = url::Url::parse(url.trim()).map_err(|_| "Enter a full https:// address.")?;
    if url.scheme() != "https" {
        return Err("Only https:// addresses are allowed.");
    }
    check_host(&url)
}

/// Whether `url` names a host on the public internet, by name or by address, without credentials.
pub fn check_host(url: &url::Url) -> Result<(), &'static str> {
    if !url.username().is_empty() || url.password().is_some() {
        return Err("Leave the username and password out of the address.");
    }

    match url.host() {
        Some(url::Host::Domain(domain)) => {
            let domain = domain.trim_end_matches('.').to_ascii_lowercase();
            if domain == "localhost"
                || domain.ends_with(".localhost")
                || domain.ends_with(".internal")
                || !domain.contains('.')
            {
                return Err("This address points at this server or a private network.");
            }
            Ok(())
        }
        Some(url::Host::Ipv4(ip)) if is_public(IpAddr::V4(ip)) => Ok(()),
        Some(url::Host::Ipv6(ip)) if is_public(IpAddr::V6(ip)) => Ok(()),
        Some(_) => Err("This address points at this server or a private network."),
        None => Err("Enter a full https:// address."),
    }
}

/// Whether `ip` is an ordinary internet address: not loopback, private, link-local (cloud metadata
/// lives there), shared, reserved, multicast or documentation space.
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => {
            if let Some(v4) = ip.to_ipv4_mapped() {
                return is_public_v4(v4);
            }
            let segments = ip.segments();
            let first = segments[0];
            !(ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || (first & 0xfe00) == 0xfc00 // unique local
                || (first & 0xffc0) == 0xfe80 // link-local
                || (first & 0xffc0) == 0xfec0 // site-local (deprecated, still routed by some)
                || (first == 0x2001 && segments[1] == 0x0db8) // documentation
                || (first == 0x2001 && segments[1] == 0x0000) // Teredo: tunnels to any IPv4
                || first == 0x2002 // 6to4: tunnels to any IPv4
                || (first == 0x0064 && segments[1] == 0xff9b) // NAT64 of any IPv4
                || segments[..6] == [0; 6]) // IPv4-compatible (::a.b.c.d), deprecated
        }
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        || a == 0
        || (a == 100 && (64..128).contains(&b)) // shared address space (CGNAT)
        || (a == 198 && (b == 18 || b == 19)) // benchmarking
        || (a == 192 && b == 0 && ip.octets()[2] == 0) // IETF protocol assignments
        || a >= 240)
}

/// The public addresses of `host` at `port`, for connections made without `reqwest` (mail servers):
/// connecting to these, not the name, means a name re-pointed after the check can't reach inside.
/// Fails when the name has none.
pub async fn public_addresses(host: &str, port: u16) -> laravel::Result<Vec<SocketAddr>> {
    let addresses: Vec<SocketAddr> = tokio::net::lookup_host((host, port))
        .await?
        .filter(|address| is_public(address.ip()))
        .collect();
    if addresses.is_empty() {
        return Err(laravel::Error::msg(format!("{host} has no public address")));
    }
    Ok(addresses)
}

/// Resolves names like the system does, then keeps only public addresses, so a name pointing (or
/// re-pointed after the address was checked) at an internal service can't be reached.
pub struct PublicOnly;

impl reqwest::dns::Resolve for PublicOnly {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_owned();
        Box::pin(async move {
            let addresses: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), 0))
                .await?
                .filter(|address| is_public(address.ip()))
                .collect();

            if addresses.is_empty() {
                return Err(format!("{host} has no public address").into());
            }

            let addresses: reqwest::dns::Addrs = Box::new(addresses.into_iter());
            Ok(addresses)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hook_1_only_public_https_addresses_are_accepted() {
        assert!(check_url("https://hooks.example.com/cms").is_ok());
        assert!(check_url("https://93.184.216.34/hook").is_ok());

        for url in [
            "http://hooks.example.com/cms",
            "ftp://hooks.example.com",
            "https://localhost/hook",
            "https://app.localhost/hook",
            "https://metadata.google.internal/",
            "https://redis/",
            "https://127.0.0.1/",
            "https://10.0.0.5/",
            "https://172.16.3.4/",
            "https://192.168.1.1/",
            "https://169.254.169.254/latest/meta-data",
            "https://100.64.0.1/",
            "https://0.0.0.0/",
            "https://[::1]/",
            "https://[fd00::1]/",
            "https://[fe80::1]/",
            "https://[::ffff:127.0.0.1]/",
            "https://[64:ff9b::a00:1]/",
            "https://[2002:7f00:1::]/",
            "https://[2001:0:4136:e378::1]/",
            "https://[::7f00:1]/",
            "https://[fec0::1]/",
            "https://192.0.0.8/",
            "https://user:pass@hooks.example.com/",
            "not a url",
        ] {
            assert!(check_url(url).is_err(), "{url}");
        }
    }
}
