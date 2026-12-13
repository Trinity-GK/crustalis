//! The theme's colour contrast against WCAG AA: each pair of text and background colours the site's
//! stylesheet (`resources/css/site.css`) defines, in the light theme and the dark one. The stylesheet
//! is compiled in like the frontend build it belongs to, so a theme change is checked with the next
//! build.

use serde::Serialize;
use ts_rs::TS;

const STYLESHEET: &str = include_str!("../../../resources/css/site.css");

/// WCAG AA for body text.
pub const AA: f64 = 4.5;

/// Text colours on the backgrounds they're used on, by the stylesheet's variable names.
const PAIRS: &[(&str, &str, &str)] = &[
    ("Text", "foreground", "background"),
    ("Text on cards", "card-foreground", "card"),
    ("Quiet text", "muted-foreground", "background"),
    ("Quiet text on grey", "muted-foreground", "muted"),
    ("Links", "primary", "background"),
    ("Buttons", "primary-foreground", "primary"),
    ("Highlighted text", "accent-foreground", "accent"),
];

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, rename = "ContrastPair")]
pub struct Pair {
    pub label: &'static str,
    pub text: String,
    pub background: String,
    /// The contrast ratio, such as `4.83` for 4.83:1.
    pub ratio: f64,
    pub passes: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export, rename = "ThemeContrast")]
pub struct Theme {
    pub light: Vec<Pair>,
    pub dark: Vec<Pair>,
}

impl Theme {
    pub fn failing(&self) -> usize {
        self.light.iter().chain(&self.dark).filter(|pair| !pair.passes).count()
    }
}

/// The site's theme, checked.
pub fn theme() -> Theme {
    of(STYLESHEET)
}

pub fn of(stylesheet: &str) -> Theme {
    let light = variables(block(stylesheet, ":root"));
    let mut dark = light.clone();
    dark.extend(variables(block(stylesheet, ".dark")));
    Theme {
        light: pairs(&light),
        dark: pairs(&dark),
    }
}

fn pairs(variables: &[(String, String)]) -> Vec<Pair> {
    let value = |name: &str| {
        variables
            .iter()
            .rev()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    };
    PAIRS
        .iter()
        .filter_map(|(label, text, background)| {
            let (text, background) = (value(text)?, value(background)?);
            let ratio = ratio(luminance(&text)?, luminance(&background)?);
            let ratio = (ratio * 100.0).round() / 100.0;
            Some(Pair {
                label,
                text,
                background,
                ratio,
                passes: ratio >= AA,
            })
        })
        .collect()
}

/// The first `selector { … }` block's body.
fn block<'a>(stylesheet: &'a str, selector: &str) -> &'a str {
    let Some(start) = stylesheet.find(&format!("{selector} {{")) else {
        return "";
    };
    let body = &stylesheet[start + selector.len() + 2..];
    &body[..body.find('}').unwrap_or(body.len())]
}

/// `--name: value;` declarations.
fn variables(block: &str) -> Vec<(String, String)> {
    block
        .split(';')
        .filter_map(|declaration| {
            let (name, value) = declaration.trim().split_once(':')?;
            Some((name.trim().strip_prefix("--")?.to_owned(), value.trim().to_owned()))
        })
        .collect()
}

/// `(lighter + 0.05) / (darker + 0.05)`.
pub fn ratio(a: f64, b: f64) -> f64 {
    let (lighter, darker) = if a > b { (a, b) } else { (b, a) };
    (lighter + 0.05) / (darker + 0.05)
}

/// The relative luminance of an `oklch(…)` or `#rrggbb` colour; `None` for anything else.
pub fn luminance(colour: &str) -> Option<f64> {
    let [r, g, b] = linear_rgb(colour)?;
    Some(0.2126 * r + 0.7152 * g + 0.0722 * b)
}

fn linear_rgb(colour: &str) -> Option<[f64; 3]> {
    let colour = colour.trim();
    if let Some(hex) = colour.strip_prefix('#').filter(|hex| hex.len() == 6) {
        let channel = |at: usize| {
            u8::from_str_radix(&hex[at..at + 2], 16)
                .ok()
                .map(|c| to_linear(f64::from(c) / 255.0))
        };
        return Some([channel(0)?, channel(2)?, channel(4)?]);
    }
    let inner = colour.strip_prefix("oklch(")?.strip_suffix(')')?;
    // `oklch(L C H)`, optionally `/ alpha`, which a text colour shouldn't have and is ignored.
    let mut parts = inner.split('/').next()?.split_whitespace();
    let lightness = number(parts.next()?)?;
    let chroma = number(parts.next()?)?;
    let hue = number(parts.next().unwrap_or("0")).unwrap_or(0.0).to_radians();

    let (a, b) = (chroma * hue.cos(), chroma * hue.sin());
    let l = (lightness + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m = (lightness - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s = (lightness - 0.089_484_177_5 * a - 1.291_485_548 * b).powi(3);
    let clamp = |value: f64| value.clamp(0.0, 1.0);
    Some([
        clamp(4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s),
        clamp(-1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s),
        clamp(-0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701 * s),
    ])
}

/// `0.5` or `50%`.
fn number(text: &str) -> Option<f64> {
    match text.strip_suffix('%') {
        Some(percent) => percent.parse::<f64>().ok().map(|value| value / 100.0),
        None => text.parse().ok(),
    }
}

fn to_linear(channel: f64) -> f64 {
    if channel <= 0.040_45 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_on_white_is_21_to_1() {
        let ratio = ratio(luminance("#000000").unwrap(), luminance("#ffffff").unwrap());
        assert!((ratio - 21.0).abs() < 0.01, "{ratio}");
        let ratio = super::ratio(luminance("oklch(0 0 0)").unwrap(), luminance("oklch(1 0 0)").unwrap());
        assert!((ratio - 21.0).abs() < 0.01, "{ratio}");
    }

    #[test]
    fn oklch_matches_its_srgb_colour() {
        // Tailwind's zinc-500, oklch(0.552 0.016 285.938), is #71717b.
        let ours = luminance("oklch(0.552 0.016 285.938)").unwrap();
        let srgb = luminance("#71717b").unwrap();
        assert!((ours - srgb).abs() < 0.003, "{ours} vs {srgb}");
    }

    #[test]
    fn the_dark_theme_overrides_the_light_one() {
        let theme = of(
            ":root {\n  --foreground: #777777;\n  --background: #ffffff;\n}\n.dark {\n  --background: #000000;\n}\n",
        );
        assert_eq!(theme.light.len(), 1);
        assert!(!theme.light[0].passes, "grey on white is {}", theme.light[0].ratio);
        assert!(theme.dark[0].passes, "grey on black is {}", theme.dark[0].ratio);
        assert_eq!(theme.failing(), 1);
    }

    #[test]
    fn the_site_theme_is_read() {
        let theme = theme();
        assert_eq!(theme.light.len(), PAIRS.len());
        assert_eq!(theme.dark.len(), PAIRS.len());
    }
}
