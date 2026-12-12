//! Rust on Rush — a small web framework and static site generator built on
//! convention over configuration.
//!
//! The crate is split in the same layers as the generated site:
//!
//! * [`config`] — `config/routes.toml`, controllers and collection models.
//! * [`content`] — Markdown files with front matter.
//! * [`render`] — Jinja-style templates plus the mandatory `url()` helper.
//! * [`site`] — loads a site, renders routes and exports `dist/`.
//! * [`server`] — the development server used by `rush serve`.
//! * [`scaffold`] — `rush init`, `rush generate page`, `rush generate collection`.
//! * [`url`] — `base_url` aware link resolution.

pub mod config;
pub mod content;
pub mod html;
pub mod render;
pub mod scaffold;
pub mod server;
pub mod site;
pub mod url;

use std::fmt;

/// Framework error type. Everything that can fail in a user project is one of
/// these variants, so the CLI can print a single readable message.
#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Toml(toml::de::Error),
    Yaml(serde_yaml::Error),
    Json(serde_json::Error),
    Template(minijinja::Error),
    Msg(String),
}

impl Error {
    pub fn msg(message: impl Into<String>) -> Self {
        Error::Msg(message.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "io error: {e}"),
            Error::Toml(e) => write!(f, "toml error: {e}"),
            Error::Yaml(e) => write!(f, "yaml error: {e}"),
            Error::Json(e) => write!(f, "json error: {e}"),
            Error::Template(e) => write!(f, "template error: {e}"),
            Error::Msg(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

impl From<std::path::StripPrefixError> for Error {
    fn from(e: std::path::StripPrefixError) -> Self {
        Error::Msg(format!("path error: {e}"))
    }
}

impl From<toml::de::Error> for Error {
    fn from(e: toml::de::Error) -> Self {
        Error::Toml(e)
    }
}

impl From<serde_yaml::Error> for Error {
    fn from(e: serde_yaml::Error) -> Self {
        Error::Yaml(e)
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Json(e)
    }
}

impl From<minijinja::Error> for Error {
    fn from(e: minijinja::Error) -> Self {
        Error::Template(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// `base_url` aware link resolution, re-exported for convenience.
pub use url::{join_url, normalize_base};
