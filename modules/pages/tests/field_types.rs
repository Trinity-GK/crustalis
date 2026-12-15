//! Phone, money, address and opening-hours fields on a content type: what they accept and how
//! they're kept, how the site shows them in its own country and time zone, "open now" across
//! midnight and on dates that differ, and a `LocalBusiness` for search engines.

use app::models::User;
use app::testing::set_module_setting;
use cms_module_pages::models::Page;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

async fn admin() -> laravel::Result<User> {
    User::factory().admin().with_two_factor().create().await
}

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn venue_type() -> Value {
    json!({
        "key": "venue",
        "singular": "Venue",
        "plural": "Venues",
        "prefix": "venues",
        "icon": "i-lucide-map-pin",
        "fields": [
            { "key": "phone", "label": "Phone", "kind": "phone" },
            { "key": "entry", "label": "Entry", "kind": "money" },
            { "key": "address", "label": "Address", "kind": "address" },
            { "key": "hours", "label": "Opening hours", "kind": "hours" },
        ],
    })
}

fn venue(fields: Value) -> Value {
    json!({ "title": "Harbour bar", "slug": "harbour-bar", "body": "Drinks by the water.", "status": "published", "fields": fields })
}

fn hours() -> Value {
    json!({
        "week": {
            "mon": [], "tue": [["12:00", "17:00"]], "wed": [["12:00", "17:00"]], "thu": [["12:00", "17:00"]],
            "fri": [["16:00", "02:00"]], "sat": [["16:00", "02:00"]], "sun": []
        },
        "exceptions": [{ "date": "2026-12-24", "hours": [] }, { "date": "2026-12-31", "hours": [["16:00", "00:00"]] }],
    })
}

fn field<'a>(fields: &'a [Value], key: &str) -> &'a Value {
    &fields.iter().find(|field| field["key"] == key).unwrap()["value"]
}

/// FIELDS-1: the four kinds are kept in one form whatever way they were typed, and the site shows
/// them for its own country: a local number, the address lines in the country's order.
#[laravel::test]
async fn fields_1_a_venue_is_kept_and_shown_for_the_sites_country(app: Application) -> laravel::Result<()> {
    // Published before every moment the test travels to, whatever today is.
    app.travel_to(at("2026-12-14T12:00:00Z"));
    set_module_setting("pages", "country", "NL").await?;
    set_module_setting("pages", "time_zone", "Europe/Amsterdam").await?;
    let admin = admin().await?;
    app.post("/admin/content-model").acting_as(&admin).json(venue_type()).await.assert_redirect();

    app.post("/admin/content/venue")
        .acting_as(&admin)
        .json(venue(json!({
            "phone": "020 123 4567",
            "entry": { "amount": "7,50", "currency": "eur" },
            "address": { "street": "Damrak 1", "postal_code": "1012 LG", "city": "Amsterdam", "country": "nl" },
            "hours": hours(),
        })))
        .await
        .assert_redirect_contains("/admin/content/venue/");

    let stored = Page::first_where(Page::slug.eq("harbour-bar")).await?.unwrap();
    let fields: Value = serde_json::from_str(stored.fields.as_deref().unwrap_or("{}"))?;
    assert_eq!(fields["phone"], "+31201234567");
    assert_eq!(fields["entry"], json!({ "amount": 750, "currency": "EUR" }));
    assert_eq!(
        fields["address"],
        json!({ "street": "Damrak 1", "postal_code": "1012 LG", "city": "Amsterdam", "country": "NL" })
    );
    assert_eq!(fields["hours"]["week"]["fri"], json!([["16:00", "02:00"]]));

    app.travel_to(at("2026-12-15T12:00:00Z"));
    app.get("/venues/harbour-bar").await.assert_inertia().satisfies(
        "typeFields",
        |fields: Vec<Value>| {
            field(&fields, "phone") == &json!({ "number": "+31201234567", "text": "020 123 4567" })
                && field(&fields, "entry") == &json!({ "amount": 750, "currency": "EUR", "digits": 2 })
                // The site's own country isn't spelled out.
                && field(&fields, "address") == &json!({ "lines": ["Damrak 1", "1012 LG Amsterdam"], "country": null, "lat": null, "lng": null })
        },
    );

    // An assistant changes them through the content tools, and a revision puts them back.
    let call = |name: &'static str, args: Value| {
        let admin = admin.clone();
        async move { app::tools::call(&admin, &laravel::config(), true, name, args).await.unwrap() }
    };
    let item = call("content_get", json!({ "id": stored.id })).await;
    assert_eq!(item["fields"]["entry"], json!({ "amount": 750, "currency": "EUR" }));
    call(
        "content_update",
        json!({ "id": stored.id, "fields": { "phone": "+81 3-1234-5678", "entry": { "amount": "9", "currency": "EUR" } } }),
    )
    .await;
    let fields: Value = serde_json::from_str(Page::find(stored.id).await?.unwrap().fields.as_deref().unwrap())?;
    assert_eq!(fields["phone"], "+81312345678");
    assert_eq!(fields["entry"]["amount"], 900);
    let history = call("content_revisions", json!({ "id": stored.id })).await;
    let revision = history["revisions"][0]["revision_id"].clone();
    call("content_restore", json!({ "id": stored.id, "revision_id": revision })).await;
    let fields: Value = serde_json::from_str(Page::find(stored.id).await?.unwrap().fields.as_deref().unwrap())?;
    assert_eq!(fields["phone"], "+31201234567");
    assert_eq!(fields["entry"]["amount"], 750);

    // A site in another country gets the number to dial from abroad, and the address's country.
    set_module_setting("pages", "country", "DE").await?;
    app.get("/venues/harbour-bar").await.assert_inertia().satisfies(
        "typeFields",
        |fields: Vec<Value>| {
            field(&fields, "phone")["text"] == "+31 20 123 4567" && field(&fields, "address")["country"] == "NL"
        },
    );
    Ok(())
}

/// FIELDS-2: numbers, amounts, addresses and hours that can't be right are refused, each with its
/// own message; a number without a country code needs the site's country.
#[laravel::test]
async fn fields_2_values_that_cant_be_right_are_refused(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    app.post("/admin/content-model").acting_as(&admin).json(venue_type()).await.assert_redirect();
    let refused = |fields: Value, key: &'static str| {
        let app = &app;
        let admin = &admin;
        async move {
            app.post("/admin/content/venue")
                .acting_as(admin)
                .json(venue(fields))
                .await
                .assert_invalid(&[key]);
        }
    };

    // No site country yet: a local number can't be read.
    refused(json!({ "phone": "020 123 4567" }), "fields.phone").await;
    refused(json!({ "phone": "+31 20 12" }), "fields.phone").await;
    refused(json!({ "entry": { "amount": "7.50", "currency": "XXX" } }), "fields.entry").await;
    refused(json!({ "entry": { "amount": "7.505", "currency": "EUR" } }), "fields.entry").await;
    refused(json!({ "entry": { "amount": 7.5, "currency": "EUR" } }), "fields.entry").await;
    refused(json!({ "address": { "city": "Amsterdam", "country": "Holland" } }), "fields.address").await;
    refused(json!({ "address": { "city": "Amster\ndam" } }), "fields.address").await;
    refused(json!({ "hours": { "week": { "mon": [["09:00", "17:00"], ["16:00", "18:00"]] } } }), "fields.hours").await;
    refused(json!({ "hours": { "week": { "mon": [["25:00", "26:00"]] } } }), "fields.hours").await;
    refused(json!({ "hours": { "exceptions": [{ "date": "2026-02-30", "hours": [] }] } }), "fields.hours").await;

    // Left empty, they're simply not there.
    app.post("/admin/content/venue")
        .acting_as(&admin)
        .json(venue(json!({ "phone": "", "entry": { "amount": "", "currency": "" }, "address": null, "hours": null })))
        .await
        .assert_redirect_contains("/admin/content/venue/");
    Ok(())
}

/// FIELDS-3: "open now" is worked out in the site's time zone: times past midnight belong to the
/// day they start on, and a date that differs replaces its weekday.
#[laravel::test]
async fn fields_3_open_now_follows_the_sites_clock(app: Application) -> laravel::Result<()> {
    // Published before every moment the test travels to, whatever today is.
    app.travel_to(at("2026-12-14T12:00:00Z"));
    set_module_setting("pages", "time_zone", "Europe/Amsterdam").await?;
    let admin = admin().await?;
    app.post("/admin/content-model").acting_as(&admin).json(venue_type()).await.assert_redirect();
    app.post("/admin/content/venue")
        .acting_as(&admin)
        .json(venue(json!({ "hours": hours() })))
        .await
        .assert_redirect_contains("/admin/content/venue/");

    let status = |when: &str, open: bool, changes: &'static str| {
        app.travel_to(at(when));
        let app = &app;
        async move {
            app.get("/venues/harbour-bar").await.assert_inertia().satisfies(
                "typeFields",
                move |fields: Vec<Value>| {
                    let hours = field(&fields, "hours");
                    hours["open"] == open && hours["changes"] == changes
                },
            );
        }
    };

    // Friday 18 December, 23:30 in Amsterdam: open since 16:00, until 02:00 on Saturday.
    status("2026-12-18T22:30:00Z", true, "2026-12-19T02:00").await;
    // Saturday 01:30: still Friday's evening.
    status("2026-12-19T00:30:00Z", true, "2026-12-19T02:00").await;
    // Saturday 03:00: closed until Saturday's 16:00.
    status("2026-12-19T02:00:00Z", false, "2026-12-19T16:00").await;
    // Monday 21 December is closed; Tuesday opens at noon.
    status("2026-12-21T10:00:00Z", false, "2026-12-22T12:00").await;
    // Thursday 24 December would be 12:00 to 17:00, but that date is closed: next is Friday 16:00.
    status("2026-12-24T12:00:00Z", false, "2026-12-25T16:00").await;
    // Thursday 31 December opens at 16:00 instead, until midnight.
    status("2026-12-31T16:00:00Z", true, "2027-01-01T00:00").await;
    Ok(())
}

/// FIELDS-4: an item with opening hours is a `LocalBusiness` to search engines, with its hours,
/// address and phone; values are shared by its translations.
#[laravel::test]
async fn fields_4_a_venue_is_a_local_business_in_every_language(app: Application) -> laravel::Result<()> {
    // Published before every moment the test travels to, whatever today is.
    app.travel_to(at("2026-12-14T12:00:00Z"));
    set_module_setting("pages", "country", "NL").await?;
    let admin = admin().await?;
    app.post("/admin/content-model").acting_as(&admin).json(venue_type()).await.assert_redirect();
    app.post("/admin/content/venue")
        .acting_as(&admin)
        .json(venue(json!({
            "phone": "+31 20 123 4567",
            "address": { "street": "Damrak 1", "postal_code": "1012 LG", "city": "Amsterdam" },
            "hours": hours(),
        })))
        .await
        .assert_redirect_contains("/admin/content/venue/");

    app.travel_to(at("2026-12-15T12:00:00Z"));
    let response = app.get("/venues/harbour-bar").await;
    response.assert_head().schema("LocalBusiness");
    let page = response.text();
    assert!(page.contains(r#""telephone":"+31201234567""#), "the phone");
    assert!(page.contains(r#""addressCountry":"NL""#), "the site's country when the address has none");
    assert!(page.contains(r#""closes":"02:00""#), "past midnight");
    assert!(page.contains(r#""validFrom":"2026-12-24""#), "a closed date");

    let item = Page::first_where(Page::slug.eq("harbour-bar")).await?.unwrap();
    app.put(format!("/admin/pages/{}/translations/ja", item.id))
        .acting_as(&admin)
        .json(json!({ "title": "港のバー", "slug": "minato", "body": "水辺の飲み物。" }))
        .await
        .assert_redirect();
    app.get("/ja/venues/minato").await.assert_inertia().satisfies(
        "typeFields",
        |fields: Vec<Value>| field(&fields, "phone")["number"] == "+31201234567",
    );

    // No hours, no business.
    create!(Page::factory().published() { title: "About", slug: "about" }).await?;
    assert!(!app.get("/about").await.text().contains("LocalBusiness"));
    Ok(())
}
