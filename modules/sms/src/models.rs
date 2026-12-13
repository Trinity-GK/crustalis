//! A staff member's phone number, and the texts each site sent.

use laravel::model::model;
use laravel::time::Timestamp;
use ts_rs::TS;

/// Sent to the provider.
pub const SENT: &str = "sent";
/// Held back: the site had used its texts for the month.
pub const HELD: &str = "held";

#[model(table = "sms_phones")]
pub struct Phone {
    pub id: u64,
    pub user_id: u64,
    pub number: String,
    pub verified_at: Option<Timestamp>,
    pub code: Option<String>,
    pub code_sent_at: Option<Timestamp>,
    #[default]
    pub tries: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Phone {
    /// The number with all but its last three digits hidden, as pages show it.
    pub fn masked(&self) -> String {
        masked(&self.number)
    }
}

/// `+31612345678` as `••• ••• 678`. Country codes are one to three digits, so none is shown.
pub fn masked(number: &str) -> String {
    let digits: Vec<char> = number.chars().filter(char::is_ascii_digit).collect();
    let ending: String = digits.iter().skip(digits.len().saturating_sub(3)).collect();
    format!("••• ••• {ending}")
}

#[model(table = "sms_messages", hooks)]
#[derive(TS)]
#[ts(export, rename = "SmsMessage")]
pub struct TextMessage {
    pub id: u64,
    #[default]
    #[ts(skip)]
    pub site_id: u64,
    #[ts(skip)]
    pub user_id: Option<u64>,
    pub purpose: String,
    /// The number's last three digits.
    pub ending: String,
    /// `sent` or `held`.
    pub status: String,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(skip)]
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(TextMessage);

#[cfg(test)]
mod tests {
    #[test]
    fn numbers_are_masked() {
        assert_eq!(super::masked("+31612345678"), "••• ••• 678");
        assert_eq!(super::masked("+15555550123"), "••• ••• 123");
    }
}
