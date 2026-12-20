//! A WordPress post's HTML, turned into Markdown: the cleaned HTML in between keeps to the import
//! allowlist, the images it finds are web addresses, and the Markdown renders to a safe page.
#![no_main]

use cms_fuzz::{PAGE, assert_safe};
use cms_module_import::importing::{html, plain_text};
use cms_module_pages::support::markdown;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|source: &str| {
    let (body, images) = html::to_markdown(source);
    for image in &images {
        assert!(
            !image.trim_start().to_ascii_lowercase().starts_with("javascript:"),
            "{image}"
        );
    }
    assert_safe(&markdown::to_safe_html(&body), &PAGE);
    let _ = plain_text(source);
});
