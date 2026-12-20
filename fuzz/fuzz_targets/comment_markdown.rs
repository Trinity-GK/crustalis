//! A visitor's comment: only the comment subset of HTML comes out, with no way to run script.
#![no_main]

use cms_fuzz::{COMMENT, assert_safe};
use cms_module_comments::markdown;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|source: &str| {
    assert_safe(&markdown::render(source), &COMMENT);
});
