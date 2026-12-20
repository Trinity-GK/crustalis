//! A `.cmsplugin` an admin uploads: any bytes are refused or read, never a crash, and a package
//! that's read only holds files a plugin may contain.
#![no_main]

use cms_module_plugins::package;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if let Ok(package) = package::read(bytes, &[], true) {
        assert!(package.signed_by.is_none());
        for name in package.files.keys() {
            assert!(name.starts_with("blocks/") || name.starts_with("lang/"), "{name}");
        }
    }
});
