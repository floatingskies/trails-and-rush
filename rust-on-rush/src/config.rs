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
