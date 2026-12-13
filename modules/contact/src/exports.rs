//! The inbox as a download: one row per message, and for form submissions a column per question.

use laravel::prelude::*;
use serde::Deserialize;

use crate::admin::{InboxFilters, filtered};
use crate::models::ContactMessage;
use cms_kernel::modules::exports::{Cell, Table};

#[derive(Deserialize)]
struct Answer {
    label: String,
    value: String,
}

pub async fn table(request: &Request) -> laravel::Result<Table> {
    let filters: InboxFilters = request.query().await?;
    let messages = filtered(&filters).order_by(ContactMessage::id.desc()).get().await?;
    let answers: Vec<Vec<Answer>> = messages
        .iter()
        .map(|message| {
            message
                .fields
                .as_deref()
                .and_then(|fields| serde_json::from_str(fields).ok())
                .unwrap_or_default()
        })
        .collect();
    let mut questions: Vec<String> = Vec::new();
    for answer in answers.iter().flatten() {
        if !questions.contains(&answer.label) {
            questions.push(answer.label.clone());
        }
    }

    let mut table = Table::new(&["Received", "Name", "Email", "Form", "Language", "Read", "Message"]);
    table.columns.extend(questions.iter().cloned());
    for (message, answers) in messages.into_iter().zip(answers) {
        let mut row: Vec<Cell> = vec![
            message.created_at.into(),
            message.name.into(),
            message.email.into(),
            message.form.into(),
            message.locale.into(),
            Cell::Bool(message.read_at.is_some()),
            message.message.into(),
        ];
        row.extend(questions.iter().map(|question| {
            answers
                .iter()
                .find(|answer| &answer.label == question)
                .map_or(Cell::Empty, |answer| answer.value.clone().into())
        }));
        table.push(row);
    }

    Ok(table)
}
