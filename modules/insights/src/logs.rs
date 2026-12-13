//! The app's own log, as the framework's `daily` channel writes it (`storage/logs/laravel.<date>.log`,
//! text or JSON). Logs only reach a file when `LOG_CHANNEL` includes `daily`; otherwise the screen
//! says where they go instead.

use std::path::PathBuf;

use laravel::config::logging::{Destination, Logging};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

/// The most of a file read, from its end: enough for a day's warnings on a busy site, without
/// loading a runaway debug log into memory.
const READ_BYTES: u64 = 2 * 1024 * 1024;

/// Entries shown at most, newest first.
pub const SHOWN: usize = 300;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "InsightLogEntry")]
pub struct Entry {
    /// As written: an ISO time, or `None` when the line had none.
    pub time: Option<String>,
    /// `error`, `warn`, `info`, `debug` or `trace`.
    pub level: String,
    pub message: String,
    /// The request, job or task the line was written in, when known.
    pub context: Option<String>,
}

#[laravel::query]
#[derive(Clone, Default)]
pub struct Filter {
    /// `YYYY-MM-DD`; the newest file when missing.
    pub day: Option<String>,
    /// The lowest level shown.
    pub level: Option<String>,
    /// Text the line must contain, case ignored.
    pub search: Option<String>,
}

/// Whether the `daily` channel is on, so there are files to read.
pub fn written() -> bool {
    logging()
        .channels
        .iter()
        .any(|channel| matches!(channel.destination, Destination::Daily))
}

fn logging() -> Logging {
    laravel::config().section::<Logging>().clone()
}

fn dir() -> PathBuf {
    let path = logging().path;
    match path.is_absolute() {
        true => path,
        false => laravel::config().app.base_path.join(path),
    }
}

/// The days there are files for, newest first.
pub fn days() -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir()) else {
        return Vec::new();
    };
    let mut days: Vec<String> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let day = name.strip_prefix("laravel.")?.strip_suffix(".log")?;
            is_day(day).then(|| day.to_owned())
        })
        .collect();
    days.sort_unstable_by(|a, b| b.cmp(a));
    days
}

fn is_day(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 10
        && bytes.iter().enumerate().all(|(index, byte)| match index {
            4 | 7 => *byte == b'-',
            _ => byte.is_ascii_digit(),
        })
}

/// The entries of one day's file that pass `filter`, newest first.
pub async fn read(filter: &Filter) -> laravel::Result<Vec<Entry>> {
    let day = match filter.day.as_deref() {
        // Only a date reaches the file system, never a path.
        Some(day) if is_day(day) => day.to_owned(),
        Some(_) => return Ok(Vec::new()),
        None => match days().into_iter().next() {
            Some(day) => day,
            None => return Ok(Vec::new()),
        },
    };
    let path = dir().join(format!("laravel.{day}.log"));
    let Ok(text) = tail(path).await else {
        return Ok(Vec::new());
    };

    let lowest = rank(filter.level.as_deref().unwrap_or("info"));
    let search = filter
        .search
        .as_deref()
        .map(str::trim)
        .filter(|search| !search.is_empty())
        .map(str::to_lowercase);

    Ok(text
        .lines()
        .rev()
        .filter(|line| !line.trim().is_empty())
        .filter(|line| {
            search
                .as_ref()
                .is_none_or(|search| line.to_lowercase().contains(search))
        })
        .map(parse)
        .filter(|entry| rank(&entry.level) >= lowest)
        .take(SHOWN)
        .collect())
}

async fn tail(path: PathBuf) -> std::io::Result<String> {
    use tokio::io::{AsyncReadExt, AsyncSeekExt};

    let mut file = tokio::fs::File::open(path).await?;
    let length = file.metadata().await?.len();
    let start = length.saturating_sub(READ_BYTES);
    file.seek(std::io::SeekFrom::Start(start)).await?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).await?;
    let text = String::from_utf8_lossy(&bytes).into_owned();

    // Reading from the middle starts in a line: drop that partial line.
    Ok(match start {
        0 => text,
        _ => text
            .split_once('\n')
            .map(|(_, rest)| rest.to_owned())
            .unwrap_or_default(),
    })
}

fn rank(level: &str) -> u8 {
    match level.to_ascii_lowercase().as_str() {
        "error" => 4,
        "warn" | "warning" => 3,
        "info" => 2,
        "debug" => 1,
        _ => 0,
    }
}

/// One line, in either of the framework's formats.
pub fn parse(line: &str) -> Entry {
    if line.starts_with('{')
        && let Ok(json) = serde_json::from_str::<Value>(line)
    {
        let context = ["request", "job", "task", "command", "workflow"]
            .iter()
            .find_map(|key| {
                let value = json.get(*key)?;
                let label = value
                    .get("route")
                    .or_else(|| value.get("path"))
                    .or_else(|| value.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                Some(format!("{key} {label}").trim().to_owned())
            });
        let level = json["level"].as_str().unwrap_or("info");
        return Entry {
            time: json["time"].as_str().map(str::to_owned),
            level: normal_level(level),
            message: json["message"].as_str().unwrap_or(line).to_owned(),
            context,
        };
    }

    // Text: `<time> <LEVEL> <spans>: <target>: <message>`, with ANSI colours stripped.
    let clean = strip_ansi(line);
    let mut words = clean.split_whitespace();
    let first = words.next().unwrap_or_default();
    let (time, level) = match first.parse::<laravel::time::Timestamp>() {
        Ok(_) => (Some(first.to_owned()), words.next().unwrap_or_default().to_owned()),
        Err(_) => (None, first.to_owned()),
    };
    let level = normal_level(&level);
    let rest = clean
        .split_once(&format!(" {}", level.to_uppercase()))
        .map_or(clean.as_str(), |(_, rest)| rest)
        .trim();
    let context = rest
        .split_once("}: ")
        .and_then(|(spans, _)| spans.split_once('{'))
        .map(|(name, fields)| {
            let route = fields
                .split_whitespace()
                .find_map(|field| field.strip_prefix("route=").or_else(|| field.strip_prefix("name=")))
                .unwrap_or_default();
            format!("{name} {route}").trim().to_owned()
        });

    Entry {
        time,
        level,
        message: rest.to_owned(),
        context,
    }
}

fn normal_level(level: &str) -> String {
    match level.to_ascii_lowercase().as_str() {
        "warning" | "warn" => "warn".to_owned(),
        level @ ("error" | "info" | "debug" | "trace") => level.to_owned(),
        _ => "info".to_owned(),
    }
}

fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_json_lines() {
        let entry = parse(
            r#"{"time":"2026-12-14T10:00:00Z","level":"warn","message":"Slow query","target":"app","request":{"id":"1","route":"/pages/{page}"}}"#,
        );
        assert_eq!(entry.level, "warn");
        assert_eq!(entry.message, "Slow query");
        assert_eq!(entry.context.as_deref(), Some("request /pages/{page}"));
    }

    #[test]
    fn reads_text_lines() {
        let entry =
            parse("2026-12-14T10:00:00.123Z ERROR request{id=4bf method=GET path=/a route=/a/{b}}: app::x: It broke");
        assert_eq!(entry.level, "error");
        assert_eq!(entry.time.as_deref(), Some("2026-12-14T10:00:00.123Z"));
        assert!(entry.message.ends_with("It broke"));
        assert_eq!(entry.context.as_deref(), Some("request /a/{b}"));
    }

    #[test]
    fn only_dates_name_files() {
        assert!(is_day("2026-12-14"));
        assert!(!is_day("../secrets"));
        assert!(!is_day("2026-12-1x"));
    }
}
