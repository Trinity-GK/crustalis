//! Text messages for any module, such as a booking reminder: [`send`] hands the message to the
//! module that sends texts (the sms module), which keeps the site's monthly limit and picks the
//! provider. Without such a module nothing is sent, so callers never depend on it.
//!
//! ```ignore
//! texts::send(Text::new("+31612345678", "See you tomorrow at 10:00.", "bookings.reminder")).await?;
//! ```

/// One text message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    /// A number in international form, such as `+31612345678`.
    pub to: String,
    pub body: String,
    /// What it's for, `module.reason`, kept with the count of messages sent.
    pub purpose: &'static str,
    /// The account it's for, when there is one.
    pub user_id: Option<u64>,
}

impl Text {
    pub fn new(to: impl Into<String>, body: impl Into<String>, purpose: &'static str) -> Self {
        Self {
            to: to.into(),
            body: body.into(),
            purpose,
            user_id: None,
        }
    }

    pub fn for_user(mut self, id: u64) -> Self {
        self.user_id = Some(id);
        self
    }
}

/// What became of a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// On its way.
    Queued,
    /// The site has sent its texts for the month.
    LimitReached,
    /// No module sends texts, or the one that does is switched off.
    Unavailable,
}

fn text_hooks() -> Vec<(&'static str, &'static dyn crate::modules::TextHooks)> {
    crate::modules::hooks(&crate::modules::enabled(&laravel::config()))
}

/// Sends `text` through the module that sends texts.
pub async fn send(text: Text) -> laravel::Result<Outcome> {
    for (_, hooks) in text_hooks() {
        if let Some(outcome) = hooks.send_text(&text).await? {
            return Ok(outcome);
        }
    }
    Ok(Outcome::Unavailable)
}

/// Whether texts can be sent at all, so forms can offer a phone number only then.
pub fn available() -> bool {
    text_hooks().iter().any(|(_, hooks)| hooks.sends_texts())
}

/// A phone number as typed, in international form (`+` and 8 to 15 digits, spaces, dashes, dots
/// and brackets dropped), or `None` when it isn't one.
pub fn normalize(number: &str) -> Option<String> {
    let kept: String = number
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '.' | '(' | ')'))
        .collect();
    let digits = kept.strip_prefix('+')?;
    let fits =
        (8..=15).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit()) && !digits.starts_with('0');
    fits.then(|| format!("+{digits}"))
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn numbers_are_international() {
        assert_eq!(normalize("+31 (6) 1234-5678").as_deref(), Some("+31612345678"));
        assert_eq!(normalize("+1.555.555.0123").as_deref(), Some("+15555550123"));
        assert_eq!(normalize("0612345678"), None);
        assert_eq!(normalize("+0612345678"), None);
        assert_eq!(normalize("+31 6 abc"), None);
        assert_eq!(normalize("+1234"), None);
    }
}
