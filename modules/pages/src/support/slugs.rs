//! Slugs made from titles, the same way everywhere: the editor's suggestion, the AI assistant's
//! tools, imports and the demo content. Slugs are lowercase ASCII letters, digits and single dashes
//! (what the editor accepts). Accented Latin letters are spelled out (`Crème brûlée` →
//! `creme-brulee`); a title with no Latin letters or digits at all, such as one in Japanese, gets
//! the fallback instead, because a reading of kanji can't be guessed. A module can change the rules
//! through [`PageHooks::slug_rules`](crate::hooks::PageHooks), as the routes module does.

/// What a title without Latin letters or digits gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fallback {
    /// The type and eight random letters: `page-k3x9q2ab`.
    Random,
    /// Today's date: `2026-12-14`.
    Date,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlugRules {
    /// Characters at most; longer slugs end at the last whole word that fits.
    pub max_length: usize,
    pub fallback: Fallback,
    /// Words left out (`a`, `the`…), unless that would leave nothing.
    pub skip_words: Vec<String>,
}

impl Default for SlugRules {
    fn default() -> Self {
        Self {
            max_length: 200,
            fallback: Fallback::Random,
            skip_words: Vec::new(),
        }
    }
}

/// The slug for `title`, or the fallback for an item of the content type `kind` when the title has
/// nothing to make one from. The flag says whether it's the fallback.
pub async fn generate(title: &str, kind: &str) -> laravel::Result<(String, bool)> {
    let rules = crate::hooks::slug_rules().await?.unwrap_or_default();

    Ok(match from_title(title, &rules) {
        Some(slug) => (slug, false),
        None => (fallback(kind, rules.fallback), true),
    })
}

/// The slug `title` makes under `rules`, or `None` when it has no Latin letters or digits.
pub fn from_title(title: &str, rules: &SlugRules) -> Option<String> {
    let words = words(title);
    let kept: Vec<&String> = words
        .iter()
        .filter(|word| !rules.skip_words.iter().any(|skip| skip == *word))
        .collect();
    let words: Vec<&String> = match kept.is_empty() {
        true => words.iter().collect(),
        false => kept,
    };

    let mut slug = String::new();
    for word in words {
        let fits = slug.len() + usize::from(!slug.is_empty()) + word.len() <= rules.max_length;
        match (fits, slug.is_empty()) {
            (true, _) => {
                if !slug.is_empty() {
                    slug.push('-');
                }
                slug.push_str(word);
            }
            // A first word longer than the limit is cut; later ones are left out.
            (false, true) => slug = word.chars().take(rules.max_length).collect(),
            (false, false) => break,
        }
    }

    (!slug.is_empty()).then_some(slug)
}

/// The fallback slug for an item of the content type `kind`.
pub fn fallback(kind: &str, fallback: Fallback) -> String {
    match fallback {
        Fallback::Random => format!("{kind}-{}", laravel::str::random(8).to_ascii_lowercase()),
        Fallback::Date => laravel::now().strftime("%Y-%m-%d").to_string(),
    }
}

/// The title's words in lowercase ASCII. Apostrophes join (`don't` → `dont`); anything else that
/// isn't a letter or digit separates words; letters of other scripts are dropped.
fn words(title: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    for character in title.chars() {
        if matches!(character, '\'' | '’') {
            continue;
        }
        match ascii(character) {
            Some(spelled) => word.push_str(&spelled),
            None if !word.is_empty() => words.push(std::mem::take(&mut word)),
            None => {}
        }
    }
    if !word.is_empty() {
        words.push(word);
    }

    words
}

/// `character` as lowercase ASCII letters or digits: itself, its full-width form's (`Ａ１`), or a
/// Latin letter spelled out (`é` → `e`, `ß` → `ss`). `None` for anything else.
fn ascii(character: char) -> Option<String> {
    let character = match u32::from(character) {
        // Full-width ASCII, as Japanese text often writes letters and digits.
        code @ 0xFF01..=0xFF5E => char::from_u32(code - 0xFEE0)?,
        _ => character,
    };
    if character.is_ascii_alphanumeric() {
        return Some(character.to_ascii_lowercase().to_string());
    }
    if !is_latin(character) {
        return None;
    }

    let spelled: String = deunicode::deunicode_char(character)?
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|letter| letter.to_ascii_lowercase())
        .collect();
    (!spelled.is_empty()).then_some(spelled)
}

/// Letters of the Latin script beyond ASCII: Latin-1, Extended-A and -B, and Extended Additional
/// (Vietnamese). Other scripts would be spelled out as guesses, such as kanji read in Chinese.
fn is_latin(character: char) -> bool {
    character.is_alphabetic() && matches!(u32::from(character), 0x00C0..=0x024F | 0x1E00..=0x1EFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slug(title: &str) -> Option<String> {
        from_title(title, &SlugRules::default())
    }

    #[test]
    fn slugs_1_titles_become_lowercase_words_joined_by_dashes() {
        assert_eq!(slug("Hello, World!").as_deref(), Some("hello-world"));
        assert_eq!(slug("  Release   notes 2.0 ").as_deref(), Some("release-notes-2-0"));
        assert_eq!(slug("Don't panic").as_deref(), Some("dont-panic"));
        assert_eq!(slug("---").as_deref(), None);
    }

    #[test]
    fn slugs_2_latin_letters_are_spelled_out_and_other_scripts_dropped() {
        assert_eq!(slug("Crème brûlée").as_deref(), Some("creme-brulee"));
        assert_eq!(slug("Straße in Łódź").as_deref(), Some("strasse-in-lodz"));
        assert_eq!(slug("Phở Hà Nội").as_deref(), Some("pho-ha-noi"));
        assert_eq!(slug("ＣＭＳ　２０２６"), Some("cms-2026".to_owned()));
        // Mixed: the Latin part is kept, the Japanese dropped.
        assert_eq!(slug("Rust で作る CMS").as_deref(), Some("rust-cms"));
        assert_eq!(slug("会社概要"), None);
        assert_eq!(slug("Привет"), None);
    }

    #[test]
    fn slugs_3_long_titles_end_at_a_whole_word() {
        let rules = SlugRules {
            max_length: 12,
            ..SlugRules::default()
        };
        assert_eq!(
            from_title("Our summer menu is here", &rules).as_deref(),
            Some("our-summer")
        );
        assert_eq!(
            from_title("Supercalifragilistic", &rules).as_deref(),
            Some("supercalifra")
        );
    }

    #[test]
    fn slugs_4_skipped_words_go_unless_nothing_is_left() {
        let rules = SlugRules {
            skip_words: vec!["a".to_owned(), "the".to_owned(), "of".to_owned()],
            ..SlugRules::default()
        };
        assert_eq!(
            from_title("The Lord of the Rings", &rules).as_deref(),
            Some("lord-rings")
        );
        assert_eq!(from_title("The A", &rules).as_deref(), Some("the-a"));
    }

    #[test]
    fn slugs_5_the_random_fallback_is_a_valid_slug() {
        // The date fallback needs the application's clock; the routes module's tests cover it.
        let random = fallback("post", Fallback::Random);
        assert!(random.starts_with("post-") && random.len() == 13, "{random}");
        assert!(
            random
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        );
    }
}
