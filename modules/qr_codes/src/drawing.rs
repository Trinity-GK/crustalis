//! Drawing a QR code as SVG or PNG. Codes use medium error correction, so a printed code still
//! scans when a corner is scuffed, and a quiet zone of four modules, as scanners expect.

use image::{GrayImage, ImageFormat, Luma};
use qrcodegen::{QrCode, QrCodeEcc};

/// Modules of white space around the code.
const QUIET: i32 = 4;

/// The longest text a code is made for: well inside what a code holds, and still easy to scan.
pub const MOST_TEXT: usize = 1000;

fn code(text: &str) -> Option<QrCode> {
    if text.is_empty() || text.len() > MOST_TEXT {
        return None;
    }
    QrCode::encode_text(text, QrCodeEcc::Medium).ok()
}

/// The code as an SVG: one path of dark modules on a white square, scaled to any size.
pub fn svg(text: &str) -> Option<String> {
    let code = code(text)?;
    let side = code.size() + QUIET * 2;
    // One rectangle per run of dark modules in a row, which keeps the file small.
    let mut path = String::new();
    for y in 0..code.size() {
        let mut x = 0;
        while x < code.size() {
            let start = x;
            while x < code.size() && code.get_module(x, y) {
                x += 1;
            }
            if x > start {
                let run = x - start;
                path.push_str(&format!("M{},{}h{run}v1h-{run}z", start + QUIET, y + QUIET));
            }
            x += 1;
        }
    }

    Some(format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {side} {side}" shape-rendering="crispEdges"><rect width="{side}" height="{side}" fill="#fff"/><path d="{path}" fill="#000"/></svg>"##
    ))
}

/// The code as a PNG about `pixels` wide, each module a whole number of pixels so it stays sharp.
pub fn png(text: &str, pixels: u32) -> Option<Vec<u8>> {
    let code = code(text)?;
    let side = u32::try_from(code.size() + QUIET * 2).ok()?;
    let scale = (pixels / side).max(1);
    let image = GrayImage::from_fn(side * scale, side * scale, |x, y| {
        let (x, y) = ((x / scale) as i32 - QUIET, (y / scale) as i32 - QUIET);
        match code.get_module(x, y) {
            true => Luma([0]),
            false => Luma([255]),
        }
    });
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, ImageFormat::Png).ok()?;

    Some(png.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_drawn_as_svg_and_png() {
        let svg = svg("https://example.com/q/abc").unwrap();
        assert!(svg.starts_with("<svg") && svg.contains("M4,4h7v1h-7z"), "{svg}");

        let png = png("https://example.com/q/abc", 512).unwrap();
        let image = image::load_from_memory(&png).unwrap();
        assert!(image.width() >= 29 * 17 && image.width() <= 512, "{}", image.width());
        assert_eq!(image.width(), image.height());
    }

    #[test]
    fn every_module_of_the_png_matches_the_code() {
        let text = "https://example.com/q/abcdefg";
        let code = code(text).unwrap();
        let image = image::load_from_memory(&png(text, 1200).unwrap()).unwrap().to_luma8();
        let scale = image.width() / u32::try_from(code.size() + QUIET * 2).unwrap();
        for y in -QUIET..code.size() + QUIET {
            for x in -QUIET..code.size() + QUIET {
                let (px, py) = (u32::try_from(x + QUIET).unwrap(), u32::try_from(y + QUIET).unwrap());
                let dark = image.get_pixel(px * scale + scale / 2, py * scale + scale / 2)[0] == 0;
                assert_eq!(dark, code.get_module(x, y), "module {x},{y}");
            }
        }
    }

    #[test]
    fn nothing_is_drawn_for_empty_or_very_long_text() {
        assert!(svg("").is_none());
        assert!(png(&"x".repeat(MOST_TEXT + 1), 512).is_none());
    }
}
