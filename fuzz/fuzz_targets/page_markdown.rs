//! A page body (authors may paste HTML into it) and HTML a plugin gives a page section: both come
//! out with only the page allowlist's tags, attributes and addresses, and cleaning twice changes
//! nothing.
#![no_main]

use cms_fuzz::{PAGE, assert_safe};
use cms_module_pages::support::markdown;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|source: &str| {
    let html = markdown::to_safe_html(source);
    assert_safe(&html, &PAGE);
    assert_eq!(markdown::clean(&html), html, "cleaning the cleaned body changed it");

    let section = markdown::clean(source);
    assert_safe(&section, &PAGE);
});
