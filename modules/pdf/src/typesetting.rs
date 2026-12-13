//! Typst, run in the process: a template and the files it may read (its data, a page's body, its
//! images) become a PDF, with no browser or other program to install. The templates can't reach the
//! disk or the network: they see only the files handed in here, the bundled fonts and the site's.

use std::collections::HashMap;
use std::sync::OnceLock;

use typst::diag::{FileError, FileResult, Severity, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World, WorldExt};
use typst_layout::PagedDocument;

/// The template's own file, the one Typst starts from.
pub const MAIN: &str = "main.typ";

/// What a template may read, by name: `data.json`, `body.typ`, `images/1.png` and the like. The
/// names come from this module, never from what staff or visitors typed: Typst keeps every file
/// name it has seen for as long as the process runs.
#[derive(Default)]
pub struct Files {
    files: HashMap<String, Bytes>,
}

impl Files {
    pub fn add(&mut self, name: &str, bytes: impl AsRef<[u8]> + Send + Sync + 'static) -> &mut Self {
        self.files.insert(name.to_owned(), Bytes::new(bytes));
        self
    }

    pub fn text(&mut self, name: &str, text: String) -> &mut Self {
        self.files.insert(name.to_owned(), Bytes::from_string(text));
        self
    }
}

/// Typesets `source` with `files` into a PDF. An error is Typst's first, with its line in the
/// template when it has one, for staff to fix.
pub fn pdf(source: &str, files: Files) -> Result<Vec<u8>, String> {
    typeset(source, files, |world, document| {
        typst_pdf::pdf(document, &typst_pdf::PdfOptions::default()).map_err(|errors| world.explain(&errors))
    })
}

/// The first `most` pages of `source` typeset with `files`, as PNG pictures for a preview.
pub fn pictures(source: &str, files: Files, most: usize) -> Result<Vec<Vec<u8>>, String> {
    typeset(source, files, |_, document| {
        let options = typst_render::RenderOptions {
            pixel_per_pt: 1.5.into(),
            ..Default::default()
        };
        Ok(document
            .pages()
            .iter()
            .take(most)
            .filter_map(|page| typst_render::render(page, &options).encode_png().ok())
            .collect())
    })
}

fn typeset<T>(
    source: &str,
    files: Files,
    output: impl FnOnce(&Sandbox, &PagedDocument) -> Result<T, String>,
) -> Result<T, String> {
    let world = Sandbox::new(source, files);
    let result = match typst::compile::<PagedDocument>(&world).output {
        Ok(document) => output(&world, &document),
        Err(errors) => Err(world.explain(&errors)),
    };
    // Typst remembers work between runs; drop what the last few didn't use, so memory stays flat.
    typst::comemo::evict(10);
    result
}

struct Sandbox {
    main: Source,
    files: HashMap<FileId, Bytes>,
    today: Datetime,
}

impl Sandbox {
    fn new(source: &str, files: Files) -> Self {
        let main = Source::new(id(MAIN), source.to_owned());
        let files = files
            .files
            .into_iter()
            .map(|(name, bytes)| (id(&name), bytes))
            .collect();
        let now = laravel::now();
        let today = Datetime::from_ymd(i32::from(now.year()), now.month() as u8, now.day() as u8)
            .unwrap_or_else(|| Datetime::from_ymd(2000, 1, 1).expect("a valid date"));

        Self { main, files, today }
    }

    fn explain(&self, errors: &[SourceDiagnostic]) -> String {
        let Some(error) = errors
            .iter()
            .find(|error| error.severity == Severity::Error)
            .or(errors.first())
        else {
            return "The template couldn't be typeset.".to_owned();
        };
        let line = self
            .range(error.span)
            .filter(|_| error.span.id() == Some(self.main.id()))
            .and_then(|range| self.main.lines().byte_to_line(range.start));

        match line {
            Some(line) => format!("Line {}: {}", line + 1, error.message),
            None => error.message.to_string(),
        }
    }
}

fn id(name: &str) -> FileId {
    let path = VirtualPath::new(name).expect("names this module chooses are valid paths");
    RootedPath::new(VirtualRoot::Project, path).intern()
}

impl World for Sandbox {
    fn library(&self) -> &LazyHash<Library> {
        static LIBRARY: OnceLock<LazyHash<Library>> = OnceLock::new();
        LIBRARY.get_or_init(|| LazyHash::new(Library::default()))
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &fonts().book
    }

    fn main(&self) -> FileId {
        self.main.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() {
            return Ok(self.main.clone());
        }
        let bytes = self.file(id)?;
        let text = bytes.as_str().map_err(|_| FileError::InvalidUtf8)?;
        Ok(Source::new(id, text.to_owned()))
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.main.id() {
            return Ok(Bytes::from_string(self.main.text().to_owned()));
        }
        self.files
            .get(&id)
            .cloned()
            .ok_or_else(|| FileError::NotFound(id.vpath().get_without_slash().into()))
    }

    fn font(&self, index: usize) -> Option<Font> {
        fonts().fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        Some(self.today)
    }
}

struct Fonts {
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
}

/// The site's fonts, then Typst's own (Libertinus Serif and DejaVu Sans Mono) for anything they
/// don't cover. Read once: the site's are the built ones, which change only with a new build.
fn fonts() -> &'static Fonts {
    static FONTS: OnceLock<Fonts> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut fonts: Vec<Font> = Vec::new();
        for alias in cms_module_fonts::fonts::available().into_iter().map(|font| font.alias) {
            for file in cms_module_fonts::fonts::files(&alias) {
                let Some(data) = std::fs::read(&file).ok().and_then(|bytes| unpacked(&bytes)) else {
                    tracing::warn!(file = %file.display(), "pdf: skipped a font file it couldn't read");
                    continue;
                };
                fonts.extend(Font::iter(Bytes::new(data)));
            }
        }
        fonts.extend(typst_assets::fonts().flat_map(|data| Font::iter(Bytes::new(data))));

        Fonts {
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            fonts,
        }
    })
}

/// A font file as Typst reads it: web fonts unpacked, others as they are.
fn unpacked(bytes: &[u8]) -> Option<Vec<u8>> {
    match bytes.get(..4) {
        Some(b"wOF2") => wuff::decompress_woff2(bytes).ok(),
        Some(b"wOFF") => wuff::decompress_woff1(bytes).ok(),
        Some(_) => Some(bytes.to_vec()),
        None => None,
    }
}

/// The family Typst knows a font alias by, or `None` for the system font and fonts it lacks.
pub fn family(alias: &str) -> Option<String> {
    let family = cms_module_fonts::fonts::family(alias)?;
    fonts()
        .book
        .families()
        .any(|(name, _)| name.eq_ignore_ascii_case(&family))
        .then_some(family)
}
