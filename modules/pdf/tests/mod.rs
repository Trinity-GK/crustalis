//! PDF: printable pages of chosen types, kept until they change, and templates staff change in the
//! admin, previewed and kept as versions.

use std::io::Cursor;

use app::models::{AuditLog, User};
use cms_module_media::models::Media;
use app::testing::{set_module_setting, staff_with};
use cms_module_pages::models::Page;
use cms_module_pdf::templates::{Template, Version};
use cms_module_pdf::{Starter, render};
use laravel::model::{create, update};
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const BODY: &str = "## Starters\n\n| Dish | Price |\n|:--|--:|\n| Soup | €6.50 |\n\n![A bowl of soup](/storage/media/01soup/large.png)\n";

async fn menu() -> laravel::Result<Page> {
    create!(Page::factory().published() {
        title: "Lunch menu",
        slug: "lunch-menu",
        body: BODY,
    })
    .await
}

async fn soup_picture(disk: &storage::FakeDisk) -> laravel::Result<Media> {
    let mut png = Vec::new();
    image::DynamicImage::new_rgb8(40, 20)
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let media = create!(Media {
        disk: "public",
        directory: "01soup",
        original_name: "soup.png",
        mime: "image/png",
        size: png.len() as i64,
        width: 40,
        height: 20,
    })
    .await?;
    disk.put(&media.path("large"), png).await?;
    Ok(media)
}

fn is_pdf(bytes: &[u8]) -> bool {
    bytes.starts_with(b"%PDF-")
}

#[laravel::test]
async fn pdf_1_a_page_of_a_chosen_type_becomes_a_pdf_kept_until_it_changes(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    soup_picture(&disk).await?;
    let mut page = menu().await?;

    // Not a chosen type yet: no link, no PDF.
    app.get("/pages/lunch-menu")
        .await
        .assert_inertia()
        .missing("sections.pdf");
    app.get(format!("/pdf/pages/{}", page.id)).await.assert_not_found();

    set_module_setting("pdf", "types", "page, menu").await?;
    app.get("/pages/lunch-menu")
        .await
        .assert_inertia()
        .equals("sections.pdf.url", format!("/pdf/pages/{}", page.id));

    let first = app.get(format!("/pdf/pages/{}", page.id)).await;
    first
        .assert_ok()
        .assert_header("content-type", "application/pdf")
        .assert_header_contains("content-disposition", "lunch-menu.pdf");
    let first = first.text();
    assert!(is_pdf(first.as_bytes()));

    let kept: Vec<String> = disk.all_files("pdf").try_collect().await?;
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert!(kept[0].starts_with(&format!("pdf/pages/{}/", page.id)), "{kept:?}");

    // Asked again, it's the kept file.
    let again = app.get(format!("/pdf/pages/{}", page.id)).await;
    assert_eq!(again.text(), first);

    // Saving the page makes the next request build a new one, in place of the old.
    update!(page { body: format!("{BODY}\nNow with bread.\n") }).await?;
    let changed = app.get(format!("/pdf/pages/{}", page.id)).await.text();
    assert!(is_pdf(changed.as_bytes()));
    assert_ne!(changed, first);
    let kept_now: Vec<String> = disk.all_files("pdf").try_collect().await?;
    assert_eq!(kept_now.len(), 1, "{kept_now:?}");
    assert_ne!(kept_now, kept);

    Ok(())
}

#[laravel::test]
async fn pdf_2_drafts_and_types_not_chosen_have_no_pdf(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    set_module_setting("pdf", "types", "menu").await?;
    let page = menu().await?;
    let draft = create!(Page::factory() { slug: "draft", body: "Not yet." }).await?;
    set_module_setting("pdf", "types", "page").await?;

    app.get(format!("/pdf/pages/{}", draft.id)).await.assert_not_found();
    app.get(format!("/pdf/pages/{}", page.id)).await.assert_ok();
    app.get("/pdf/pages/999999").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn pdf_3_staff_change_a_template_and_go_back(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let manager = staff_with(&["admin.access", "pdf.manage"]).await?;
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.get("/admin/pdf").await.assert_redirect_to("/login");
    app.get("/admin/pdf").acting_as(&editor).await.assert_forbidden();
    app.get("/admin/pdf")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .component("admin/pdf/Index")
        .equals("templates.0.key", "page")
        .equals("templates.0.changedAt", Value::Null);

    // The preview draws the markup as typed, and says what's wrong with broken markup.
    let preview = app
        .post("/admin/pdf/previews")
        .json(json!({ "template": "page", "source": "= Hello" }))
        .acting_as(&manager)
        .await;
    preview.assert_ok();
    let preview: Value = preview.json();
    assert!(preview["pages"][0].as_str().unwrap().starts_with("data:image/png;base64,"));
    assert_eq!(preview["problem"], Value::Null);
    let broken: Value = app
        .post("/admin/pdf/previews")
        .json(json!({ "template": "page", "source": "#nonsense(" }))
        .acting_as(&manager)
        .await
        .json();
    assert_eq!(broken["pages"], json!([]));
    assert!(broken["problem"].as_str().unwrap().starts_with("Line 1:"), "{broken}");

    // Broken markup isn't saved.
    app.put("/admin/pdf/templates/page")
        .acting_as(&manager)
        .json(json!({ "source": "#nonsense(" }))
        .await
        .assert_invalid(&["source"]);
    assert_eq!(Version::query().count().await?, 0);

    let source = "#import \"site.typ\": *\n#let data = json(\"data.json\")\n#show: base.with(title: data.title)\n= #data.title\n#include \"body.typ\"";
    app.put("/admin/pdf/templates/page")
        .acting_as(&manager)
        .json(json!({ "source": source, "note": "Shorter" }))
        .await
        .assert_redirect_to("/admin/pdf/templates/page/edit");
    let template = Template::query().first().await?.unwrap();
    let saved = template.latest().await?.unwrap();
    assert_eq!(saved.source, source);
    assert_eq!(saved.note, "Shorter");
    assert!(AuditLog::query().filter(AuditLog::event.eq("pdf.template_saved")).exists().await?);

    app.get("/admin/pdf/templates/page/edit")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .component("admin/pdf/Edit")
        .equals("source", source)
        .equals("versions.0.note", "Shorter");
    app.get("/admin/pdf/templates/page/sample")
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_header("content-type", "application/pdf");

    // Back to the module's own: saved as the newest version, so nothing is lost.
    app.post("/admin/pdf/templates/page/restorations")
        .acting_as(&manager)
        .json(json!({ "version": null }))
        .await
        .assert_redirect_to("/admin/pdf/templates/page/edit");
    let restored = template.latest().await?.unwrap();
    assert_eq!(restored.source, cms_module_pdf::pages::PAGE.source);
    assert_eq!(Version::query().count().await?, 2);

    app.get("/admin/pdf/templates/nothing/edit").acting_as(&manager).await.assert_not_found();

    Ok(())
}

fn receipt_sample() -> Value {
    json!({ "number": "R-1" })
}

const RECEIPT: Starter = Starter {
    key: "receipt",
    name: "Receipt",
    description: "A test template.",
    source: "#import \"site.typ\": *\n#let data = json(\"data.json\")\n#show: base.with(title: \"Receipt\")\nReceipt #data.number for #site-name\n",
    sample: receipt_sample,
    sample_markdown: "",
};

#[laravel::test]
async fn pdf_4_modules_render_their_own_templates(_app: Application) -> laravel::Result<()> {
    let pdf = render(&RECEIPT, &json!({ "number": "R-42" })).await?;
    assert!(is_pdf(&pdf));

    let broken = Starter {
        source: "#panic(\"no\")",
        ..RECEIPT
    };
    assert!(render(&broken, &json!({})).await.is_err());

    Ok(())
}
