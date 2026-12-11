//! An example plugin with code: a countdown block, a content check, a JSON route, an AI tool and a
//! daily run that keeps a record. Build it with
//! `cargo build --release --target wasm32-unknown-unknown` and pack it with
//! `laravel plugins:pack modules/plugins/examples/countdown --code target/wasm32-unknown-unknown/release/countdown.wasm`.

use cms_plugin::serde_json::{Value, json};
use cms_plugin::{Draft, Plugin, Problem, Request, Response, escape, records, setting};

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

    fn on_schedule(_name: &str) {
        if let Err(error) = records::put("runs", "last", &cms_plugin::now().to_string()) {
            cms_plugin::log::warning(&error);
        }
    }
}

cms_plugin::export!(Countdown);

/// The value of a `name: value` line.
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
