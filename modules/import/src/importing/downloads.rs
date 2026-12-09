//! Fetching an imported site's images without letting the import reach into the network this app
//! runs in (SSRF): only `http(s)://` addresses on public hosts, names resolved by the same
//! public-only resolver as webhooks, no redirects, a time limit and a size limit enforced while
//! the body arrives.

use futures_util::StreamExt;
use laravel::http::client::{self, reqwest};
use laravel::prelude::*;

use cms_kernel::support::public_urls::{PublicOnly, check_host};

/// The largest image downloaded, the same as an upload.
pub const MAX_BYTES: usize = 10 * 1024 * 1024;

pub async fn image(address: &str) -> Result<Vec<u8>, String> {
    let url = url::Url::parse(address).map_err(|_| format!("{address} isn't a full address"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(format!("{address}: only http and https images are downloaded"));
    }
    check_host(&url).map_err(|reason| format!("{address}: {reason}"))?;

    let response = client::get(url.as_str())
        .timeout(20.seconds())
        .configure_transport(|transport| {
            transport
                .redirect(reqwest::redirect::Policy::none())
                .dns_resolver(PublicOnly)
        })
        .stream()
        .await
        .map_err(|error| format!("{address}: {error}"))?;
    if !response.successful() {
        return Err(format!("{address} answered {}", response.status()));
    }
    let too_large = || format!("{address} is larger than {} MB", MAX_BYTES / 1024 / 1024);
    if response
        .header("content-length")
        .and_then(|length| length.parse::<usize>().ok())
        .is_some_and(|length| length > MAX_BYTES)
    {
        return Err(too_large());
    }

    let mut bytes = Vec::new();
    let mut chunks = response.chunks();
    while let Some(chunk) = chunks.next().await {
        let chunk = chunk.map_err(|error| format!("{address}: {error}"))?;
        if bytes.len() + chunk.len() > MAX_BYTES {
            return Err(too_large());
        }
        bytes.extend_from_slice(&chunk);
    }

    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn import_3_private_and_odd_addresses_are_never_fetched() {
        for address in [
            "http://127.0.0.1/a.png",
            "http://localhost/a.png",
            "http://169.254.169.254/latest/meta-data",
            "http://10.0.0.5/a.png",
            "http://[::1]/a.png",
            "file:///etc/passwd",
            "ftp://example.com/a.png",
            "http://user:pass@example.com/a.png",
        ] {
            assert!(image(address).await.is_err(), "{address} was allowed");
        }
    }
}
