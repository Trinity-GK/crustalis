//! QR codes: short addresses that follow a page wherever it moves, tagged as their own campaign,
//! made and downloaded by the page's editors, and a `qr` block for any link.

use app::models::{AuditLog, User};
use app::testing::staff_with;
use cms_module_pages::models::{Page, PageStatus};
use cms_module_pages::support::markdown::to_safe_html;
use cms_module_qr_codes::codes::QrCode;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

async fn menu() -> laravel::Result<Page> {
    create!(Page::factory().published() {
        title: "Lunch menu",
        slug: "lunch-menu",
    })
    .await
}

async fn make(app: &Application, editor: &User, page: &Page, campaign: &str) -> laravel::Result<QrCode> {
    app.post("/admin/qr-codes")
        .acting_as(editor)
        .json(json!({ "page_id": page.id, "campaign": campaign, "locale": "" }))
        .await
        .assert_redirect();
    Ok(QrCode::query().order_by(QrCode::id.desc()).first().await?.expect("a code was made"))
}

#[laravel::test]
async fn qr_codes_1_a_code_follows_its_page_and_counts_as_a_campaign(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let mut page = menu().await?;

    let code = make(&app, &editor, &page, "").await?;
    assert_eq!(code.code.len(), 7);
    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("panels.qr_codes.codes.0.code", code.code.as_str())
        .equals("panels.qr_codes.codes.0.campaign", format!("qr-{}", code.code))
        .equals("panels.qr_codes.live", true);

    let tags = format!("?utm_source=qr&utm_medium=print&utm_campaign=qr-{}", code.code);
    app.get(format!("/q/{}", code.code))
        .await
        .assert_redirect_contains(&format!("/pages/lunch-menu{tags}"));

    // Renamed, the printed code leads to the new address.
    update!(page { slug: "menu" }).await?;
    app.get(format!("/q/{}", code.code))
        .await
        .assert_redirect_contains(&format!("/pages/menu{tags}"));
    app.get(format!("/q/{}", code.code.to_uppercase()))
        .await
        .assert_redirect_contains("/pages/menu?");

    let flyer = make(&app, &editor, &page, "Spring flyer").await?;
    app.get(format!("/q/{}", flyer.code))
        .await
        .assert_redirect_contains("utm_campaign=Spring%20flyer");

    // A draft leads nowhere, nor does a code that doesn't exist.
    update!(page { status: PageStatus::Draft }).await?;
    app.get(format!("/q/{}", code.code)).await.assert_not_found();
    app.get("/q/nothere").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn qr_codes_2_editors_download_codes_and_managers_see_them_all(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let outsider = staff_with(&["admin.access"]).await?;
    let manager = staff_with(&["admin.access", "qr_codes.manage"]).await?;
    let page = menu().await?;

    app.post("/admin/qr-codes")
        .acting_as(&outsider)
        .json(json!({ "page_id": page.id }))
        .await
        .assert_forbidden();
    app.post("/admin/qr-codes")
        .acting_as(&editor)
        .json(json!({ "page_id": page.id, "campaign": "a&b" }))
        .await
        .assert_invalid(&["campaign"]);
    let code = make(&app, &editor, &page, "Spring").await?;
    assert!(AuditLog::query().filter(AuditLog::event.eq("qr_code.created")).exists().await?);

    let svg = app
        .get(format!("/admin/qr-codes/{}/image?format=svg", code.id))
        .acting_as(&editor)
        .await;
    svg.assert_ok()
        .assert_header("content-type", "image/svg+xml")
        .assert_header_contains("content-disposition", &format!("qr-{}.svg", code.code));
    assert!(svg.text().starts_with("<svg"));
    app.get(format!("/admin/qr-codes/{}/image?format=png", code.id))
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");
    app.get(format!("/admin/qr-codes/{}/image", code.id))
        .acting_as(&outsider)
        .await
        .assert_forbidden();

    app.get("/admin/qr-codes").acting_as(&editor).await.assert_forbidden();
    app.get("/admin/qr-codes")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("codes.0.pageTitle", "Lunch menu")
        .equals("codes.0.campaign", "Spring");

    app.delete(format!("/admin/qr-codes/{}", code.id))
        .acting_as(&manager)
        .await
        .assert_redirect();
    assert!(QrCode::query().filter(QrCode::id.eq(code.id)).first().await?.is_none());
    assert!(AuditLog::query().filter(AuditLog::event.eq("qr_code.deleted")).exists().await?);
    app.get(format!("/q/{}", code.code)).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn qr_codes_3_the_block_draws_only_links_the_site_signed(app: Application) -> laravel::Result<()> {
    let html = to_safe_html("```qr\nlink: /pages/menu\ncaption: Scan for <b>today</b>\n```");
    assert!(html.contains(r#"class="qr_codes-image""#), "{html}");
    assert!(html.contains("<figcaption>Scan for &lt;b&gt;today&lt;/b&gt;</figcaption>"), "{html}");
    let start = html.find("/qr.svg?").expect("the block links its picture");
    let src = html[start..html[start..].find('"').map(|end| start + end).unwrap()].replace("&amp;", "&");

    let picture = app.get(&src).await;
    picture.assert_ok().assert_header("content-type", "image/svg+xml");
    assert!(picture.text().starts_with("<svg"));

    let forged = src.replace("pages%2Fmenu", "pages%2Fother");
    app.get(&forged).await.assert_forbidden();
    app.get("/qr.svg?to=https%3A%2F%2Fexample.com&k=00").await.assert_forbidden();

    assert!(!to_safe_html("```qr\nlink: javascript:alert(1)\n```").contains("qr.svg"));

    Ok(())
}
