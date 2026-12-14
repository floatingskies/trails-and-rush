//! Site configuration: routes, controllers and collection models.

use crate::Result;
use serde::Deserialize;
use std::path::Path;

fn default_base_url() -> String {
    "/".to_string()
}

fn default_title() -> String {
    "My Site".to_string()
}

fn default_lang() -> String {
    "en".to_string()
}

/// `config/routes.toml`
#[derive(Debug, Clone, Deserialize)]
pub struct SiteConfig {
    #[serde(default = "default_base_url")]
    pub base_url: String,
    #[serde(default = "default_title")]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_lang")]
    pub lang: String,
    /// Absolute public address of the site root, for example
    /// `https://user.github.io/repo`. When set, `build` writes `sitemap.xml`
    /// and `robots.txt`.
    #[serde(default)]
    pub url: Option<String>,
    /// Languages the site is published in. Empty means one language.
    #[serde(default)]
    pub languages: Vec<String>,
    /// Language served at the site root. Other languages get a prefix.
    #[serde(default = "default_lang")]
    pub default_language: String,
    /// Language of the Markdown content (one language, many interfaces).
    #[serde(default = "default_lang")]
    pub content_language: String,
    #[serde(default)]
    pub routes: Vec<RouteDef>,
}

impl SiteConfig {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)?;
        Ok(toml::from_str(&text)?)
    }

    /// Route used for the navigation bar.
    pub fn nav_routes(&self) -> impl Iterator<Item = &RouteDef> {
        self.routes.iter().filter(|route| route.nav)
    }

    /// Languages to render, always including the default one first.
    pub fn language_list(&self) -> Vec<String> {
        let mut list = Vec::new();
        list.push(self.default_language.clone());
        for code in &self.languages {
            if !list.contains(code) {
                list.push(code.clone());
            }
        }
        list
    }

    /// Prefix of a language: empty for the default language.
    pub fn prefix(&self, lang: &str) -> String {
        if lang == self.default_language {
            String::new()
        } else {
            format!("/{lang}")
        }
    }
}

/// Native name of a language code, shown in the language switcher.
pub fn language_label(code: &str) -> String {
    match code {
        "en" => "English",
        "pt" => "Português",
        "es" => "Español",
        "ja" => "日本語",
        "zh" => "中文",
        "de" => "Deutsch",
        "fr" => "Français",
        "it" => "Italiano",
        other => other,
    }
    .to_string()
}

/// One entry of `[[routes]]`.
#[derive(Debug, Clone, Deserialize)]
pub struct RouteDef {
    pub path: String,
    pub controller: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub nav: bool,
}

/// `app/controllers/<name>.toml`
#[derive(Debug, Clone, Deserialize)]
pub struct Controller {
    /// View name relative to `app/views/`, for example `pages/about.html`.
    pub template: String,
    /// Optional collection model (a file in `app/models/`).
    #[serde(default)]
    pub collection: Option<String>,
    /// Optional Markdown file rendered into `content_html`.
    #[serde(default)]
    pub content: Option<String>,
    /// Routes that cannot be exported statically (query strings, request data).
    #[serde(default)]
    pub dynamic_only: bool,
}

/// `app/models/<name>.toml`
#[derive(Debug, Clone, Deserialize)]
pub struct Model {
    /// Directory with the Markdown entries. Defaults to `content/<name>`.
    #[serde(default)]
    pub source: Option<String>,
    /// Url of one entry. Defaults to `/<name>/:slug`.
    #[serde(default)]
    pub route: Option<String>,
    /// Front matter field used for sorting. Defaults to `date`.
    #[serde(default = "default_sort_by")]
    pub sort_by: String,
    /// `asc` or `desc`. Defaults to `desc`.
    #[serde(default = "default_order")]
    pub order: String,
    /// Optional collection title, used by generated views.
    #[serde(default)]
    pub title: Option<String>,
    /// Entries per page. Unset means one long list.
    #[serde(default)]
    pub per_page: Option<usize>,
    /// Path of the tag pages, for example `/tags`. Unset means no tag pages.
    #[serde(default)]
    pub tags: Option<String>,
    /// Write an Atom feed of this collection at `/feed.xml`.
    #[serde(default)]
    pub feed: bool,
}

fn default_sort_by() -> String {
    "date".to_string()
}

fn default_order() -> String {
    "desc".to_string()
}

impl Model {
    pub fn source(&self, name: &str) -> String {
        self.source
            .clone()
            .unwrap_or_else(|| format!("content/{name}"))
    }

    pub fn route(&self, name: &str) -> String {
        self.route
            .clone()
            .unwrap_or_else(|| format!("/{name}/:slug"))
    }

    pub fn ascending(&self) -> bool {
        self.order.eq_ignore_ascii_case("asc")
    }
}

/// Turn `contact-us` / `contact_us` into `Contact Us`.
pub fn titleize(slug: &str) -> String {
    slug.split(['-', '_'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
