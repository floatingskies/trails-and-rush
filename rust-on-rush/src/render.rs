//! Template environment with the mandatory `url()` and `link_to()` helpers.
//!
//! Templates use the Jinja syntax that minijinja implements:
//!
//! ```text
//! <link rel="stylesheet" href="{{ url('/assets/style.css') }}">
//! {{ link_to('About', '/about') }}
//! ```

use crate::html::escape;
use crate::url::{join_url, normalize_base};
use crate::{Error, Result};
use minijinja::Environment;
use std::collections::BTreeMap;
use std::path::Path;
use walkdir::WalkDir;

pub struct Renderer {
    env: Environment<'static>,
    base_url: String,
}

impl Renderer {
    /// Load every file under `app/views/` as a template, named by its relative
    /// path with forward slashes (`pages/about.html`, `layouts/application.html`).
    /// `strings` holds the translations of the selected language. Missing keys
    /// fall back to the key itself.
    pub fn new(
        views_dir: &Path,
        base_url: &str,
        strings: &BTreeMap<String, String>,
    ) -> Result<Self> {
        let base = normalize_base(base_url);
        let mut env = Environment::new();
        env.set_trim_blocks(true);
        env.set_lstrip_blocks(true);

        if views_dir.is_dir() {
            let mut files: Vec<_> = WalkDir::new(views_dir)
                .into_iter()
                .filter_map(|entry| entry.ok())
                .filter(|entry| entry.file_type().is_file())
                .map(|entry| entry.into_path())
                .collect();
            files.sort();
            for file in files {
                let rel = file
                    .strip_prefix(views_dir)
                    .map_err(Error::from)?
                    .to_string_lossy()
                    .replace('\\', "/");
                let source = std::fs::read_to_string(&file)?;
                env.add_template_owned(rel, source)
                    .map_err(|e| Error::msg(format!("{}: {e}", file.display())))?;
            }
        }

        let url_base = base.clone();
        // The result is escaped for an HTML attribute here, so templates can
        // print it with `{{ url(...) }}` without the `/` becoming `&#x2f;`.
        env.add_function("url", move |target: String| {
            minijinja::Value::from_safe_string(escape(&join_url(&url_base, &target)))
        });

        let link_base = base.clone();
        env.add_function(
            "link_to",
            move |label: String, target: String| -> minijinja::Value {
                let href = join_url(&link_base, &target);
                minijinja::Value::from_safe_string(format!(
                    "<a href=\"{}\">{}</a>",
                    escape(&href),
                    escape(&label)
                ))
            },
        );

        // `t('nav.home')` returns the translation of the selected language.
        // A missing key prints itself, so a site works before translations exist.
        let translations = strings.clone();
        env.add_function("t", move |key: String| {
            let value = translations.get(&key).cloned().unwrap_or(key);
            minijinja::Value::from_safe_string(escape(&value))
        });

        Ok(Self {
            env,
            base_url: base,
        })
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn has_template(&self, name: &str) -> bool {
        self.env.get_template(name).is_ok()
    }

    /// Render one template. `context` is a JSON value; `content_html` must be
    /// printed with the `safe` filter.
    pub fn render(&self, name: &str, context: &serde_json::Value) -> Result<String> {
        let template = self
            .env
            .get_template(name)
            .map_err(|e| Error::msg(format!("view `{name}` not found: {e}")))?;
        let value = minijinja::Value::from_serialize(context);
        template
            .render(value)
            .map_err(|e| Error::msg(format!("cannot render `{name}`: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    fn views() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("page.html"),
            "<a href=\"{{ url('/about') }}\">{{ link_to('Go', '/about#x') }}</a>",
        )
        .unwrap();
        dir
    }

    #[test]
    fn url_and_link_to_use_base_url() {
        let dir = views();
        let renderer = Renderer::new(dir.path(), "/repo", &BTreeMap::new()).unwrap();
        let html = renderer.render("page.html", &json!({})).unwrap();
        assert!(html.contains("href=\"/repo/about\""), "{html}");
        assert!(html.contains("<a href=\"/repo/about#x\">Go</a>"), "{html}");
    }

    #[test]
    fn url_does_not_escape_slashes() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("x.html"), "{{ url('/assets/style.css') }}").unwrap();
        let renderer = Renderer::new(dir.path(), "/", &BTreeMap::new()).unwrap();
        let html = renderer.render("x.html", &json!({})).unwrap();
        assert_eq!(html, "/assets/style.css");
    }

    #[test]
    fn root_base_is_unchanged() {
        let dir = views();
        let renderer = Renderer::new(dir.path(), "/", &BTreeMap::new()).unwrap();
        let html = renderer.render("page.html", &json!({})).unwrap();
        assert!(html.contains("href=\"/about\""), "{html}");
    }
}
