//! HTML for text that came from people: mail bodies, blocks, notices.

/// Escapes text for HTML content and attribute values.
pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Text from people on one line, for an email's subject or a display name: mail refuses a header
/// with a line break or another control character, and the email would never be sent.
pub fn one_line(text: &str) -> String {
    text.split(char::is_control)
        .flat_map(str::split_whitespace)
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::escape;

    #[test]
    fn markup_and_attribute_quotes_are_escaped() {
        assert_eq!(
            escape(r#"<a href="x">&</a>"#),
            "&lt;a href=&quot;x&quot;&gt;&amp;&lt;/a&gt;"
        );
    }

    #[test]
    fn one_line_keeps_text_on_one_header_line() {
        assert_eq!(
            super::one_line("Ada\r\nBcc: x@example.test\u{7}  Lovelace "),
            "Ada Bcc: x@example.test Lovelace"
        );
    }
}
