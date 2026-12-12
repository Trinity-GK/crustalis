//! An example plugin with code: a countdown block, a content check, a JSON route, an AI tool, a
//! daily run that keeps a record and emails staff on the day a date comes, and an admin screen that
//! drafts pages through the editor's rules. Build it with
//! `cargo build --release --target wasm32-unknown-unknown` and pack it with
//! `laravel plugins:pack modules/plugins/examples/countdown --code target/wasm32-unknown-unknown/release/countdown.wasm`.

use cms_plugin::serde_json::{Value, json};
use cms_plugin::ui::{Button, Field, Screen};
use cms_plugin::{
    AdminAnswer, Draft, Page, PageDraft, Plugin, Problem, Recipient, Request, Response, Saved, content, escape, mail,
    records, setting, user_records,
};

struct Countdown;

impl Plugin for Countdown {
    fn render_block(_kind: &str, source: &str) -> Option<String> {
        let title = field(source, "title").unwrap_or_default();
        let days = days_until(field(source, "date")?)?;
        let text = if days > 0 {
            format!("{days} {}", setting::<String>("suffix").unwrap_or_default())
        } else {
            setting::<String>("ended").unwrap_or_default()
        };
        Some(format!(
            r#"<div class="not-prose cms-block cms-cta"><div class="cms-block-body"><h2 class="cms-block-title">{}</h2><p class="cms-block-text">{}</p></div></div>"#,
            escape(title),
            escape(&text)
        ))
    }

    fn content_checks(draft: &Draft) -> Vec<Problem> {
        countdowns(&draft.body)
            .filter_map(|source| match field(source, "date").map(days_until) {
                None | Some(None) => Some(Problem::error(
                    "no-date",
                    "A countdown has no date.",
                    "Add a line such as date: 2027-03-01.",
                )),
                Some(Some(days)) if days < 0 => Some(Problem::warning(
                    "past",
                    "A countdown's date has passed.",
                    "Change the date, or remove the countdown.",
                )),
                Some(Some(_)) => None,
            })
            .collect()
    }

    fn handle_request(request: Request) -> Response {
        match (request.path.as_str(), request.query("date")) {
            ("/days", Some(date)) => match days_until(&date) {
                Some(days) => Response::json(200, &json!({ "date": date, "days": days })),
                None => Response::json(422, &json!({ "message": "date must be YYYY-MM-DD." })),
            },
            _ => Response::json(
                404,
                &json!({ "message": "Try /plugins/countdown/days?date=2027-03-01." }),
            ),
        }
    }

    fn call_tool(name: &str, arguments: Value) -> Result<Value, String> {
        let date = arguments["date"].as_str().unwrap_or_default();
        match name {
            "days_until" => days_until(date)
                .map(|days| json!({ "date": date, "days": days }))
                .ok_or_else(|| "date must be YYYY-MM-DD.".to_owned()),
            _ => Err(format!("There's no tool named {name}.")),
        }
    }

    fn admin_screen(request: Request) -> AdminAnswer {
        match (request.method.as_str(), request.path.as_str()) {
            ("POST", "/add") => add(&request),
            ("POST", path) if path.starts_with("/page/") => draft_page(&path["/page/".len()..]),
            ("POST", path) => match path.strip_prefix("/delete/") {
                Some(key) => match records::delete("dates", key) {
                    Ok(()) => AdminAnswer::redirect("", Some("Date removed.")),
                    Err(error) => AdminAnswer::invalid(&[("title", &error)]),
                },
                None => AdminAnswer::redirect("", None),
            },
            _ => AdminAnswer::screen(&dates_screen()),
        }
    }

    /// The next date it counts down to, under the pages whose editors ticked its page field.
    fn page_section(page: Page) -> Option<String> {
        let fields: Value = cms_plugin::serde_json::from_str(&page.plugin_fields).ok()?;
        if fields["next_date"] != true {
            return None;
        }
        let (title, _, days) = dates().into_iter().find(|(_, _, days)| *days >= 0)?;
        Some(format!("<p>Coming up: <strong>{}</strong>, in {days} days.</p>", escape(&title)))
    }

    fn dashboard_card() -> Option<Screen> {
        let (title, date, days) = dates().into_iter().find(|(_, _, days)| *days >= 0)?;
        Some(Screen::new("Next date").stats(&[(title.as_str(), format!("{days} days")), ("On", date)]))
    }

    /// Counts the pages that went live while it was on, shown on its screen.
    fn on_event(name: &str, data: Value) {
        if name != "page.went_live" {
            return;
        }
        let key = data["id"].to_string();
        let title = data["title"].as_str().unwrap_or_default();
        if let Err(error) = records::put("went-live", &key, title) {
            cms_plugin::log::warning(&error);
        }
    }

    fn on_schedule(_name: &str) {
        if let Err(error) = records::put("runs", "last", &cms_plugin::now().to_string()) {
            cms_plugin::log::warning(&error);
        }
        // On the day, staff hear about it once, through the site's `message` email template.
        for (title, date, _) in dates().into_iter().filter(|(_, _, days)| *days == 0) {
            let sent = mail::send(
                Recipient::Staff("admin.access".into()),
                "message",
                &json!({ "heading": format!("{title} is today"), "text": format!("The countdown to {date} has ended.") }),
            )
            .once(&format!("today:{date}:{title}"))
            .go();
            if let Err(error) = sent {
                cms_plugin::log::warning(&error);
            }
        }
    }
}

cms_plugin::export!(Countdown);

/// The dates kept on the admin screen, by key: title, date and days to go, soonest first.
fn dates() -> Vec<(String, String, i64)> {
    let mut dates: Vec<(String, String, i64)> = saved()
        .into_iter()
        .filter_map(|(_, title, date)| Some((title, date.clone(), days_until(&date)?)))
        .collect();
    dates.sort_by_key(|(_, _, days)| *days);
    dates
}

/// Each kept date's key, title and date.
fn saved() -> Vec<(String, String, String)> {
    records::list("dates", None, 50)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(key, value)| {
            let value: Value = cms_plugin::serde_json::from_str(&value).ok()?;
            Some((
                key,
                value["title"].as_str()?.to_owned(),
                value["date"].as_str()?.to_owned(),
            ))
        })
        .collect()
}

fn dates_screen() -> Screen {
    let rows = dates()
        .into_iter()
        .map(|(title, date, days)| vec![title, date, days.to_string()])
        .collect();
    let removals: Vec<Button> = saved()
        .into_iter()
        .take(10)
        .flat_map(|(key, title, _)| {
            [
                Button::post(&format!("Remove {title}"), &format!("/delete/{key}"))
                    .confirm("Remove this date?")
                    .color("error"),
                Button::post(&format!("Draft a page for {title}"), &format!("/page/{key}")),
            ]
        })
        .collect();
    let went_live = records::list("went-live", None, 1000)
        .map(|pages| pages.len())
        .unwrap_or_default();
    // Who added which date is about a person, so it's a user record: it goes into their data
    // export and is deleted with their account.
    let yours = cms_plugin::current_user()
        .and_then(|user| user_records::list(user.id, "added", None, 100).ok())
        .map(|added| added.len())
        .unwrap_or_default();
    let screen = Screen::new("Countdowns")
        .description("Dates to count down to. The soonest shows on the overview.")
        .stats(&[
            ("Pages that went live", went_live.to_string()),
            ("Dates you added", yours.to_string()),
        ])
        .table(&["Title", "Date", "Days to go"], rows, "No dates yet.")
        .form(
            "/add",
            "Add date",
            vec![
                Field::text("title", "Title").required(),
                Field::date("date", "Date").required().help("The day it happens."),
            ],
        );
    if removals.is_empty() {
        screen
    } else {
        screen.buttons(removals)
    }
}

fn add(request: &Request) -> AdminAnswer {
    let values: Value = request.json().unwrap_or_default();
    let title = values["title"].as_str().unwrap_or_default().trim();
    let date = values["date"].as_str().unwrap_or_default();
    if title.is_empty() {
        return AdminAnswer::invalid(&[("title", "Give the date a title.")]);
    }
    if days_until(date).is_none() {
        return AdminAnswer::invalid(&[("date", "Choose a date.")]);
    }
    let key: String = title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let saved = records::put("dates", &key, &json!({ "title": title, "date": date }).to_string()).and_then(|()| {
        match cms_plugin::current_user() {
            Some(user) => user_records::put(user.id, "added", &key, title),
            None => Ok(()),
        }
    });
    match saved {
        Ok(()) => AdminAnswer::redirect("", Some("Date added.")),
        Err(error) => AdminAnswer::invalid(&[("title", &error)]),
    }
}

/// Writes a page counting down to a kept date, as the person who pressed the button and by their
/// role's rules: a new draft the first time, then the same page again. Once someone published it,
/// the new version waits for a publisher's approval.
fn draft_page(key: &str) -> AdminAnswer {
    let Some((_, title, date)) = saved().into_iter().find(|(own, _, _)| own == key) else {
        return AdminAnswer::redirect("", None);
    };
    let draft = PageDraft {
        kind: "page".into(),
        title: format!("Countdown: {title}"),
        slug: format!("countdown-{key}"),
        excerpt: Some(format!("The days to {title}.")),
        body: format!("```countdown\ntitle: {title}\ndate: {date}\n```"),
        fields: None,
        tags: None,
    };
    let written = match records::get("pages", key).ok().flatten().and_then(|id| id.parse().ok()) {
        Some(id) => content::update_draft(id, &draft),
        None => content::create_draft(&draft).and_then(|id| {
            records::put("pages", key, &id.to_string())?;
            Ok(Saved::Saved)
        }),
    };
    match written {
        Ok(Saved::Saved) => AdminAnswer::redirect("", Some("The page's draft is saved. Publish it in the editor.")),
        Ok(Saved::WaitingForApproval) => AdminAnswer::redirect("", Some("The changes wait for a publisher's approval.")),
        Err(error) => AdminAnswer::invalid(&[("title", &error)]),
    }
}

/// The value of a `name:` line
fn field<'a>(source: &'a str, name: &str) -> Option<&'a str> {
    source.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        (key.trim() == name).then(|| value.trim())
    })
}

/// The lines of each countdown fence in a Markdown body.
fn countdowns(body: &str) -> impl Iterator<Item = &str> {
    body.split("```countdown")
        .skip(1)
        .filter_map(|rest| rest.split("```").next())
}

/// Days from today (UTC) to `date`, negative once it's past.
fn days_until(date: &str) -> Option<i64> {
    let mut parts = date.trim().splitn(3, '-').map(str::parse::<i64>);
    let (year, month, day) = (parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let today = (cms_plugin::now() / 86_400) as i64;
    Some(days_from_civil(year, month, day) - today)
}

/// Days since 1970-01-01 of a date in the proleptic Gregorian calendar.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}
