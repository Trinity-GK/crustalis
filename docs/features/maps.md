# Maps

The `maps` module puts places on a map. It works like Leaflet or MapLibre with the Google Maps loader, without a key or tracking by default. It adds three things:

- a **location field** for content types, picked on a map or found by typing an address
- a **`map` block**, for one place or every item of a type, such as a store locator
- **address search** on the server, so visitors' browsers never talk to a geocoder

Every map has a text list of its places beside it, so the map is never the only way to see them.

## A location field

A content type gets places with the `Location` field kind: in code, `Field::new("place", "Where", FieldKind::Location)`, or **Place on a map** under **Admin → Content model**. The value is stored as `{"lat": 52.373123, "lng": 4.8926, "name": "…", "address": "…"}`. The coordinates are rounded to six decimals (about 10 cm), the name can be up to 200 characters and the address up to 300. A place needs both coordinates, in range ([Content types](../content-types.md)).

In the editor the field has:

- **Find an address**, which looks the address up on the server and offers up to five places
- a **map**: click it or drag the pin to move the place
- inputs for the name, address, latitude and longitude, typed by hand when needed

On the item's page the place shows as its name and address, with a map beside it once it scrolls into view.

**Addresses** go on the map too. A [postal address field](content-types.md#phone-numbers-money-addresses-and-opening-hours) gets **Put it on the map** in the editor, which looks the address up the same way and drops a pin that can be dragged; **Take it off the map** removes it. Its page then shows a map beside the address, and a `map` block for its type lists it when the type has no location field.

Without the module the field still works: the editor has the four inputs and the site shows the name and address. The pages module asks modules for a field's input and view through `resources/js/<bundle>/fields/<kind>.vue` ([Modules](../modules.md#field-inputs-and-views)).

## The map block

In the visual editor, **Map** adds a block like this:

````markdown
```map
place: Our shop | 52.3731, 4.8926 | Damrak 1, Amsterdam
place: Warehouse | 52.3889, 4.8417
type: shop
zoom: 14
```
````

| Line | |
| --- | --- |
| `place:` | A place: a name, then `latitude, longitude`, then an address if it has one, separated by `\|`. Up to 100. |
| `type:` | A content type's key: every live item of that type with a place is on the map, linked to its page (up to 500). |
| `zoom:` | How close the map starts, 1 to 19. With several places, the map fits them all. |

The page is built with the block's places listed as text. For `type:`, the items are fetched when the block comes into view, from `/maps/places.json?type=shop`, so a new shop shows without the page being rebuilt. Without places, the block says so.

## Map tiles

Staff choose where the map comes from under **Admin → Settings → Maps**:

| Map tiles | |
| --- | --- |
| **OpenFreeMap** (default) | No key and no cookies. The browser loads tiles from `tiles.openfreemap.org`. |
| **A map file on this site** | A [Protomaps](https://docs.protomaps.com/) `.pmtiles` file, such as one uploaded to the media library, by its address (`/storage/maps/city.pmtiles`). Nothing is loaded from elsewhere. Place names need fonts: set **Fonts for place names** to an address ending in `{fontstack}/{range}.pbf`, or the map has no labels. |
| **Another map style** | Any MapLibre `style.json`, such as MapTiler's or Stadia's, with `{key}` in its address replaced by **Map key**. The key reaches visitors' browsers, so restrict it to the site with its provider. List any other hosts the style loads from. |

The content security policy allows the tile host only when it's chosen: OpenFreeMap's host by default, nothing for a file on the site, and the style's host (and the listed ones, `https://` only) for another style. With **Load the map only when the visitor asks**, maps wait behind a **Show the map** button that names the host, for providers that set cookies. **Map credit** is shown on every map (OpenStreetMap's by default).

Google Maps and Mapbox's own styles aren't supported yet.

MapLibre GL is loaded only on pages with a map. It uses its build for strict content security policies, with its worker served from the site.

## Address search

**Address search** is on the server, behind `/admin/maps/places?q=…`, for staff (30 searches a minute):

| Address search | |
| --- | --- |
| **Nominatim** (default) | OpenStreetMap's, used within [its policy](https://operations.osmfoundation.org/policies/nominatim/): one request a second for the whole site, a User-Agent naming the site (its name and address, never a person), and results kept for 30 days. |
| **Photon** | Komoot's, or your own (**Photon address**). Also one request a second. |
| **Google** | Google's Geocoding API, with **Google geocoding key** (stored encrypted). |
| **Off** | No search: places are typed by hand. |

The same search in the same language asks the geocoder only once in 30 days.

## Settings

| Variable | Default | |
| --- | --- | --- |
| `MAPS_ENABLED` | `true` | With `false`, the block isn't drawn, `/maps/places.json` and address search are gone, and no tile host is in the content security policy. Stored places stay. |

## How it's built

| Piece | Where |
| --- | --- |
| The `Location` field kind and its rules | `modules/pages/src/support/content_types.rs` (`location`) |
| Tile settings and their policy hosts | `modules/maps/src/tiles.rs` |
| Address search | `modules/maps/src/geocoder.rs` |
| `/maps/places.json` and `/admin/maps/places` | `modules/maps/src/places.rs` |
| The `map` block | `modules/maps/src/blocks.rs`, `resources/js/site/FooterItem.vue` |
| Drawing maps | `modules/maps/resources/js/map.ts` (MapLibre GL, `pmtiles`, `@protomaps/basemaps`) |
| The field's input and view | `modules/maps/resources/js/admin/fields/location.vue`, `resources/js/site/fields/location.vue` |
