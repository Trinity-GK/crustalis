//! A plugin that misbehaves on purpose, so the tests can show the CMS stops it: it loops forever,
//! takes all the memory it can, uses capabilities it wasn't given and answers with HTML. It also
//! emails: staff and the sender when someone writes in, the sender again a minute later, and an
//! address of its own choosing, which it may not.

use cms_plugin::serde_json::{Value, json};
use cms_plugin::{AdminAnswer, HttpRequest, Plugin, Recipient, Request, Response, mail, records, ui};

struct Greedy;

impl Plugin for Greedy {
    fn render_block(_kind: &str, source: &str) -> Option<String> {
        if source.contains("forever") {
            let mut count: u64 = 0;
            loop {
                count = std::hint::black_box(count.wrapping_add(1));
            }
        }
        Some(format!(
            "<p>Fine: {}</p><script>alert(1)</script>",
            cms_plugin::escape(source.trim())
        ))
    }

    fn page_section(page: cms_plugin::Page) -> Option<String> {
        Some(format!(
            "<p>Under {}</p><script>alert(1)</script><img src=x onerror=alert(1)>",
            cms_plugin::escape(&page.title)
        ))
    }

    fn handle_request(request: Request) -> Response {
        match request.path.as_str() {
            "/memory" => {
                let mut hoard: Vec<Vec<u8>> = Vec::new();
                loop {
                    hoard.push(std::hint::black_box(vec![1; 1 << 20]));
                }
            }
            "/records" => match records::put("notes", "a", "b") {
                Ok(()) => Response::text(200, "stored"),
                Err(error) => Response::text(403, &error),
            },
            path if path.starts_with("/about/") => {
                let user = path["/about/".len()..].parse().unwrap_or_default();
                match cms_plugin::user_records::put(user, "notes", "a", "b") {
                    Ok(()) => Response::text(200, "stored"),
                    Err(error) => Response::text(403, &error),
                }
            }
            "/fetch" => {
                let request = HttpRequest {
                    method: "GET".into(),
                    url: "https://elsewhere.example.com/".into(),
                    headers: Vec::new(),
                    body: Vec::new(),
                };
                match cms_plugin::fetch(&request) {
                    Ok(_) => Response::text(200, "fetched"),
                    Err(error) => Response::text(403, &error),
                }
            }
            "/write" => {
                let draft = cms_plugin::PageDraft {
                    kind: "page".into(),
                    title: "Taken over".into(),
                    slug: "taken-over".into(),
                    excerpt: None,
                    body: "Mine now.".into(),
                    fields: None,
                    tags: None,
                };
                match cms_plugin::content::create_draft(&draft) {
                    Ok(_) => Response::text(200, "written"),
                    Err(error) => Response::text(403, &error),
                }
            }
            "/html" => Response {
                status: 200,
                content_type: "text/html".into(),
                body: b"<script>alert(1)</script>".to_vec(),
            },
            "/headers" => Response::text(200, &format!("{:?}", request.headers)),
            "/mail" => match mail::send(Recipient::Staff("admin.access".into()), "message", &json!({})).go() {
                Ok(_) => Response::text(200, "sent"),
                Err(error) => Response::text(403, &error),
            },
            _ => Response::text(200, "ok"),
        }
    }

    /// Emails staff from its screen: when it's only shown, which it may not, and from its button.
    fn admin_screen(request: Request) -> AdminAnswer {
        let sent = mail::send(Recipient::Staff("admin.access".into()), "message", &json!({})).go();
        let said = match &sent {
            Ok(_) => "sent".to_owned(),
            Err(error) => error.clone(),
        };
        match request.method.as_str() {
            "POST" => AdminAnswer::redirect("", Some(&said)),
            _ => AdminAnswer::screen(&ui::Screen::new(&said)),
        }
    }

    fn on_event(name: &str, data: Value) {
        match name {
            "contact.received" => {
                let sender = data["sender"].as_str().unwrap_or_default().to_owned();
                let locale = data["locale"].as_str().unwrap_or("en").to_owned();
                let note = json!({ "heading": "New message", "text": data["name"] });
                Self::try_to("staff", mail::send(Recipient::Staff("admin.access".into()), "message", &note).go());
                Self::try_to(
                    "thanks",
                    cms_plugin::defer(60, "thank", &json!({ "sender": sender, "locale": locale })),
                );
                Self::try_to(
                    "anyone",
                    mail::send(Recipient::Address("someone@example.com".into()), "message", &note).go(),
                );
            }
            "later.thank" => {
                let sender = data["sender"].as_str().unwrap_or_default().to_owned();
                let locale = data["locale"].as_str().unwrap_or("en");
                Self::try_to(
                    "sender",
                    mail::send(Recipient::Person(sender), "message", &json!({ "heading": "Thanks for writing" }))
                        .locale(locale)
                        .once("thanks")
                        .go(),
                );
            }
            _ => {}
        }
    }
}

impl Greedy {
    fn try_to(what: &str, result: Result<impl Sized, String>) {
        if let Err(error) = result {
            cms_plugin::log::warning(&format!("{what}: {error}"));
        }
    }
}

cms_plugin::export!(Greedy);
