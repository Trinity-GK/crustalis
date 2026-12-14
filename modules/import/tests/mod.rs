//! Importing from WordPress and Markdown (docs/importing.md): the dry run, what's brought across,
//! running twice, old addresses, and the limits that keep a hostile file or address harmless.

use std::io::{Cursor, Write};

use app::models::User;
use cms_module_media::models::Media;
use cms_module_pages::models::{Page, PageStatus};
use app::modules::import::importing::{self, ImportError, RunImport, markdown_files, wxr};
use app::modules::import::models::ContentImport;
use laravel::http::client::{self, Attachment};
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;

const WORDPRESS: &str = "modules/import/tests/fixtures/import/wordpress.xml";
const MARKDOWN: &str = "modules/import/tests/fixtures/import/markdown";

fn png() -> Vec<u8> {
    let mut bytes = Vec::new();
    image::DynamicImage::new_rgb8(8, 6)
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .unwrap();
    bytes
}

fn old_site() -> client::HttpFake {
    client::fake()
        .with("old.example.com/wp-content/uploads/*", client::response().body(png()))
        .prevent_stray_requests()
}

async fn page(slug: &str) -> Page {
    Page::first_where(Page::slug.eq(slug))
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("{slug} was imported"))
}

#[laravel::test]
async fn import_5_a_dry_run_changes_nothing(app: Application) {
    let http = old_site();

    app.command(&format!("import:wordpress {WORDPRESS} --dry-run"))
        .await
        .assert_output_contains("Would import 2 pages and 2 posts: 4 new, 0 updated, 1 images, 9 redirects.")
        .assert_exit_code(0);

    assert_eq!(Page::query().count().await.unwrap(), 0);
    http.assert_nothing_sent();
}

#[laravel::test]
async fn import_5_wordpress_pages_and_posts_come_across(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let _http = old_site();
    let casey = create!(User::factory() { email: "casey@example.test" }).await?;
    let editor = create!(User::factory() { email: "editor@example.test" }).await?;

    app.command(&format!(
        "import:wordpress {WORDPRESS} --fallback-user=editor@example.test"
    ))
    .await
    .assert_output_contains("Imported 2 pages and 2 posts: 4 new, 0 updated, 1 images, 9 redirects.")
    .assert_exit_code(0);
    queue.assert_not_pushed::<cms_module_media::support::image_sizes::PrepareImageSizes>();

    let about = page("about").await;
    assert_eq!(about.title, "About & us");
    assert_eq!(about.content_type, "page");
    assert_eq!(about.author_id, Some(casey.id));
    assert_eq!(about.body, "We make things.\n\nSince 2001.");

    let team = page("team").await;
    assert_eq!(team.parent_id, Some(about.id));
    assert_eq!(team.author_id, Some(editor.id), "unknown authors fall back");
    assert_eq!(team.path, "about/team");

    let post = page("hello-world").await;
    assert_eq!(post.content_type, "post");
    assert_eq!(post.status, PageStatus::Published);
    assert_eq!(post.excerpt.as_deref(), Some("The very first post."));
    assert_eq!(
        post.published_at.map(|at| at.to_string()).as_deref(),
        Some("2021-05-04T08:30:00Z")
    );
    let tags: Vec<String> = post.tags().get().await?.into_iter().map(|tag| tag.name).collect();
    assert_eq!(tags, ["News", "Rust"]);

    let media = Media::first_where(Media::original_name.eq("cat.png"))
        .await?
        .expect("the image was downloaded");
    assert_eq!(
        post.seo_image_id,
        Some(media.id),
        "the featured image is the share image"
    );
    assert!(post.body.contains(&media.urls().large), "{}", post.body);
    assert!(
        post.body.contains("## Welcome") && post.body.contains("**first**"),
        "{}",
        post.body
    );
    assert!(
        post.body.contains("https://www.youtube.com/embed/abc123"),
        "{}",
        post.body
    );
    for gone in ["old.example.com", "<script", "alert", "evil.example", "[caption"] {
        assert!(!post.body.contains(gone), "{gone} survived: {}", post.body);
    }

    let draft = page("unfinished-thoughts").await;
    assert_eq!((draft.status, draft.published_at), (PageStatus::Draft, None));

    // Old addresses lead to the new pages.
    let post_url = post.url_in("", post.address());
    app.get("/?p=10").await.assert_redirect_to(&post_url);
    app.get("/2021/05/hello-world/").await.assert_redirect_to(&post_url);
    app.get("/2021/05/hello-world").await.assert_redirect_to(&post_url);
    app.get("/?page_id=3")
        .await
        .assert_redirect_to(team.url_in("", team.address()));
    app.get("/2021/05/no-such-post/").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn import_5_running_an_import_again_updates_what_it_made(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let http = old_site();

    app.command(&format!("import:wordpress {WORDPRESS}"))
        .await
        .assert_exit_code(0);
    let mut about = page("about").await;
    laravel::model::update!(about { title: "Edited here" }).await?;

    app.command(&format!("import:wordpress {WORDPRESS}"))
        .await
        .assert_output_contains("0 new, 4 updated");

    assert_eq!(Page::query().count().await?, 4);
    assert_eq!(Media::query().count().await?, 1, "images aren't downloaded twice");
    assert_eq!(page("about").await.title, "About & us");
    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test]
async fn import_6_markdown_files_bring_their_front_matter(app: Application) -> laravel::Result<()> {
    app.command(&format!("import:markdown {MARKDOWN}"))
        .await
        .assert_output_contains("Imported 1 pages and 1 posts: 2 new")
        .assert_exit_code(0);

    let guide = page("getting-started").await;
    assert_eq!(guide.title, "Getting started");
    assert_eq!(guide.status, PageStatus::Published);
    assert_eq!(guide.seo_description.as_deref(), Some("The first steps."));
    assert_eq!(
        guide.published_at.map(|at| at.to_string()).as_deref(),
        Some("2024-03-01T00:00:00Z")
    );
    assert!(guide.body.starts_with("# Getting started"));
    let tags: Vec<String> = guide.tags().get().await?.into_iter().map(|tag| tag.name).collect();
    assert_eq!(tags, ["Guides", "Basics"]);

    let later = page("later").await;
    assert_eq!(
        (later.title.as_str(), later.status, later.content_type.as_str()),
        ("Later, maybe", PageStatus::Draft, "post")
    );

    app.command(&format!("import:markdown {MARKDOWN}"))
        .await
        .assert_output_contains("0 new, 2 updated");

    Ok(())
}

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, contents) in files {
        archive
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        archive.write_all(contents).unwrap();
    }
    archive.finish().unwrap().into_inner()
}

#[test]
fn import_7_hostile_files_are_refused() {
    // XXE and entity expansion: any document type declaration is refused.
    let xxe = br#"<?xml version="1.0"?><!DOCTYPE rss [<!ENTITY x SYSTEM "file:///etc/passwd">]><rss><channel><item><title>&x;</title></item></channel></rss>"#;
    assert!(matches!(wxr::parse(xxe), Err(ImportError::Invalid(_))));

    // A zip bomb: a small archive that unpacks past the per-file limit stops while it's read.
    let bomb = zip(&[("big.md", &vec![b'a'; 2 * 1024 * 1024])]);
    assert!(bomb.len() < 100_000);
    assert!(matches!(markdown_files::from_zip(&bomb), Err(ImportError::TooLarge)));

    // Paths that climb out of the archive are skipped.
    let sneaky = zip(&[("../../etc/evil.md", b"x"), ("fine.md", b"---\ntitle: Fine\n---\nok")]);
    let plan = markdown_files::from_zip(&sneaky).unwrap();
    assert_eq!(plan.items.len(), 1);
    assert_eq!(plan.items[0].title, "Fine");

    assert!(matches!(
        wxr::parse(&vec![b' '; wxr::MAX_BYTES + 1]),
        Err(ImportError::TooLarge)
    ));
}

#[laravel::test]
async fn import_8_admins_upload_read_the_summary_then_start_it(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let _http = old_site();
    let admin = User::factory().admin().with_two_factor().create().await?;
    let editor = User::factory().editor().with_two_factor().create().await?;
    let export = std::fs::read(WORDPRESS)?;

    app.get("/admin/imports").acting_as(&editor).await.assert_forbidden();
    app.get("/admin/imports").acting_as(&admin).await.assert_ok();

    app.post("/admin/imports")
        .acting_as(&admin)
        .attach("file", Attachment::from_data(b"plain".to_vec(), "notes.txt"))
        .await
        .assert_invalid(&["file"]);

    app.post("/admin/imports")
        .acting_as(&admin)
        .attach("file", Attachment::from_data(export, "export.xml"))
        .await
        .assert_redirect();

    let import = ContentImport::query()
        .first()
        .await?
        .expect("the upload was summarised");
    assert_eq!((import.status.as_str(), import.total), ("pending", 4));
    assert_eq!(
        Page::query().count().await?,
        0,
        "nothing is imported before it's started"
    );
    app.get(format!("/admin/imports/{}", import.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/imports/Show")
        .satisfies("import.summary", |summary: String| summary.contains("\"created\":4"));

    app.post(format!("/admin/imports/{}/run", import.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    queue.assert_pushed::<RunImport>();

    let import = ContentImport::find(import.id).await?.unwrap();
    assert_eq!(import.status, "queued");
    app.job(RunImport { import: import.clone() }).await.assert_succeeded();

    let import = ContentImport::find(import.id).await?.unwrap();
    assert_eq!((import.status.as_str(), import.processed), ("finished", 4));
    assert_eq!(Page::query().count().await?, 4);
    assert!(
        !laravel::storage::disk(importing::DISK)?.exists(&import.path).await?,
        "the upload is removed"
    );

    // Starting it twice does nothing more.
    app.post(format!("/admin/imports/{}/run", import.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    queue.assert_pushed_times::<RunImport>(1);

    Ok(())
}

#[laravel::test]
async fn import_audit_entries_are_translated(_app: Application) {
    for description in ["Uploaded export.xml to import", "Started importing export.xml"] {
        let translated = app::support::i18n::translate("ja", description);
        assert_ne!(translated, description, "no Japanese pattern for “{description}”");
    }
}

fn switched_off() -> Application {
    app::testing::with_module("import", false).create()
}

#[laravel::test(app = switched_off)]
async fn import_switched_off_serves_nothing(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.get("/admin/imports").acting_as(&admin).await.assert_not_found();

    Ok(())
}

/// CHECK-9: with publishing blocked on errors, an item whose checks find errors is imported as a draft.
#[laravel::test]
async fn import_items_with_errors_stay_drafts_where_publishing_is_blocked(app: Application) -> laravel::Result<()> {
    let folder = std::path::PathBuf::from(format!("target/checks-import-{}", std::process::id()));
    std::fs::create_dir_all(&folder)?;
    std::fs::write(
        folder.join("linked.md"),
        "---\ntitle: Linked\nstatus: published\ndescription: A page.\n---\n\nSee [](/pages/nowhere).\n",
    )?;
    std::fs::write(
        folder.join("fine.md"),
        "---\ntitle: Fine\nstatus: published\ndescription: A page.\n---\n\nAll good.\n",
    )?;

    let mut settings = (*app::support::settings::current().await?).clone();
    settings.block_publishing_with_errors = true;
    app::support::settings::save(&settings).await?;

    app.command(&format!("import:markdown {}", folder.display()))
        .await
        .assert_output_contains("“Linked” was imported as a draft: the content checks found errors.")
        .assert_exit_code(0);
    std::fs::remove_dir_all(&folder)?;

    assert_eq!(
        Page::first_where(Page::slug.eq("linked")).await?.unwrap().status,
        PageStatus::Draft
    );
    assert_eq!(
        Page::first_where(Page::slug.eq("fine")).await?.unwrap().status,
        PageStatus::Published
    );

    Ok(())
}

/// Uploads `WORDPRESS` as `user` and runs it, as Admin → Import does.
async fn import_as(app: &Application, user: &User) -> laravel::Result<ContentImport> {
    app.post("/admin/imports")
        .acting_as(user)
        .attach("file", Attachment::from_data(std::fs::read(WORDPRESS)?, "export.xml"))
        .await
        .assert_redirect();
    let import = ContentImport::query().order_by(ContentImport::id.desc()).first().await?.unwrap();
    app.post(format!("/admin/imports/{}/run", import.id))
        .acting_as(user)
        .await
        .assert_redirect();
    let import = ContentImport::find(import.id).await?.unwrap();
    app.job(RunImport { import: import.clone() }).await.assert_succeeded();

    Ok(ContentImport::find(import.id).await?.unwrap())
}

/// Someone who may import but not publish brings content in as their own drafts, and leaves what
/// an earlier import published as it is.
#[laravel::test]
async fn import_9_an_import_does_only_what_its_importer_may(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let _http = old_site();
    let writer = app::testing::staff_with(&[
        "admin.access",
        "import.content",
        "pages.view",
        "pages.create",
        "pages.edit",
        "posts.view",
        "posts.create",
        "posts.edit",
    ])
    .await?;

    import_as(&app, &writer).await?;
    let pages = Page::query().get().await?;
    assert_eq!(pages.len(), 4);
    assert!(pages.iter().all(|page| page.status == PageStatus::Draft));
    assert!(pages.iter().all(|page| page.author_id == Some(writer.id)));

    // An admin's run of the same export publishes; the writer's next run leaves those alone.
    let admin = User::factory().admin().with_two_factor().create().await?;
    import_as(&app, &admin).await?;
    let published = Page::query().filter(Page::status.eq(PageStatus::Published)).count().await?;
    assert!(published > 0);
    let before: Vec<_> = Page::query().order_by(Page::id).get().await?.into_iter().map(|page| (page.id, page.updated_at)).collect();
    let rerun = import_as(&app, &writer).await?;
    let after: Vec<_> = Page::query().order_by(Page::id).get().await?.into_iter().map(|page| (page.id, page.updated_at)).collect();
    assert_eq!(Page::query().filter(Page::status.eq(PageStatus::Published)).count().await?, published);
    assert!(rerun.summary.unwrap_or_default().contains("you may not"));
    assert_eq!(before, after, "what was published is left as it is");

    Ok(())
}

/// An import belongs to the site it was uploaded on.
#[laravel::test]
async fn import_10_another_sites_imports_are_out_of_reach(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let shop = create!(app::models::Site { key: "shop", name: "Shop", hosts: r#"["shop.test"]"# }).await?;
    let elsewhere = create!(ContentImport {
        site_id: shop.id,
        kind: "wordpress",
        file_name: "theirs.xml",
        path: "imports/theirs.xml",
        status: "pending",
        total: 1i32,
    })
    .await?;
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.get(format!("/admin/imports/{}", elsewhere.id))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.post(format!("/admin/imports/{}/run", elsewhere.id))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.get("/admin/imports")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("imports", |imports: Vec<serde_json::Value>| imports.is_empty());

    Ok(())
}
