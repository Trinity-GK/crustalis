//! Answers to "Was this helpful?" and votes in polls.

use laravel::model::model;
use laravel::time::Timestamp;
use serde::Serialize;
use ts_rs::TS;

#[model(table = "feedback_answers", hooks)]
#[derive(TS)]
#[ts(export, rename = "FeedbackAnswer")]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub id: u64,
    #[default]
    #[ts(skip)]
    pub site_id: u64,
    pub page_id: u64,
    pub helpful: bool,
    pub comment: Option<String>,
    pub locale: String,
    #[serde(skip)]
    #[ts(skip)]
    pub voter: String,
    #[serde(skip)]
    #[ts(skip)]
    pub user_id: Option<u64>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[serde(skip)]
    #[ts(skip)]
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(Answer);

#[model(table = "feedback_votes", hooks)]
pub struct Vote {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub page_id: u64,
    pub poll: String,
    pub choices: String,
    pub voter: String,
    pub user_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(Vote);

impl Vote {
    pub fn chosen(&self) -> Vec<usize> {
        serde_json::from_str(&self.choices).unwrap_or_default()
    }
}

/// How many people chose each choice of a poll, and how many voted.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "PollResults")]
pub struct Results {
    pub counts: Vec<u64>,
    pub voters: u64,
}

impl Results {
    pub fn of(votes: &[Vote], choices: usize) -> Self {
        let mut counts = vec![0; choices];
        for vote in votes {
            for choice in vote.chosen() {
                if let Some(count) = counts.get_mut(choice) {
                    *count += 1;
                }
            }
        }
        Self {
            counts,
            voters: votes.len() as u64,
        }
    }
}
