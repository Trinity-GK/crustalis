//! Maps: a location field on any content type, the `map` block, places for it, address search on
//! the server (cached and polite to Nominatim), and tile hosts in the content security policy only
//! when they're used.

use app::models::User;
use app::testing::{set_module_setting, staff_with, with_module};
use cms_module_pages::models::Page;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin() -> laravel::Result<User> {
    User::factory().admin().with_two_factor().create().await
}

fn shop_type() -> serde_json::Value {
    json!({
        "key": "shop",
        "singular": "Shop",
        "plural": "Shops",
        "prefix": "shops",
        "icon": "i-lucide-shopping-bag",
        "fields": [{ "key": "place", "label": "Where", "kind": "location" }],
    })
}

fn shop(slug: &str, place: serde_json::Value) -> serde_json::Value {
    json!({ "title": "Harbour shop", "slug": slug, "body": "Fresh bread.", "status": "published", "fields": { "place": place } })
}

/// MAPS-1: an editor puts a shop on the map; the shop's page shows the place, and a `map` block for
/// shops lists it, as text first.
#[laravel::test]
async fn maps_1_a_shops_place_reaches_its_page_and_the_map_block(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    app.post("/admin/content-model").acting_as(&admin).json(shop_type()).await.assert_redirect();

    for wrong in [json!({ "lat": 95, "lng": 4 }), json!({ "lat": 52.1 }), json!("Damrak 1")] {
        app.post("/admin/content/shop")
            .acting_as(&admin)
            .json(shop("harbour", wrong))
            .await
            .assert_invalid(&["fields.place"]);
    }
    app.post("/admin/content/shop")
        .acting_as(&admin)
        .json(shop(
            "harbour",
            json!({ "name": " Harbour shop ", "address": "Damrak 1, Amsterdam", "lat": "52.3731234567", "lng": 4.8926 }),
        ))
        .await
        .assert_redirect_contains("/admin/content/shop/");

    let stored = Page::first_where(Page::slug.eq("harbour")).await?.unwrap();
    let fields: serde_json::Value = serde_json::from_str(stored.fields.as_deref().unwrap_or("{}"))?;
    assert_eq!(
        fields["place"],
        json!({ "name": "Harbour shop", "address": "Damrak 1, Amsterdam", "lat": 52.373123, "lng": 4.8926 })
    );

    app.get("/shops/harbour").await.assert_inertia().satisfies(
        "typeFields",
        |fields: Vec<serde_json::Value>| {
            fields
                .iter()
                .any(|field| field["kind"] == "location" && field["value"]["address"] == "Damrak 1, Amsterdam")
        },
    );
    app.get("/maps/places.json?type=shop")
        .await
        .assert_ok()
        .assert_json_path("places.0.name", "Harbour shop")
        .assert_json_path("places.0.address", "Damrak 1, Amsterdam")
        .assert_json_path("places.0.lat", 52.373123)
        .assert_json_path("places.0.url", "/shops/harbour");
    // Types without a place, and unknown ones, have nothing to show.
    app.get("/maps/places.json?type=post").await.assert_json_path("places", json!([]));
    app.get("/maps/places.json?type=nothing").await.assert_json_path("places", json!([]));

    create!(Page::factory().published() {
        slug: "find-us",
        body: "```map\nplace: Head office | 52.37, 4.89 | Dam <b>1</b>\ntype: shop\n```",
    })
    .await?;
    app.get("/pages/find-us").await.assert_inertia().satisfies("bodyHtml", |html: String| {
        html.contains(r#"class="maps-map""#)
            && html.contains(r#"data-maps-type="shop""#)
            && html.contains("<li><strong>Head office</strong><br>Dam &lt;b&gt;1&lt;/b&gt;</li>")
            && !html.contains("<b>")
    });

    Ok(())
}

/// MAPS-2: staff find a place by its address. The server asks Nominatim, once a second at most,
/// naming the site and not a person, and keeps the answer, so the same search asks only once.
#[laravel::test]
async fn maps_2_staff_search_addresses_on_the_server(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "nominatim.openstreetmap.org/*",
        json!([{ "name": "Rijksmuseum", "display_name": "Rijksmuseum, Museumstraat 1, Amsterdam", "lat": "52.3600", "lon": "4.8852" }]),
    );
    let editor = staff_with(&["admin.access"]).await?;

    for _ in 0..2 {
        app.get("/admin/maps/places?q=Museumstraat%201")
            .acting_as(&editor)
            .await
            .assert_ok()
            .assert_json_path("places.0.name", "Rijksmuseum")
            .assert_json_path("places.0.lat", 52.36)
            .assert_json_path("places.0.lng", 4.8852);
    }
    http.assert_sent_count(1);
    http.assert_sent(|request| {
        request.url().starts_with("https://nominatim.openstreetmap.org/search?")
            && request.url().contains("Museumstraat")
            && request.header("user-agent").is_some_and(|agent| agent.contains("(+http"))
    });

    // Too short to search, and not for visitors.
    app.get("/admin/maps/places?q=ab").acting_as(&editor).await.assert_json_path("places", json!([]));
    app.get("/admin/maps/places?q=Museumstraat").await.assert_redirect_to("/login");
    let customer = User::factory().create().await?;
    app.get("/admin/maps/places?q=Museumstraat").acting_as(&customer).await.assert_forbidden();
    http.assert_sent_count(1);

    Ok(())
}

/// MAPS-3: staff can choose Photon or switch the search off.
#[laravel::test]
async fn maps_3_photon_or_no_search(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "photon.komoot.io/*",
        json!({ "features": [{
            "geometry": { "coordinates": [13.3777, 52.5163] },
            "properties": { "name": "Brandenburger Tor", "street": "Pariser Platz", "housenumber": "1", "city": "Berlin", "country": "Germany" },
        }] }),
    );
    let editor = staff_with(&["admin.access"]).await?;

    set_module_setting("maps", "geocoder", "photon").await?;
    app.get("/admin/maps/places?q=Pariser%20Platz")
        .acting_as(&editor)
        .await
        .assert_json_path("places.0.name", "Brandenburger Tor")
        .assert_json_path("places.0.address", "Pariser Platz 1, Berlin, Germany")
        .assert_json_path("places.0.lat", 52.5163);

    set_module_setting("maps", "geocoder", "off").await?;
    app.get("/admin/maps/places?q=Somewhere%20else")
        .acting_as(&editor)
        .await
        .assert_json_path("places", json!([]));
    http.assert_sent_count(1);

    Ok(())
}

/// MAPS-4: the tile host is in the content security policy and the shared props only when it's
/// used; a map file on the site needs no outside host at all.
#[laravel::test(app = production_mode)]
async fn maps_4_tile_hosts_are_allowed_only_when_chosen(app: Application) -> laravel::Result<()> {
    let response = app.get("/").await;
    let policy = response.header("content-security-policy").unwrap_or_default().to_owned();
    assert!(policy.contains("https://tiles.openfreemap.org"), "{policy}");
    response
        .assert_inertia()
        .equals("modules.maps.source", "openfreemap")
        .equals("modules.maps.askFirst", false);

    set_module_setting("maps", "tiles", "self_hosted").await?;
    set_module_setting("maps", "file", "/storage/maps/city.pmtiles").await?;
    let response = app.get("/").await;
    let policy = response.header("content-security-policy").unwrap_or_default().to_owned();
    assert!(!policy.contains("openfreemap"), "{policy}");
    response
        .assert_inertia()
        .equals("modules.maps.source", "self_hosted")
        .equals("modules.maps.file", "/storage/maps/city.pmtiles");

    Ok(())
}

/// MAPS-5: switched off, nothing is served and nothing is allowed.
#[laravel::test(app = maps_off)]
async fn maps_5_switched_off_nothing_is_served(app: Application) -> laravel::Result<()> {
    let editor = staff_with(&["admin.access"]).await?;

    let response = app.get("/").await;
    let policy = response.header("content-security-policy").unwrap_or_default().to_owned();
    assert!(!policy.contains("openfreemap"), "{policy}");
    response
        .assert_inertia()
        .satisfies("modules", |modules: serde_json::Value| modules.get("maps").is_none());
    app.get("/maps/places.json?type=shop").await.assert_not_found();
    app.get("/admin/maps/places?q=Museumstraat").acting_as(&editor).await.assert_not_found();

    Ok(())
}

/// The policy is sent only when not debugging.
fn production_mode() -> Application {
    app::testing::configure().with_env("APP_DEBUG", "false").create()
}

fn maps_off() -> Application {
    with_module("maps", false).with_env("APP_DEBUG", "false").create()
}

/// MAPS-6: an address field that's been put on the map shows its venue in a `map` block for the
/// type, with the address as the marker's text; one that hasn't isn't on the map.
#[laravel::test]
async fn maps_6_addresses_on_the_map_reach_the_map_block(app: Application) -> laravel::Result<()> {
    set_module_setting("pages", "country", "NL").await?;
    let admin = admin().await?;
    app.post("/admin/content-model")
        .acting_as(&admin)
        .json(json!({
            "key": "venue",
            "singular": "Venue",
            "plural": "Venues",
            "prefix": "venues",
            "icon": "i-lucide-map-pin",
            "fields": [{ "key": "address", "label": "Address", "kind": "address" }],
        }))
        .await
        .assert_redirect();
    let venue = |slug: &str, address: serde_json::Value| {
        json!({ "title": slug, "slug": slug, "body": "A venue.", "status": "published", "fields": { "address": address } })
    };
    for (slug, address) in [
        ("placed", json!({ "street": "Damrak 1", "postal_code": "1012 LG", "city": "Amsterdam", "lat": 52.3731, "lng": 4.8926 })),
        ("unplaced", json!({ "street": "Coolsingel 40", "city": "Rotterdam" })),
    ] {
        app.post("/admin/content/venue")
            .acting_as(&admin)
            .json(venue(slug, address))
            .await
            .assert_redirect_contains("/admin/content/venue/");
    }
    app.post("/admin/content/venue")
        .acting_as(&admin)
        .json(venue("off-the-map", json!({ "city": "Amsterdam", "lat": 95, "lng": 4 })))
        .await
        .assert_invalid(&["fields.address"]);

    app.get("/maps/places.json?type=venue")
        .await
        .assert_ok()
        .assert_json_path("places.0.name", "placed")
        .assert_json_path("places.0.address", "Damrak 1, 1012 LG Amsterdam")
        .assert_json_path("places.0.lat", 52.3731)
        .assert_json_path("places.0.url", "/venues/placed")
        .assert_json_count_at("places", 1);
    Ok(())
}
