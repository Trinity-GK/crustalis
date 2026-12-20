//! A WordPress export an admin uploads: any bytes are refused or read, never a crash, and every
//! post it holds becomes a safe page body.
#![no_main]

use cms_fuzz::{PAGE, assert_safe};
use cms_module_import::importing::{Body, html, wxr};
use cms_module_pages::support::markdown;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    let Ok(plan) = wxr::parse(bytes) else {
        return;
    };
    for item in plan.items {
        if let Body::Html(source) = item.body {
            let (body, _) = html::to_markdown(&source);
            assert_safe(&markdown::to_safe_html(&body), &PAGE);
        }
    }
});
