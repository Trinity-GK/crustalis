//! Helpers for building queries from what people type.

/// Escapes `%`, `_` and `\` so user search text matches literally in a `LIKE`.
pub fn escape_like(text: &str) -> String {
    text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}
