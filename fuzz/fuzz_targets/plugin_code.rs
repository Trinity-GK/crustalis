//! A plugin's `plugin.wasm`, which installing compiles against the plugin interface: any bytes
//! are refused or compiled, never a crash. A core module is wrapped into a component first, as
//! `plugins:pack` does, so mutations of a real plugin reach the interface checks.
#![no_main]

use cms_module_plugins::{package, runtime};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    let bytes = package::componentize(bytes.to_vec()).unwrap_or_else(|_| bytes.to_vec());
    let _ = runtime::compile(&bytes);
});
