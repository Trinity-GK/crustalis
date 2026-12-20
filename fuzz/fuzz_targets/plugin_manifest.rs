//! A plugin's `plugin.json` and block templates, checked as an upload checks them but past the zip
//! layer, so the fuzzer spends its time in the manifest rules. The input is the manifest, then
//! each template as `\0kind\0template`.
#![no_main]

use std::collections::BTreeMap;

use cms_module_plugins::package::{self, Manifest};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return;
    };
    let mut parts = text.split('\0');
    let Ok(manifest) = serde_json::from_str::<Manifest>(parts.next().unwrap_or_default()) else {
        return;
    };
    let mut files = BTreeMap::new();
    while let (Some(kind), Some(template)) = (parts.next(), parts.next()) {
        files.insert(format!("blocks/{kind}.html"), template.to_owned());
    }
    let _ = package::check(&manifest, &files, manifest.code.is_some());
});
