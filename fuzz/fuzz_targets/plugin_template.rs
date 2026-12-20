//! A block template from a plugin, filled in with what authors and settings give it: a template is
//! accepted or refused, never a crash, and the values it fills in can't add markup. The template's
//! own text may hold anything (the page sanitizer cleans it), so the check follows the value: it
//! starts with a character a template can't contain and must always come out escaped.
#![no_main]

use cms_module_plugins::template::{self, Values};
use libfuzzer_sys::fuzz_target;

const START: char = '\u{e000}';
const VALUE: &str = "\u{e000}<x\"'&{{y}}";
const ESCAPED: &str = "\u{e000}&lt;x&quot;&#39;&amp;&#123;&#123;y}}";

struct Hostile;

impl Values for Hostile {
    fn get(&self, _name: &str) -> Option<String> {
        Some(VALUE.to_owned())
    }
}

fuzz_target!(|source: &str| {
    if source.contains(START) || template::check(source).is_err() {
        return;
    }
    let html = template::render(source, &Hostile);
    for (at, _) in html.match_indices(START) {
        assert!(html[at..].starts_with(ESCAPED), "a value came out unescaped: {html}");
    }
});
