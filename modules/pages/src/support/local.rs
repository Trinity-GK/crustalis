//! Where the site is: its country, for phone numbers and addresses, and its time zone, for opening
//! hours. Staff set them under Admin → Settings → Pages.

use laravel::time::tz::TimeZone;
use phonenumber::country;

use cms_kernel::modules::settings::Setting;

/// The zones a site, an event or opening hours can be in. Without one, times are in UTC.
pub const ZONES: &[(&str, &str)] = &[
    ("UTC", "UTC"),
    ("Europe/London", "Europe/London"),
    ("Europe/Dublin", "Europe/Dublin"),
    ("Europe/Lisbon", "Europe/Lisbon"),
    ("Europe/Amsterdam", "Europe/Amsterdam"),
    ("Europe/Berlin", "Europe/Berlin"),
    ("Europe/Brussels", "Europe/Brussels"),
    ("Europe/Paris", "Europe/Paris"),
    ("Europe/Madrid", "Europe/Madrid"),
    ("Europe/Rome", "Europe/Rome"),
    ("Europe/Zurich", "Europe/Zurich"),
    ("Europe/Vienna", "Europe/Vienna"),
    ("Europe/Stockholm", "Europe/Stockholm"),
    ("Europe/Oslo", "Europe/Oslo"),
    ("Europe/Copenhagen", "Europe/Copenhagen"),
    ("Europe/Helsinki", "Europe/Helsinki"),
    ("Europe/Warsaw", "Europe/Warsaw"),
    ("Europe/Prague", "Europe/Prague"),
    ("Europe/Athens", "Europe/Athens"),
    ("Europe/Istanbul", "Europe/Istanbul"),
    ("Europe/Kyiv", "Europe/Kyiv"),
    ("Africa/Cairo", "Africa/Cairo"),
    ("Africa/Johannesburg", "Africa/Johannesburg"),
    ("Africa/Lagos", "Africa/Lagos"),
    ("Africa/Nairobi", "Africa/Nairobi"),
    ("Asia/Dubai", "Asia/Dubai"),
    ("Asia/Kolkata", "Asia/Kolkata"),
    ("Asia/Bangkok", "Asia/Bangkok"),
    ("Asia/Jakarta", "Asia/Jakarta"),
    ("Asia/Singapore", "Asia/Singapore"),
    ("Asia/Hong_Kong", "Asia/Hong Kong"),
    ("Asia/Shanghai", "Asia/Shanghai"),
    ("Asia/Taipei", "Asia/Taipei"),
    ("Asia/Manila", "Asia/Manila"),
    ("Asia/Seoul", "Asia/Seoul"),
    ("Asia/Tokyo", "Asia/Tokyo"),
    ("Australia/Perth", "Australia/Perth"),
    ("Australia/Adelaide", "Australia/Adelaide"),
    ("Australia/Brisbane", "Australia/Brisbane"),
    ("Australia/Sydney", "Australia/Sydney"),
    ("Australia/Melbourne", "Australia/Melbourne"),
    ("Pacific/Auckland", "Pacific/Auckland"),
    ("Pacific/Honolulu", "Pacific/Honolulu"),
    ("America/Anchorage", "America/Anchorage"),
    ("America/Los_Angeles", "America/Los Angeles"),
    ("America/Vancouver", "America/Vancouver"),
    ("America/Denver", "America/Denver"),
    ("America/Phoenix", "America/Phoenix"),
    ("America/Chicago", "America/Chicago"),
    ("America/Mexico_City", "America/Mexico City"),
    ("America/New_York", "America/New York"),
    ("America/Toronto", "America/Toronto"),
    ("America/Halifax", "America/Halifax"),
    ("America/Bogota", "America/Bogota"),
    ("America/Lima", "America/Lima"),
    ("America/Santiago", "America/Santiago"),
    ("America/Argentina/Buenos_Aires", "America/Buenos Aires"),
    ("America/Sao_Paulo", "America/Sao Paulo"),
];

pub const SETTINGS: &[Setting] = &[
    Setting::text("country", "Country").help(
        "Two letters, such as NL or JP. Phone numbers without a country code are read as this country's, and addresses here are shown without the country.",
    ),
    Setting::choice("time_zone", "Time zone", ZONES).help("Opening hours are in this time zone."),
];

/// The site's country and time zone, as staff set them.
#[derive(Clone, Debug)]
pub struct Local {
    pub country: Option<country::Id>,
    pub zone: TimeZone,
}

impl Local {
    pub fn new(country: &str, zone: &str) -> Self {
        Self {
            country: country.trim().to_ascii_uppercase().parse().ok(),
            zone: ZONES
                .iter()
                .find(|(name, _)| *name == zone)
                .and_then(|(name, _)| TimeZone::get(name).ok())
                .unwrap_or(TimeZone::UTC),
        }
    }

    /// The country's two letters, such as `NL`.
    pub fn country_code(&self) -> Option<&str> {
        self.country.as_ref().map(|id| id.as_ref())
    }
}

/// This site's country and time zone.
pub async fn local() -> laravel::Result<Local> {
    let settings = cms_kernel::modules::settings::of("pages".to_owned()).await?;
    Ok(Local::new(settings.text("country"), settings.text("time_zone")))
}

/// A country's two letters, when they name one, such as `nl` → `NL`.
pub fn country(code: &str) -> Option<country::Id> {
    let code = code.trim().to_ascii_uppercase();
    (code.len() == 2).then(|| code.parse().ok()).flatten()
}
