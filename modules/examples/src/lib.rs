//! The examples module: one small, working demo per feature, meant to be read next to its Vue page
//! and copied from. The public `/examples` page and staff-only demos under `/admin/examples`, served
//! only with `EXAMPLES_ENABLED=true`. Remove the module with `npm run module:remove examples`.

pub mod admin;
pub mod api;
pub mod site;
pub mod tools;

use laravel::auth::Authenticate;
use laravel::broadcast::{Channels, Member};
use laravel::config::{Config, Section};
use laravel::event::Event;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::http::precognition::precognitive;
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{Check, Extensions, Module, PublicPage, PublicPagesFuture, Setting, escape};
use cms_kernel::routes::channels::is_staff;
use cms_kernel::support::i18n::{self, Bundle};
use cms_module_api::scopes::{ApiHooks, Scope};
use cms_module_pages::hooks::{Block, BlockInput, BlockType, Content, Fields, PageHooks, Problem};
use cms_module_pages::support::content_types::{ContentType, Field as ContentField, FieldKind};

pub static MODULE: Examples = Examples;

/// A module's own permission: sending to the public site, granted in Admin → Roles.
pub const ANNOUNCE: Permission = Permission::Module("examples.announce");

/// The notice the notices example sends to whoever presses its button.
pub const TEST_NOTICE: &str = "examples.test";

const NOTICES: &[cms_kernel::notices::Kind] =
    &[
        cms_kernel::notices::Kind::new(TEST_NOTICE, "Test notices I send from the examples")
            .defaults(&[cms_kernel::notices::Channel::InApp]),
    ];

/// A module's own content type: recipes, at `/recipes` on the site and Admin → Recipes, stored and
/// edited like pages. Its five permissions are the module's own, granted in Admin → Roles.
pub const RECIPE: ContentType = ContentType::new(
    "recipe",
    "Recipe",
    "Recipes",
    "recipes",
    "i-lucide-chef-hat",
    [
        Permission::Module("examples.recipes_view"),
        Permission::Module("examples.recipes_create"),
        Permission::Module("examples.recipes_edit"),
        Permission::Module("examples.recipes_publish"),
        Permission::Module("examples.recipes_delete"),
    ],
)
.fields(&[
    ContentField::new("serves", "Serves", FieldKind::Text { max: 40 }),
    ContentField::new("minutes", "Minutes", FieldKind::Number { min: 1, max: 1440 }),
    ContentField::new("vegetarian", "Vegetarian", FieldKind::Toggle),
    ContentField::new(
        "difficulty",
        "Difficulty",
        FieldKind::Choice {
            options: &[("easy", "Easy"), ("medium", "Medium"), ("hard", "Hard")],
        },
    ),
    ContentField::new("photos", "Photos", FieldKind::Media { many: true }),
    ContentField::new(
        "related",
        "Related recipes",
        FieldKind::Reference {
            types: &["recipe"],
            many: true,
        },
    ),
    ContentField::new("source", "Source", FieldKind::Link),
    ContentField::new("colour", "Card colour", FieldKind::Colour),
    ContentField::new("cost", "Cost per serving", FieldKind::Money),
    ContentField::new("tips", "Tips", FieldKind::Markdown { max: 5000 }),
    ContentField::new(
        "ingredients",
        "Ingredients",
        FieldKind::Group {
            fields: &[
                ContentField::new("amount", "Amount", FieldKind::Text { max: 40 }),
                ContentField::new("ingredient", "Ingredient", FieldKind::Text { max: 120 }).required(),
                ContentField::new("optional", "Can be left out", FieldKind::Toggle),
            ],
            max: 50,
        },
    ),
]);

const CONTENT_TYPES: &[ContentType] = &[RECIPE];

/// A module's own settings, under Admin → Settings → Examples.
const SETTINGS: &[Setting] = &[
    Setting::long_text("intro", "Introduction").help("Shown at the top of the public examples page."),
    Setting::number("recent_pages", "Recent pages to list", 1, 10, "3"),
];

/// A module's own page block: a ```` ```testimonial ```` fence in a page body.
const BLOCKS: &[Block] = &[Block {
    kind: "testimonial",
    render: testimonial,
    classes: &[("figure", &["examples-testimonial"])],
}];

/// A module's own page fields, in a section of the page form.
const PAGE_FIELDS: &[Setting] = &[
    Setting::toggle("featured", "Feature on the examples page"),
    Setting::text("subtitle", "Subtitle").help("A line shown under the title on the examples page."),
    Setting::choice("tone", "Tone", &[("calm", "Calm"), ("bold", "Bold")]),
];

/// ````markdown
/// ```testimonial
/// quote: It just works.
/// author: A happy reader
/// ```
/// ````
fn testimonial(source: &str) -> String {
    let fields = Fields::parse(source);
    let author = fields
        .get("author")
        .map(|author| format!("<figcaption>{}</figcaption>", escape(author)))
        .unwrap_or_default();

    format!(
        r#"<figure class="examples-testimonial"><blockquote><p>{}</p></blockquote>{author}</figure>"#,
        escape(fields.get("quote").unwrap_or_default())
    )
}

pub struct Examples;

#[derive(Debug, Clone, Section)]
pub struct ExamplesConfig {
    /// Whether the example pages are served. Off by default, so a production install that keeps
    /// the module doesn't show demos to the public.
    #[env("EXAMPLES_ENABLED", default = false)]
    pub enabled: bool,
}

fn enabled() -> bool {
    laravel::config().section::<ExamplesConfig>().enabled
}

impl Module for Examples {
    fn name(&self) -> &'static str {
        "examples"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<ExamplesConfig>().enabled
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn PageHooks>(self);
        extensions.add::<dyn ApiHooks>(self);
    }

    /// The demo page, as any module lists the pages it serves to visitors: the sitemap module puts
    /// it in /sitemap.xml, under the "Examples" group staff can leave out.
    fn public_pages(&self) -> PublicPagesFuture<'_> {
        Box::pin(async { Ok(vec![PublicPage::new("/examples", i18n::trans("Examples"), "Examples")]) })
    }

    /// `/examples` shows only stored content (recent pages, the module's settings), so the response
    /// cache may keep it: staff tick it under Admin → Settings → Response cache.
    fn cacheable_routes(&self) -> Vec<String> {
        vec!["/examples".to_owned()]
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/examples", site::index);
        }
        if role.serves_admin() {
            admin_routes(route);
        }
    }

    fn api_routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            cms_module_api::v1(route, |route| {
                route
                    .post("/examples/announcements", api::announce)
                    .middleware(Throttle::per_minute(10).bucket("example-api-announcements"));
            });
        }
    }

    fn channels(&self, channel: &mut Channels) {
        // `announcements` is public, so it needs no entry.
        channel.private("examples", staff);
        channel.presence("examples.lobby", lobby);
        channel.presence("examples.chat", lobby);
    }

    fn notices(&self) -> &'static [cms_kernel::notices::Kind] {
        NOTICES
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[
            (ANNOUNCE, "Send example announcements to the public site"),
            (Permission::Module("examples.recipes_view"), "View recipes"),
            (Permission::Module("examples.recipes_create"), "Create recipes"),
            (Permission::Module("examples.recipes_edit"), "Edit recipes"),
            (Permission::Module("examples.recipes_publish"), "Publish recipes"),
            (Permission::Module("examples.recipes_delete"), "Delete recipes"),
        ]
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }

    fn checks(&self, config: &Config) -> Vec<Check> {
        match config.app.debug {
            true => Vec::new(),
            false => vec![Check::warning(
                "EXAMPLES_ENABLED is on without APP_DEBUG: the demos aren't meant for production.                  Set EXAMPLES_ENABLED=false or remove the module.",
            )],
        }
    }

    /// Tells the admin whether to show the Examples entry (resources/js/admin/nav.ts).
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": enabled() })),
            Bundle::Site => None,
        }
    }
}

impl ApiHooks for Examples {
    fn api_scopes(&self) -> &'static [Scope] {
        api::SCOPES
    }
}

impl PageHooks for Examples {
    fn content_types(&self) -> &'static [ContentType] {
        CONTENT_TYPES
    }

    /// A module's own content check: placeholder text left in the body.
    fn content_checks(&self, content: &Content) -> Vec<Problem> {
        content
            .select("p")
            .iter()
            .any(|paragraph| {
                paragraph
                    .text()
                    .collect::<String>()
                    .to_lowercase()
                    .contains("lorem ipsum")
            })
            .then(|| {
                Problem::warning(
                    "examples-placeholder",
                    "The body still has placeholder text (lorem ipsum).",
                    "Replace it with the real text before publishing.",
                )
            })
            .into_iter()
            .collect()
    }

    fn blocks(&self) -> &'static [Block] {
        BLOCKS
    }

    fn block_types(&self) -> Vec<BlockType> {
        vec![
            BlockType::new("testimonial", "Testimonial")
                .icon("i-lucide-quote")
                .field("quote", "Quote", BlockInput::Long)
                .field("author", "Author", BlockInput::Text),
        ]
    }

    fn page_fields(&self) -> &'static [Setting] {
        PAGE_FIELDS
    }
}

fn admin_routes(route: &mut Router) {
    route
        .prefix("/admin/examples")
        .middleware((
            Authenticate,
            require_permission(Permission::AdminAccess),
            require_verified_email,
            require_staff_two_factor,
        ))
        .group(|route| {
            route.get("/", admin::index);
            route.get("/clicks", admin::clicks::index);
            route
                .post("/clicks", admin::clicks::store)
                .middleware(Throttle::per_minute(60).bucket("example-clicks"));
            route.get("/messages", admin::messages::index);
            route
                .post("/messages", admin::messages::store)
                .middleware(Throttle::per_minute(30).bucket("example-messages"));
            route.get("/signups/create", admin::signups::create);
            route.post("/signups", admin::signups::store).middleware(precognitive);
            route.get("/clock", admin::clock::show);
            route.get("/chat", admin::chat::index);
            route
                .post("/chat", admin::chat::store)
                .middleware(Throttle::per_minute(30).bucket("example-chat"));
            route
                .post("/notices", admin::notices::store)
                .middleware(Throttle::per_minute(10).bucket("example-notices"));
            route.get("/{example}", admin::show);
        });
}

async fn staff(user: Authenticated<User>) -> laravel::Result<bool> {
    is_staff(&user).await
}

/// Staff on the presence or chat example.
async fn lobby(user: Authenticated<User>) -> laravel::Result<Option<Member>> {
    if !is_staff(&user).await? {
        return Ok(None);
    }

    Ok(Some(Member::new(
        user.id.to_string(),
        json!({ "id": user.id, "name": user.name }),
    )?))
}

/// Someone pressed the live-props example's button; the counter on every open copy reloads.
#[derive(Event)]
#[event(broadcast(private = "examples", immediately))]
pub struct ExampleClicked {
    pub clicks: u64,
}

/// A message for the other staff on the events example.
#[derive(Event)]
#[event(broadcast(private = "examples", immediately))]
pub struct ExampleMessage {
    pub from: String,
    pub text: String,
}

/// A message in the chat example, for everyone else in the room.
#[derive(Event)]
#[event(broadcast(presence = "examples.chat", immediately))]
pub struct ExampleChatMessage {
    pub message: admin::chat::ChatMessage,
}

/// A message for everyone on the public site's example page (a public channel: anyone can hear it).
#[derive(Event)]
#[event(broadcast(public = "announcements", immediately))]
pub struct ExampleAnnouncement {
    pub text: String,
}
