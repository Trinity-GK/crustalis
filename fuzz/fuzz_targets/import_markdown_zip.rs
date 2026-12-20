//! A zip of Markdown files an admin uploads: any bytes are refused or read, never a crash.
#![no_main]

use cms_module_import::importing::markdown_files;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    let _ = markdown_files::from_zip(bytes);
});
