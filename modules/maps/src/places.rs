//! Places: the live items of a type with a location (for map blocks, `/maps/places.json`), and the
//! address search staff use in the editor (`/admin/maps/places`).

use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};
use ts_rs::TS;

use cms_kernel::support::i18n;
use cms_module_pages::models::{LocalizedPage, Page, PageTranslation};
use cms_module_pages::support::content_types::{self, FieldKind};
use cms_module_pages::support::{local, postal};

use crate::geocoder;

/// One place on a map, with the item it belongs to when it has one.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, rename = "MapMarker")]
pub struct Marker {
    pub name: String,
    pub address: Option<String>,
    pub lat: f64,
    pub lng: f64,
    pub url: Option<String>,
}

/// Up to this many items on one map.
const MOST: usize = 500;

#[laravel::query]
pub struct PlacesQuery {
    /// A content type's key, such as `shop`.
    r#type: Option<String>,
}

/// `/maps/places.json?type=shop`: every live item of the type at its place (its first location
/// field, or else its first address field that's been put on the map), in the visitor's language,
/// for the map block's script.
pub async fn index(request: Request) -> laravel::Result<Response> {
    let query: PlacesQuery = request.query().await?;
    let places = match query.r#type.as_deref() {
        Some(key) => of_type(key, &i18n::current()).await?,
        None => Vec::new(),
    };
    Ok(Json(json!({ "places": places }))
        .into_response()
        .with_header("cache-control", "public, max-age=300"))
}

pub async fn of_type(key: &str, locale: &str) -> laravel::Result<Vec<Marker>> {
    let Some(kind) = content_types::find(key).filter(|kind| content_types::is_served(kind)) else {
        return Ok(Vec::new());
    };
    // A place, or else an address that's been put on the map.
    let field = kind
        .fields
        .iter()
        .find(|field| field.kind == FieldKind::Location)
        .or_else(|| kind.fields.iter().find(|field| field.kind == FieldKind::Address));
    let Some(field) = field else {
        return Ok(Vec::new());
    };
    let local = local::local().await?;
    let pages = Page::live()
        .filter(Page::content_type.eq(kind.key))
        .order_by(Page::title.asc())
        .limit(MOST as u64)
        .get()
        .await?;
    let ids: Vec<u64> = pages.iter().map(|page| page.id).collect();
    let translations = PageTranslation::query()
        .filter(PageTranslation::locale.eq(locale) & PageTranslation::page_id.is_in(ids))
        .get()
        .await?;
    Ok(pages
        .into_iter()
        .filter_map(|page| {
            let value = kind.values(&page).get(field.key)?.clone();
            let (place, address) = match field.kind {
                FieldKind::Address => {
                    let lines = postal::shown(&value, &local)?["lines"]
                        .as_array()?
                        .iter()
                        .filter_map(|line| line.as_str().map(str::to_owned))
                        .collect::<Vec<_>>();
                    (value, Some(lines.join(", ")).filter(|text| !text.is_empty()))
                }
                _ => {
                    let place = content_types::location(&value).ok()??;
                    let address = text(&place, "address").or_else(|| text(&place, "name"));
                    (place, address)
                }
            };
            let shown = LocalizedPage::best(page, &translations, locale);
            Some(Marker {
                name: shown.page.title.clone(),
                address,
                lat: place["lat"].as_f64()?,
                lng: place["lng"].as_f64()?,
                url: Some(shown.url),
            })
        })
        .collect())
}

fn text(place: &Value, key: &str) -> Option<String> {
    place[key].as_str().map(str::to_owned)
}

#[laravel::query]
pub struct SearchQuery {
    q: Option<String>,
}

/// `/admin/maps/places?q=…`: places for an address typed in the editor, found on the server.
pub async fn search(request: Request) -> laravel::Result<Json<Value>> {
    let query: SearchQuery = request.query().await?;
    let settings = cms_kernel::modules::settings::of("maps".to_owned()).await?;
    let places = geocoder::search(&settings, query.q.as_deref().unwrap_or_default(), &i18n::current()).await?;
    Ok(Json(json!({ "places": places })))
}
