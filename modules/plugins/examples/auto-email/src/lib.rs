//! Automated email: rules that send one of the site's email templates when something happens, now
//! or after a delay. A rule is a trigger (an event, optionally only for one kind of page or one
//! form), who gets it (the person the event is about, staff, or only staff with one permission, or
//! newsletter subscribers), a
//! template, a delay in minutes, and an on/off switch. Each rule reaches each recipient once per
//! item, so a page published twice isn't announced twice.
//!
//! Build it with `cargo build --release --target wasm32-unknown-unknown` and pack it with
//! `laravel plugins:pack modules/plugins/examples/auto-email --code target/wasm32-unknown-unknown/release/auto_email.wasm`.

use cms_plugin::serde_json::{Value, json};
use cms_plugin::ui::{Button, Field, Screen};
use cms_plugin::{AdminAnswer, Plugin, Recipient, Request, content, log, mail, records};

struct AutoEmail;

/// The events a rule can start from, with their labels.
const TRIGGERS: &[(&str, &str)] = &[
    ("contact.received", "Someone writes in through the contact form"),
    ("form.submitted", "Someone sends a form"),
    ("comment.approved", "A comment is approved"),
    ("user.registered", "Someone signs up"),
    ("user.verified", "Someone confirms their email address"),
    ("newsletter.confirmed", "Someone confirms their newsletter subscription"),
    ("page.went_live", "A page, post or entry goes live"),
];

/// The units a delay is given in, with their length in minutes.
const UNITS: &[(&str, &str, u64)] = &[
    ("minutes", "Minutes", 1),
    ("hours", "Hours", 60),
    ("days", "Days", 24 * 60),
];

/// The fields of an event that name the person it's about, as a token.
const PERSON_FIELDS: &[&str] = &["sender", "author", "user", "subscriber"];

impl Plugin for AutoEmail {
    fn on_event(name: &str, data: Value) {
        if let Some(rest) = name.strip_prefix("later.") {
            if rest == "rule" {
                let key = data["rule"].as_str().unwrap_or_default();
                let event = data["event"].as_str().unwrap_or_default();
                // A rule switched off or deleted while it waited sends nothing.
                if let Some(rule) = rule(key).filter(|rule| rule["on"] == true) {
                    send(key, &rule, event, &data["data"]);
                }
            }
            return;
        }
        for (key, rule) in rules() {
            if rule["on"] != true || rule["trigger"] != name || !matches(&rule, &data) {
                continue;
            }
            let minutes = rule["delay"].as_u64().unwrap_or(0);
            if minutes == 0 {
                send(&key, &rule, name, &data);
                continue;
            }
            let waiting = json!({ "rule": key, "event": name, "data": data });
            let seconds = u32::try_from(minutes * 60).unwrap_or(u32::MAX);
            if let Err(error) = cms_plugin::defer(seconds, "rule", &waiting) {
                log::warning(&format!("Rule {key}: {error}"));
            }
        }
    }

    fn admin_screen(request: Request) -> AdminAnswer {
        let path = request.path.as_str();
        match request.method.as_str() {
            "POST" if path == "/add" => add(&request),
            "POST" => match (path.strip_prefix("/toggle/"), path.strip_prefix("/delete/")) {
                (Some(key), _) => toggle(key),
                (_, Some(key)) => match records::delete("rules", key) {
                    Ok(()) => AdminAnswer::redirect("", Some("Rule deleted.")),
                    Err(error) => AdminAnswer::invalid(&[("name", &error)]),
                },
                _ => AdminAnswer::redirect("", None),
            },
            _ => AdminAnswer::screen(&rules_screen()),
        }
    }

    fn dashboard_card() -> Option<Screen> {
        let on = rules().iter().filter(|(_, rule)| rule["on"] == true).count();
        if on == 0 {
            return None;
        }
        Some(
            Screen::new("Automated email")
                .stats(&[("Rules on", on.to_string()), ("Emails sent", count("sent").to_string())]),
        )
    }
}

cms_plugin::export!(AutoEmail);

/// The saved rules, by key, oldest first.
fn rules() -> Vec<(String, Value)> {
    records::list("rules", None, 100)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(key, value)| Some((key, cms_plugin::serde_json::from_str(&value).ok()?)))
        .collect()
}

fn rule(key: &str) -> Option<Value> {
    let saved = records::get("rules", key).ok()??;
    cms_plugin::serde_json::from_str(&saved).ok()
}

/// Whether `data` passes the rule's "only" condition: the kind of page that went live, or the
/// form that was sent.
fn matches(rule: &Value, data: &Value) -> bool {
    let only = rule["only"].as_str().unwrap_or_default().trim();
    if only.is_empty() {
        return true;
    }
    let field = match rule["trigger"].as_str() {
        Some("page.went_live") => "kind",
        Some("form.submitted") => "form",
        _ => return true,
    };
    data[field].as_str() == Some(only)
}

/// Sends the rule's email for one event. Failures are logged: an event has no one to tell.
fn send(key: &str, rule: &Value, event: &str, data: &Value) {
    let mut values = data.as_object().cloned().unwrap_or_default();
    let mut locale = data["locale"].as_str().map(str::to_owned);
    let mut summary = data["name"].as_str().unwrap_or_default().to_owned();
    if event.starts_with("page.") {
        // Only what's live is announced, with its address and language.
        let page = content::find(
            data["kind"].as_str().unwrap_or("page"),
            data["slug"].as_str().unwrap_or_default(),
        );
        let Ok(Some(page)) = page else {
            return;
        };
        summary = page.title.clone();
        values.insert("title".into(), json!(page.title));
        values.insert("url".into(), json!(page.url));
        locale = Some(page.locale);
    }
    let heading = rule["name"].as_str().unwrap_or_default();
    // Templates have no conditions, so an event without a page of its own links to the site.
    let (url, button) = match values.get("url").or(values.get("page_url")).and_then(Value::as_str) {
        Some(url) if !url.is_empty() => (url.to_owned(), "Open"),
        _ => (cms_plugin::site().url, "Visit the site"),
    };
    for (name, value) in [
        ("heading", json!(heading)),
        ("text", json!(summary)),
        ("content", json!(format!("{summary}\n{url}").trim())),
        ("url", json!(url)),
        ("button", json!(button)),
    ] {
        values.entry(name).or_insert(value);
    }

    let to = match rule["to"].as_str().unwrap_or_default() {
        "person" => match PERSON_FIELDS.iter().find_map(|field| data[*field].as_str()) {
            Some(token) => Recipient::Person(token.to_owned()),
            None => return log::warning(&format!("Rule {key}: {event} names no one to email.")),
        },
        "staff" => Recipient::Staff(staff_permission(rule).into()),
        "subscribers:language" => match &locale {
            Some(locale) => Recipient::Audience(format!("newsletter:{locale}")),
            None => return log::warning(&format!("Rule {key}: {event} has no language.")),
        },
        to => match to.strip_prefix("audience:") {
            Some(audience) => Recipient::Audience(audience.to_owned()),
            None => return log::warning(&format!("Rule {key} has no one to send to.")),
        },
    };
    // People events carry an opaque `user` token rather than an id.
    let item = match &data["id"] {
        Value::Null => data["user"].to_string(),
        id => id.to_string(),
    };
    let mut outgoing = mail::send(
        to,
        rule["template"].as_str().unwrap_or_default(),
        &Value::Object(values),
    )
    .once(&format!("{key}:{event}:{item}"));
    if let Some(locale) = &locale {
        outgoing = outgoing.locale(locale);
    }
    match outgoing.go() {
        // A send this rule already made for the item returns that send's id again.
        Ok(id) if id > count("last") => {
            bump("sent");
            if let Err(error) = records::put("counts", "last", &id.to_string()) {
                log::warning(&error);
            }
        }
        Ok(_) => {}
        Err(error) => log::warning(&format!("Rule {key}: {error}")),
    }
}

fn count(name: &str) -> u64 {
    records::get("counts", name)
        .ok()
        .flatten()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0)
}

fn bump(name: &str) {
    if let Err(error) = records::put("counts", name, &(count(name) + 1).to_string()) {
        log::warning(&error);
    }
}

fn add(request: &Request) -> AdminAnswer {
    let values: Value = request.json().unwrap_or_default();
    let text = |key: &str| values[key].as_str().unwrap_or_default().trim().to_owned();
    let (name, trigger, to, template) = (text("name"), text("trigger"), text("to"), text("template"));
    let permission = if to == "staff" {
        text("permission")
    } else {
        String::new()
    };
    if name.is_empty() {
        return AdminAnswer::invalid(&[("name", "Give the rule a name.")]);
    }
    if !TRIGGERS.iter().any(|(event, _)| *event == trigger) {
        return AdminAnswer::invalid(&[("trigger", "Choose when it sends.")]);
    }
    if !recipients().iter().any(|(key, _)| *key == to) {
        return AdminAnswer::invalid(&[("to", "Choose who gets it.")]);
    }
    if !is_permission_key(&permission) {
        return AdminAnswer::invalid(&[("permission", "Use a permission key, such as forms.manage.")]);
    }
    if template.is_empty() {
        return AdminAnswer::invalid(&[("template", "Choose a template.")]);
    }
    let amount = values["delay"]
        .as_u64()
        .or_else(|| values["delay"].as_str().and_then(|delay| delay.trim().parse().ok()))
        .unwrap_or(0);
    let unit = values["unit"].as_str().unwrap_or("minutes");
    let Some((_, _, minutes)) = UNITS.iter().find(|(key, _, _)| *key == unit) else {
        return AdminAnswer::invalid(&[("unit", "Choose minutes, hours or days.")]);
    };
    let delay = amount.saturating_mul(*minutes);
    if delay > 30 * 24 * 60 {
        return AdminAnswer::invalid(&[("delay", "Wait at most 30 days.")]);
    }
    let key = format!("rule-{}", count("rules") + 1);
    let rule = json!({
        "name": name,
        "trigger": trigger,
        "only": text("only"),
        "to": to,
        "permission": permission,
        "template": template,
        "delay": delay,
        "on": values["on"] != false,
    });
    match records::put("rules", &key, &rule.to_string()) {
        Ok(()) => {
            bump("rules");
            AdminAnswer::redirect("", Some("Rule added."))
        }
        Err(error) => AdminAnswer::invalid(&[("name", &error)]),
    }
}

fn toggle(key: &str) -> AdminAnswer {
    let Some(mut rule) = rule(key) else {
        return AdminAnswer::redirect("", None);
    };
    let on = rule["on"] != true;
    rule["on"] = json!(on);
    match records::put("rules", key, &rule.to_string()) {
        Ok(()) => AdminAnswer::redirect("", Some(if on { "Rule switched on." } else { "Rule switched off." })),
        Err(error) => AdminAnswer::invalid(&[("name", &error)]),
    }
}

/// Who a rule can send to: the person, staff, subscribers in the item's language, or an audience.
fn recipients() -> Vec<(String, String)> {
    let mut recipients = vec![
        ("person".to_owned(), "The person it's about".to_owned()),
        ("staff".to_owned(), "Staff".to_owned()),
        (
            "subscribers:language".to_owned(),
            "Newsletter subscribers in its language".to_owned(),
        ),
    ];
    for (key, label, size) in mail::audiences().unwrap_or_default() {
        recipients.push((format!("audience:{key}"), format!("{label} ({size})")));
    }
    recipients
}

/// The permission a staff rule sends to: its own, or the one every staff member holds.
fn staff_permission(rule: &Value) -> &str {
    match rule["permission"].as_str().map(str::trim) {
        Some(permission) if !permission.is_empty() => permission,
        _ => "admin.access",
    }
}

/// Empty, or shaped like a permission key (`forms.manage`); the host checks that it exists when
/// it sends.
fn is_permission_key(permission: &str) -> bool {
    permission.len() <= 100
        && permission
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'))
}

fn wait(minutes: u64) -> String {
    match minutes {
        0 => "At once".to_owned(),
        _ if minutes.is_multiple_of(24 * 60) => format!("{} d", minutes / (24 * 60)),
        _ if minutes.is_multiple_of(60) => format!("{} h", minutes / 60),
        _ => format!("{minutes} min"),
    }
}

fn as_options(items: &[(String, String)]) -> Vec<(&str, &str)> {
    items
        .iter()
        .map(|(key, label)| (key.as_str(), label.as_str()))
        .collect()
}

fn label<'a>(choices: &'a [(String, String)], key: &'a str) -> &'a str {
    choices
        .iter()
        .find(|(own, _)| own == key)
        .map_or(key, |(_, label)| label.as_str())
}

fn rules_screen() -> Screen {
    let recipients = recipients();
    let triggers: Vec<(String, String)> = TRIGGERS
        .iter()
        .map(|(key, label)| ((*key).to_owned(), (*label).to_owned()))
        .collect();
    let templates = mail::templates().unwrap_or_default();
    let saved = rules();
    let rows = saved
        .iter()
        .map(|(_, rule)| {
            let text = |key: &str| rule[key].as_str().unwrap_or_default().to_owned();
            let delay = rule["delay"].as_u64().unwrap_or(0);
            vec![
                text("name"),
                label(&triggers, &text("trigger")).to_owned(),
                text("only"),
                match (text("to").as_str(), text("permission")) {
                    ("staff", permission) if !permission.is_empty() => format!("Staff with {permission}"),
                    (to, _) => label(&recipients, to).to_owned(),
                },
                label(&templates, &text("template")).to_owned(),
                wait(delay),
                if rule["on"] == true {
                    "On".to_owned()
                } else {
                    "Off".to_owned()
                },
            ]
        })
        .collect();
    let buttons: Vec<Button> = saved
        .iter()
        .take(5)
        .flat_map(|(key, rule)| {
            let name = rule["name"].as_str().unwrap_or_default();
            let toggle = if rule["on"] == true { "Switch off" } else { "Switch on" };
            [
                Button::post(&format!("{toggle}: {name}"), &format!("/toggle/{key}")),
                Button::post(&format!("Delete: {name}"), &format!("/delete/{key}"))
                    .confirm("Delete this rule?")
                    .color("error"),
            ]
        })
        .collect();
    let template_field = match templates.is_empty() {
        true => Field::text("template", "Template key").required(),
        false => Field::choice("template", "Template", &as_options(&templates)).required(),
    };
    let mut screen = Screen::new("Automated email")
        .description("Send one of the site's email templates when something happens, now or later.")
        .table(
            &["Rule", "When", "Only", "To", "Template", "Delay", "Status"],
            rows,
            "No rules yet.",
        );
    if !buttons.is_empty() {
        screen = screen.buttons(buttons);
    }
    screen
        .form(
            "/add",
            "Add rule",
            vec![
                Field::text("name", "Name").required(),
                Field::choice("trigger", "When", &as_options(&triggers)).required(),
                Field::text("only", "Only for")
                    .help("The kind of page (such as post) or the form (such as quote). Empty for all."),
                Field::choice("to", "To", &as_options(&recipients)).required(),
                Field::text("permission", "Staff permission")
                    .help("When it goes to staff: only those with this permission, such as forms.manage. Empty for all staff."),
                template_field,
                Field::number("delay", "Wait")
                    .value(0)
                    .help("0 sends at once. At most 30 days."),
                Field::choice(
                    "unit",
                    "In",
                    &UNITS.iter().map(|(key, label, _)| (*key, *label)).collect::<Vec<_>>(),
                )
                .value("minutes"),
                Field::toggle("on", "On").value(true),
            ],
        )
        .link("Templates are written under", "Email", "/admin/email")
}
