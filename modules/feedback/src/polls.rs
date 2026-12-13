//! The `poll` block. Its HTML is the question and the choices, which works without JavaScript and
//! keeps the page cacheable; on the site, the module's page section turns each one into a form with
//! live results (resources/js/site/PageSection.vue).
//!
//! ````markdown
//! ```poll
//! question: Which day suits you best?
//! choices: Monday | Wednesday | Friday
//! multiple: yes
//! results: staff
//! key: meeting-day
//! ```
//! ````
//!
//! `multiple: yes` lets people tick several; `results: staff` shows the results only to staff, not
//! to voters. `key` names the poll for its votes; without one it's its place on the page (`poll-1`
//! for the first), which a translation shares as long as it keeps the polls in the same order.

use serde::Serialize;
use ts_rs::TS;

use cms_kernel::modules::escape;
use cms_module_pages::hooks::{Block, BlockInput, BlockType, Fields};

pub const MAX_CHOICES: usize = 10;

pub const BLOCKS: &[Block] = &[Block {
    kind: "poll",
    render,
    classes: &[
        ("div", &["feedback-poll"]),
        ("p", &["feedback-poll-question"]),
        ("ul", &["feedback-poll-choices"]),
    ],
}];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Poll {
    pub key: String,
    pub question: String,
    pub choices: Vec<String>,
    pub multiple: bool,
    /// Whether voters see the results once they've voted; staff always do.
    pub public_results: bool,
}

impl Poll {
    fn parse(source: &str, place: usize) -> Option<Self> {
        let fields = Fields::parse(source);
        let question = fields.get("question")?.chars().take(200).collect::<String>();
        let choices: Vec<String> = fields
            .get("choices")?
            .split('|')
            .map(|choice| choice.trim().chars().take(100).collect::<String>())
            .filter(|choice| !choice.is_empty())
            .take(MAX_CHOICES)
            .collect();
        if choices.len() < 2 {
            return None;
        }
        let key = fields
            .get("key")
            .map(|key| {
                key.to_ascii_lowercase()
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
                    .take(60)
                    .collect::<String>()
            })
            .filter(|key| !key.is_empty())
            .unwrap_or_else(|| format!("poll-{place}"));
        Some(Self {
            key,
            question,
            choices,
            multiple: fields.get("multiple").is_some_and(yes),
            public_results: fields
                .get("results")
                .is_none_or(|results| !results.eq_ignore_ascii_case("staff")),
        })
    }
}

fn yes(value: &str) -> bool {
    matches!(value.trim().to_ascii_lowercase().as_str(), "yes" | "true" | "1" | "on")
}

fn render(source: &str) -> String {
    // The place isn't known here; the page section matches blocks to polls by their order.
    let Some(poll) = Poll::parse(source, 0) else {
        return String::new();
    };
    let choices: String = poll
        .choices
        .iter()
        .map(|choice| format!("<li>{}</li>", escape(choice)))
        .collect();
    format!(
        r#"<div class="not-prose cms-block feedback-poll"><p class="feedback-poll-question">{}</p><ul class="feedback-poll-choices">{choices}</ul></div>"#,
        escape(&poll.question)
    )
}

/// The polls in a page's Markdown, in order.
pub fn in_body(body: &str) -> Vec<Poll> {
    let mut polls = Vec::new();
    let mut source: Option<String> = None;
    for line in body.lines() {
        let trimmed = line.trim();
        match &mut source {
            None if trimmed == "```poll" => source = Some(String::new()),
            Some(lines) if trimmed.starts_with("```") => {
                if let Some(poll) = Poll::parse(lines, polls.len() + 1) {
                    polls.push(poll);
                }
                source = None;
            }
            Some(lines) => {
                lines.push_str(line);
                lines.push('\n');
            }
            None => {}
        }
    }
    polls
}

pub fn block_types() -> Vec<BlockType> {
    vec![
        BlockType::new("poll", "Poll")
            .icon("i-lucide-vote")
            .field("question", "Question", BlockInput::Text)
            .field("choices", "Choices", BlockInput::Text)
            .help("Two to ten, separated by |, such as Monday | Wednesday | Friday.")
            .field("multiple", "Several answers", BlockInput::Text)
            .help("yes lets people tick more than one.")
            .field("results", "Results", BlockInput::Text)
            .help("staff keeps the results from voters; otherwise they see them once they've voted."),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polls_are_read_from_the_body_in_order() {
        let body = "Intro\n\n```poll\nquestion: Tea or coffee?\nchoices: Tea | Coffee\n```\n\n```poll\nquestion: Which days?\nchoices: Mon | Wed | Fri\nmultiple: yes\nresults: staff\nkey: Meeting Days!\n```\n\n```poll\nquestion: Only one choice\nchoices: Alone\n```\n";
        let polls = in_body(body);
        assert_eq!(polls.len(), 2, "a poll needs two choices");
        assert_eq!(polls[0].key, "poll-1");
        assert_eq!(polls[0].choices, ["Tea", "Coffee"]);
        assert!(!polls[0].multiple && polls[0].public_results);
        assert_eq!(polls[1].key, "meetingdays");
        assert!(polls[1].multiple && !polls[1].public_results);
    }

    #[test]
    fn the_block_lists_the_choices() {
        let html = render("question: Tea <or> coffee?\nchoices: Tea | Coffee");
        assert!(
            html.contains("<p class=\"feedback-poll-question\">Tea &lt;or&gt; coffee?</p>"),
            "{html}"
        );
        assert!(html.contains("<li>Tea</li><li>Coffee</li>"), "{html}");
        assert_eq!(render("question: Nothing to choose"), "");
    }
}
