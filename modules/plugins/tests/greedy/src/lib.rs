//! A plugin that misbehaves on purpose, so the tests can show the CMS stops it: it loops forever,
//! takes all the memory it can, uses capabilities it wasn't given and answers with HTML.

use cms_plugin::{HttpRequest, Plugin, Request, Response, records};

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
            _ => Response::text(200, "ok"),
        }
    }
}

cms_plugin::export!(Greedy);
