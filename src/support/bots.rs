//! Requests from scripts, crawlers and monitors rather than people: page-view counting and the
//! 404 log leave them out.

/// Whether a `User-Agent` is a bot, a script or a headless browser. Anything that doesn't claim to
/// be a browser (`Mozilla/…`) counts as one.
pub fn is_bot(agent: &str) -> bool {
    const MARKERS: [&str; 24] = [
        "bot",
        "crawl",
        "spider",
        "slurp",
        "curl/",
        "wget",
        "python",
        "java/",
        "go-http",
        "okhttp",
        "axios",
        "node-fetch",
        "undici",
        "libwww",
        "httpclient",
        "headless",
        "lighthouse",
        "pagespeed",
        "preview",
        "facebookexternalhit",
        "monitor",
        "uptime",
        "scan",
        "phantomjs",
    ];

    let agent = agent.trim().to_ascii_lowercase();

    agent.is_empty() || !agent.starts_with("mozilla/") || MARKERS.iter().any(|marker| agent.contains(marker))
}

#[cfg(test)]
mod tests {
    use super::is_bot;

    #[test]
    fn spots_bots_and_scripts() {
        assert!(is_bot(""));
        assert!(is_bot(
            "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)"
        ));
        assert!(is_bot("curl/8.4.0"));
        assert!(is_bot("Mozilla/5.0 (X11; Linux x86_64) HeadlessChrome/120.0"));
        assert!(!is_bot(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36"
        ));
    }
}
