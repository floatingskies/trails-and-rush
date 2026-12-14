//! Markdown content with front matter.

use crate::{Error, Result};
use serde_json::{Map, Value};
use std::path::Path;

/// One entry of a collection.
#[derive(Debug, Clone, Default)]
pub struct Item {
    pub slug: String,
    pub data: Map<String, Value>,
    pub html: String,
    /// Languages that have their own file for this entry.
    pub languages: std::collections::BTreeSet<String>,
}

impl Item {
    /// `draft: true` in front matter keeps an entry out of `build`.
    pub fn is_draft(&self) -> bool {
        matches!(self.data.get("draft"), Some(Value::Bool(true)))
    }

    /// Front matter value as plain text, whatever its type.
    pub fn text(&self, key: &str) -> Option<String> {
        match self.data.get(key)? {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            Value::Bool(b) => Some(if *b { "true" } else { "false" }.to_string()),
            Value::Null => None,
            other => Some(other.to_string()),
        }
    }

    /// `summary` from front matter, or the first ~160 characters of the body.
    pub fn summary(&self) -> String {
        if let Some(summary) = self.text("summary") {
            return summary;
        }
        let plain = strip_html(&self.html);
        let mut out = String::new();
        for word in plain.split_whitespace() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(word);
            if out.chars().count() > 160 {
                out.push('…');
                break;
            }
        }
        out
    }
}

/// Tags of one entry: a YAML list, or one comma-separated string.
pub fn item_tags(item: &Item) -> Vec<String> {
    match item.data.get("tags") {
        Some(Value::String(text)) => text
            .split(',')
            .map(|part| part.trim().to_string())
            .filter(|part| !part.is_empty())
            .collect(),
        Some(Value::Array(values)) => values
            .iter()
            .filter_map(|value| match value {
                Value::String(text) => Some(text.trim().to_string()),
                Value::Number(number) => Some(number.to_string()),
                _ => None,
            })
            .filter(|text| !text.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// Split `---` front matter from the Markdown body.
pub fn split_front_matter(raw: &str) -> Result<(Map<String, Value>, String)> {
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let text = raw.replace("\r\n", "\n");
    let head = text.trim_start_matches('\n');
    if !head.starts_with("---") {
        return Ok((Map::new(), text));
    }
    let rest = match head.strip_prefix("---") {
        Some(rest) => rest,
        None => return Ok((Map::new(), text)),
    };
    // The opening delimiter must be alone on its line.
    let rest = match rest.strip_prefix('\n') {
        Some(rest) => rest,
        None => return Ok((Map::new(), text)),
    };

    let mut offset = 0usize;
    for line in rest.split_inclusive('\n') {
        let marker = line.trim_end();
        if marker == "---" || marker == "..." {
            let yaml = &rest[..offset];
            let body = &rest[offset + line.len()..];
            if yaml.trim().is_empty() {
                return Ok((Map::new(), body.to_string()));
            }
            let value: serde_yaml::Value = serde_yaml::from_str(yaml)?;
            let json: Value = serde_json::to_value(value)?;
            return match json {
                Value::Object(map) => Ok((map, body.to_string())),
                Value::Null => Ok((Map::new(), body.to_string())),
                _ => Err(Error::msg(
                    "front matter must be a YAML mapping (key: value lines)",
                )),
            };
        }
        offset += line.len();
    }
    Err(Error::msg(
        "unterminated front matter: add a closing `---` line",
    ))
}

/// Render Markdown to HTML.
pub fn markdown_to_html(markdown: &str) -> String {
    use pulldown_cmark::{html, Options, Parser};
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_SMART_PUNCTUATION);
    options.insert(Options::ENABLE_FOOTNOTES);
    let parser = Parser::new_ext(markdown, options);
    let mut out = String::new();
    html::push_html(&mut out, parser);
    out
}

pub fn read_markdown(path: &Path) -> Result<String> {
    Ok(markdown_to_html(&std::fs::read_to_string(path)?))
}

fn strip_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_matter_and_body_are_separated() {
        let raw =
            "---\ntitle: Hello\ndate: \"2026-01-02\"\ntags:\n  - rust\n---\n# Body\n\nText.\n";
        let (data, body) = split_front_matter(raw).unwrap();
        assert_eq!(data.get("title").unwrap(), "Hello");
        assert!(body.starts_with("# Body"));
    }

    #[test]
    fn no_front_matter_keeps_the_whole_file() {
        let (data, body) = split_front_matter("# Title\n").unwrap();
        assert!(data.is_empty());
        assert_eq!(body, "# Title\n");
    }

    #[test]
    fn unterminated_front_matter_is_an_error() {
        assert!(split_front_matter("---\ntitle: x\n").is_err());
    }
}
