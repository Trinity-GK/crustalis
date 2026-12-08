//! Files for visitors to download from the media library (PDFs, office documents, spreadsheets).
//! Only a short list of types is accepted, each checked against what the file really starts with,
//! so nothing a browser would run (HTML, SVG, scripts) can be uploaded under another name. Files
//! are served with their own content type and `nosniff`, like every response.

/// The types accepted: extension, content type, and how the file must begin.
const TYPES: [(&str, &str, Signature); 9] = [
    ("pdf", "application/pdf", Signature::Prefix(b"%PDF-")),
    (
        "docx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        Signature::Zip,
    ),
    (
        "xlsx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        Signature::Zip,
    ),
    (
        "pptx",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        Signature::Zip,
    ),
    ("odt", "application/vnd.oasis.opendocument.text", Signature::Zip),
    ("ods", "application/vnd.oasis.opendocument.spreadsheet", Signature::Zip),
    ("zip", "application/zip", Signature::Zip),
    ("csv", "text/csv", Signature::Text),
    ("txt", "text/plain", Signature::Text),
];

enum Signature {
    Prefix(&'static [u8]),
    Zip,
    /// UTF-8 without control characters other than whitespace.
    Text,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Document {
    pub mime: &'static str,
    pub extension: &'static str,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum DocumentError {
    #[error("Upload an image, or a PDF, Word, Excel, PowerPoint, OpenDocument, CSV, text or ZIP file.")]
    Unsupported,
    #[error("That file's content doesn't match its type.")]
    Mismatch,
}

/// Whether `name` claims to be a document type this accepts (as opposed to an image).
pub fn is_document_name(name: &str) -> bool {
    lookup(name).is_some()
}

/// The document's type, from its name, once its content agrees.
pub fn identify(name: &str, bytes: &[u8]) -> Result<Document, DocumentError> {
    let (extension, mime, signature) = lookup(name).ok_or(DocumentError::Unsupported)?;

    let matches = match signature {
        Signature::Prefix(prefix) => bytes.starts_with(prefix),
        Signature::Zip => bytes.starts_with(b"PK\x03\x04"),
        Signature::Text => {
            std::str::from_utf8(bytes).is_ok_and(|text| !text.chars().any(|c| c.is_control() && !c.is_whitespace()))
        }
    };

    match matches {
        true => Ok(Document { mime, extension }),
        false => Err(DocumentError::Mismatch),
    }
}

/// The extension for a stored document's content type.
pub fn extension_for(mime: &str) -> Option<&'static str> {
    TYPES
        .iter()
        .find(|(_, candidate, _)| *candidate == mime)
        .map(|(extension, ..)| *extension)
}

/// A file name that's safe in a URL and on any disk: lowercase letters, digits and dashes, from
/// the uploaded name (`Annual Report 2026.pdf` → `annual-report-2026`).
pub fn file_stem(name: &str) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let mut slug = String::new();

    for c in stem.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }

    let slug: String = slug.trim_end_matches('-').chars().take(80).collect();
    if slug.is_empty() { "file".to_owned() } else { slug }
}

fn lookup(name: &str) -> Option<&'static (&'static str, &'static str, Signature)> {
    let extension = name.rsplit_once('.')?.1.to_ascii_lowercase();

    TYPES.iter().find(|(candidate, ..)| *candidate == extension)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_has_to_match_the_name() {
        assert_eq!(identify("Report.PDF", b"%PDF-1.7 ...").unwrap().mime, "application/pdf");
        assert_eq!(identify("sheet.xlsx", b"PK\x03\x04rest").unwrap().extension, "xlsx");
        assert_eq!(identify("list.csv", b"a,b\n1,2\n").unwrap().mime, "text/csv");

        assert_eq!(identify("evil.pdf", b"<html><script>"), Err(DocumentError::Mismatch));
        assert_eq!(identify("notes.txt", b"\x00\x01binary"), Err(DocumentError::Mismatch));
        assert_eq!(identify("page.html", b"<html>"), Err(DocumentError::Unsupported));
        assert_eq!(identify("logo.svg", b"<svg>"), Err(DocumentError::Unsupported));
        assert_eq!(identify("no-extension", b"%PDF-"), Err(DocumentError::Unsupported));
    }

    #[test]
    fn stems_are_url_safe() {
        assert_eq!(file_stem("Annual Report 2026.pdf"), "annual-report-2026");
        assert_eq!(file_stem("../../etc/passwd.txt"), "etc-passwd");
        assert_eq!(file_stem("日本語.pdf"), "file");
        assert_eq!(file_stem("a.b.c.zip"), "a-b-c");
    }
}
