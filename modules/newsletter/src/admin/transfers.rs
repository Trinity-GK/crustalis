//! Moving the list in and out as CSV, for staff who also hold `newsletter.export`. An import
//! needs consent the site can't check, so imported rows are confirmed only where the file says so
//! and keep `import` as their source. Tags go in a `tags` column, separated by `|`.

use laravel::http::{Download, UploadedFile};
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Status, Subscriber, Tag};
use cms_kernel::models::User;

const HEADER: &str = "email,locale,status,source,consented_at,confirmed_at,unsubscribed_at,tags";
const MAX_ROWS: usize = 50_000;

#[laravel::input]
#[validate(authenticated)]
pub struct Import {
    #[validate(required, max_kilobytes(5120))]
    file: UploadedFile,
}

pub async fn export(Authenticated(user): Authenticated<User>) -> laravel::Result<Download> {
    let subscribers = Subscriber::on_site().order_by(Subscriber::id.asc()).get().await?;
    let mut csv = format!("{HEADER}\n");
    for subscriber in &subscribers {
        let row = [
            subscriber.email.clone(),
            subscriber.locale.clone(),
            subscriber.status.clone(),
            subscriber.source.clone(),
            subscriber.consented_at.to_string(),
            subscriber.confirmed_at.map(|at| at.to_string()).unwrap_or_default(),
            subscriber.unsubscribed_at.map(|at| at.to_string()).unwrap_or_default(),
            Tag::names_of(subscriber).await?.join("|"),
        ];
        csv.push_str(&row.iter().map(|cell| quote(cell)).collect::<Vec<_>>().join(","));
        csv.push('\n');
    }

    super::record(
        &user,
        "newsletter.exported",
        format!("Exported {} newsletter subscribers", subscribers.len()),
        None,
    )
    .await;

    Ok(Download::new(
        format!("newsletter-subscribers-{}.csv", laravel::now().strftime("%Y%m%d")),
        csv,
    ))
}

/// Adds the addresses that aren't on the list yet; existing subscribers are left as they are.
pub async fn import(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<Import>,
) -> laravel::Result<Redirect> {
    let bytes = input.file.bytes().await?;
    let Ok(text) = std::str::from_utf8(&bytes) else {
        invalid!(file => "Upload a CSV file in UTF-8.");
    };
    let rows = parse(text);
    if rows.len() > MAX_ROWS {
        invalid!(file => "Import up to 50,000 rows at a time.");
    }

    let header: Vec<String> = rows
        .first()
        .map(|row| row.iter().map(|cell| cell.trim().to_lowercase()).collect())
        .unwrap_or_default();
    let Some(email_column) = header.iter().position(|cell| cell == "email") else {
        invalid!(file => "The first row needs an “email” column.");
    };
    let column = |name: &str| header.iter().position(|cell| cell == name);
    let (locale_column, status_column, tags_column) = (column("locale"), column("status"), column("tags"));

    let config = cms_kernel::support::i18n::locales();
    let now = laravel::now().timestamp();
    let (mut added, mut skipped) = (0, 0);
    for row in rows.iter().skip(1) {
        let cell = |index: Option<usize>| {
            index
                .and_then(|index| row.get(index))
                .map(|cell| cell.trim())
                .unwrap_or_default()
        };
        let email = cell(Some(email_column)).to_lowercase();
        if !crate::is_email(&email)
            || Subscriber::on_site()
                .filter(Subscriber::email.eq(email.as_str()))
                .first()
                .await?
                .is_some()
        {
            skipped += 1;
            continue;
        }
        let locale = match cell(locale_column) {
            locale if config.is_supported(locale) => locale.to_owned(),
            _ => config.content_default(),
        };
        let status = match cell(status_column) {
            "confirmed" => Status::Confirmed,
            "unsubscribed" => Status::Unsubscribed,
            _ => Status::Pending,
        };
        let subscriber = create!(Subscriber {
            email: &email,
            locale: &locale,
            status: status.as_str(),
            token: Subscriber::new_token(),
            source: "import",
            consented_at: now,
            confirmed_at: (status == Status::Confirmed).then_some(now),
            unsubscribed_at: (status == Status::Unsubscribed).then_some(now),
        })
        .await?;
        let tags: Vec<String> = cell(tags_column).split('|').map(str::to_owned).collect();
        Tag::add(&subscriber, &tags).await?;
        added += 1;
    }

    super::record(
        &user,
        "newsletter.imported",
        format!("Imported {added} newsletter subscribers"),
        None,
    )
    .await;
    inertia::flash(
        "toast",
        cms_kernel::support::i18n::translate_with(
            &cms_kernel::support::i18n::current(),
            "Added :added subscribers, skipped :skipped.",
            &[("added", &added.to_string()), ("skipped", &skipped.to_string())],
        ),
    )?;

    Ok(Redirect::back())
}

/// A cell as CSV; cells a spreadsheet would run as a formula get a leading `'`.
fn quote(cell: &str) -> String {
    let cell = match cell.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        true => format!("'{cell}"),
        false => cell.to_owned(),
    };
    match cell.contains([',', '"', '\n', '\r']) {
        true => format!("\"{}\"", cell.replace('"', "\"\"")),
        false => cell,
    }
}

/// Rows of cells, with quoted cells (`"a, b"`, `""` for a quote) as spreadsheets write them.
fn parse(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();

    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            ('"', _) => quoted = !quoted,
            (',' | ';', false) => row.push(std::mem::take(&mut cell)),
            ('\r', false) => {}
            ('\n', false) => {
                row.push(std::mem::take(&mut cell));
                if row.iter().any(|cell| !cell.trim().is_empty()) {
                    rows.push(std::mem::take(&mut row));
                }
                row.clear();
            }
            (c, _) => cell.push(c),
        }
    }
    row.push(cell);
    if row.iter().any(|cell| !cell.trim().is_empty()) {
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newsletter_csv_round_trips() {
        let rows = parse("email,locale\r\n\"a@b.co\",ja\n\"x, \"\"y\"\"\",en\n\n");
        assert_eq!(
            rows,
            [vec!["email", "locale"], vec!["a@b.co", "ja"], vec!["x, \"y\"", "en"]]
        );
        assert_eq!(quote("=SUM(A1)"), "'=SUM(A1)");
        assert_eq!(quote("\t=1+1"), "'\t=1+1");
        assert_eq!(quote("a,b"), "\"a,b\"");
    }
}
