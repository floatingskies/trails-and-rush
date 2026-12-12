//! Load a site, render its routes and export `dist/`.

use crate::config::{titleize, Controller, Model, RouteDef, SiteConfig};
use crate::content::{markdown_to_html, read_markdown, split_front_matter, Item};
use crate::html::escape;
use crate::render::Renderer;
use crate::url::{join_url, normalize_base};
use crate::{Error, Result};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// A loaded collection: the model plus its sorted entries.
pub struct Collection {
    pub name: String,
    pub model: Model,
    pub items: Vec<Item>,
}

impl Collection {
    /// Url of one entry, from the model route (`/posts/:slug`).
    pub fn item_path(&self, item: &Item) -> String {
        bind_path(&self.model.route(&self.name), item)
            .unwrap_or_else(|_| format!("/{}/{}", self.name, item.slug))
    }
}

pub struct Site {
    pub root: PathBuf,
    pub config: SiteConfig,
    pub models: BTreeMap<String, Model>,
    pub controllers: BTreeMap<String, Controller>,
}

/// One rendered page, before it is written to disk.
pub struct Rendered {
    pub path: String,
    pub html: String,
}

pub struct BuildReport {
    pub base_url: String,
    pub files: Vec<String>,
    pub warnings: Vec<String>,
}

impl BuildReport {
    pub fn pages(&self) -> usize {
        self.files.iter().filter(|f| f.ends_with(".html")).count()
    }
}

impl Site {
    pub fn load(root: impl AsRef<Path>) -> Result<Self> {
        let root = root.as_ref().to_path_buf();
        let routes_path = root.join("config/routes.toml");
        if !routes_path.is_file() {
            return Err(Error::msg(format!(
                "no `config/routes.toml` in {} — run `rush init <name>` first, or run this command inside a site",
                root.display()
            )));
        }
        let config = SiteConfig::load(&routes_path)?;

        let mut controllers = BTreeMap::new();
        for (name, path) in toml_files(&root.join("app/controllers"))? {
            let text = std::fs::read_to_string(&path)?;
            let controller: Controller = toml::from_str(&text)
                .map_err(|e| Error::msg(format!("app/controllers/{name}.toml: {e}")))?;
            controllers.insert(name, controller);
        }

        let mut models = BTreeMap::new();
        for (name, path) in toml_files(&root.join("app/models"))? {
            let text = std::fs::read_to_string(&path)?;
            let model: Model = toml::from_str(&text)
                .map_err(|e| Error::msg(format!("app/models/{name}.toml: {e}")))?;
            models.insert(name, model);
        }

        Ok(Self {
            root,
            config,
            models,
            controllers,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Load every model and its entries. Missing directories produce warnings.
    pub fn collections(&self) -> Result<(BTreeMap<String, Collection>, Vec<String>)> {
        let mut out = BTreeMap::new();
        let mut warnings = Vec::new();
        for (name, model) in &self.models {
            let dir = self.root.join(model.source(name));
            let mut items = Vec::new();
            if dir.is_dir() {
                let mut files: Vec<PathBuf> = WalkDir::new(&dir)
                    .into_iter()
                    .filter_map(|entry| entry.ok())
                    .filter(|entry| entry.file_type().is_file())
                    .filter(|entry| {
                        entry
                            .path()
                            .extension()
                            .and_then(|ext| ext.to_str())
                            .map(|ext| ext.eq_ignore_ascii_case("md"))
                            .unwrap_or(false)
                    })
                    .map(|entry| entry.into_path())
                    .collect();
                files.sort();
                for file in files {
                    let slug = file
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .unwrap_or_default()
                        .to_string();
                    let raw = std::fs::read_to_string(&file)?;
                    let (data, body) = split_front_matter(&raw)
                        .map_err(|e| Error::msg(format!("{}: {e}", file.display())))?;
                    items.push(Item {
                        slug,
                        data,
                        html: markdown_to_html(&body),
                    });
                }
            } else {
                warnings.push(format!(
                    "collection `{name}`: content directory `{}` does not exist",
                    model.source(name)
                ));
            }
            items.sort_by(|a, b| {
                a.text(&model.sort_by)
                    .unwrap_or_default()
                    .cmp(&b.text(&model.sort_by).unwrap_or_default())
                    .then_with(|| a.slug.cmp(&b.slug))
            });
            if !model.ascending() {
                items.reverse();
            }
            out.insert(
                name.clone(),
                Collection {
                    name: name.clone(),
                    model: model.clone(),
                    items,
                },
            );
        }
        Ok((out, warnings))
    }

    /// Render every route. Returns pages and warnings; errors are fatal.
    pub fn render_all(&self, base_url: &str) -> Result<(Vec<Rendered>, Vec<String>)> {
        let base = normalize_base(base_url);
        let renderer = Renderer::new(&self.root.join("app/views"), &base)?;
        let (collections, mut warnings) = self.collections()?;
        let mut pages: Vec<Rendered> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();

        for route in &self.config.routes {
            let Some(controller) = self.controllers.get(&route.controller) else {
                warnings.push(format!(
                    "route `{}` points to the missing controller `app/controllers/{}.toml` — skipped",
                    route.path, route.controller
                ));
                continue;
            };

            let collection = controller
                .collection
                .as_ref()
                .and_then(|name| collections.get(name));
            if controller.collection.is_some() && collection.is_none() {
                warnings.push(format!(
                    "controller `{}` uses the missing model `app/models/{}.toml`",
                    route.controller,
                    controller.collection.clone().unwrap_or_default()
                ));
            }

            // A route marked dynamic_only depends on request data and cannot be
            // exported. Say so clearly instead of shipping a broken link.
            if controller.dynamic_only {
                warnings.push(format!(
                    "route `{}` is marked `dynamic_only = true`: it is NOT exported to dist/. \
                     A static host answers with 404.html for it; `rush serve` still renders it.",
                    route.path
                ));
                continue;
            }

            let params = route_params(&route.path);

            if params.is_empty() {
                let html = self.render_page_html(
                    &renderer,
                    route,
                    controller,
                    collection,
                    None,
                    &route.path,
                )?;
                if seen.insert(route.path.clone()) {
                    pages.push(Rendered {
                        path: route.path.clone(),
                        html,
                    });
                } else {
                    warnings.push(format!("duplicate route `{}` ignored", route.path));
                }
                continue;
            }

            let Some(collection) = collection else {
                warnings.push(format!(
                    "route `{}` has parameters but controller `{}` has no `collection`, so it cannot be \
                     exported statically. Add `collection = \"...\"` or set `dynamic_only = true`.",
                    route.path, route.controller
                ));
                continue;
            };

            for item in &collection.items {
                let path = match bind_path(&route.path, item) {
                    Ok(path) => path,
                    Err(param) => {
                        warnings.push(format!(
                            "skipped `{}`: entry `{}` has no `{param}` value in its front matter",
                            route.path, item.slug
                        ));
                        continue;
                    }
                };
                let html = self.render_page_html(
                    &renderer,
                    route,
                    controller,
                    Some(collection),
                    Some(item),
                    &path,
                )?;
                if seen.insert(path.clone()) {
                    pages.push(Rendered { path, html });
                } else {
                    warnings.push(format!("duplicate output path `{path}` ignored"));
                }
            }
        }

        Ok((pages, warnings))
    }

    /// Build the whole static site into `dist/`.
    pub fn build(&self, base_url: Option<&str>) -> Result<BuildReport> {
        let base = normalize_base(base_url.unwrap_or(&self.config.base_url));
        let (pages, mut warnings) = self.render_all(&base)?;

        let dist = self.root.join("dist");
        if dist.exists() {
            std::fs::remove_dir_all(&dist)?;
        }
        std::fs::create_dir_all(&dist)?;

        let public = self.root.join("public");
        if public.is_dir() {
            copy_tree(&public, &dist)?;
        }

        let mut files = Vec::new();
        for page in &pages {
            let rel = output_path(&page.path)?;
            let target = dist.join(&rel);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&target, &page.html)?;
            files.push(rel.to_string_lossy().replace('\\', "/"));
        }

        // GitHub Pages and GitLab Pages both serve /404.html for unknown urls.
        std::fs::write(dist.join("404.html"), self.render_404(&base)?)?;
        files.push("404.html".to_string());

        // GitHub Pages runs Jekyll unless this file exists; Jekyll would drop
        // files and directories that start with an underscore.
        std::fs::write(dist.join(".nojekyll"), "")?;

        for route in self.config.nav_routes() {
            if !pages.iter().any(|page| page.path == route.path) {
                warnings.push(format!(
                    "navigation route `{}` was not rendered; its link will 404",
                    route.path
                ));
            }
        }

        files.sort();
        Ok(BuildReport {
            base_url: base,
            files,
            warnings,
        })
    }

    /// Render the 404 page, using `app/views/pages/404.html` when it exists.
    pub fn render_404(&self, base_url: &str) -> Result<String> {
        let base = normalize_base(base_url);
        let renderer = Renderer::new(&self.root.join("app/views"), &base)?;
        let context = json!({
            "site": self.site_json(&base),
            "page": {
                "title": "Page not found",
                "description": "",
                "path": "/404",
                "url": join_url(&base, "/404"),
            },
            "nav": self.nav_json(&base, None),
            "items": [],
            "item": Value::Null,
            "collection": Value::Null,
            "content_html": "",
        });
        if renderer.has_template("pages/404.html") {
            renderer.render("pages/404.html", &context)
        } else {
            Ok(format!(
                "<!doctype html><html lang=\"{lang}\"><head><meta charset=\"utf-8\">\
                 <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
                 <title>Page not found · {title}</title>\
                 <link rel=\"stylesheet\" href=\"{css}\"></head>\
                 <body><main style=\"max-width:40rem;margin:4rem auto;font-family:system-ui,sans-serif;padding:0 1rem\">\
                 <h1>Page not found</h1><p>The page you asked for does not exist.</p>\
                 <p><a href=\"{home}\">Go home</a></p></main></body></html>",
                lang = escape(&self.config.lang),
                title = escape(&self.config.title),
                css = join_url(&base, "/assets/style.css"),
                home = join_url(&base, "/"),
            ))
        }
    }

    /// Render one route for the dev server. `None` means "not found".
    pub fn render_page(&self, request_path: &str, base_url: &str) -> Result<Option<Rendered>> {
        let base = normalize_base(base_url);
        let renderer = Renderer::new(&self.root.join("app/views"), &base)?;
        let (collections, _) = self.collections()?;
        let path = normalize_request(request_path);

        for route in &self.config.routes {
            let Some(controller) = self.controllers.get(&route.controller) else {
                continue;
            };
            let collection = controller
                .collection
                .as_ref()
                .and_then(|name| collections.get(name));
            let params = route_params(&route.path);

            if params.is_empty() {
                if normalize_request(&route.path) == path {
                    return Ok(Some(Rendered {
                        path: route.path.clone(),
                        html: self.render_page_html(
                            &renderer,
                            route,
                            controller,
                            collection,
                            None,
                            &route.path,
                        )?,
                    }));
                }
                continue;
            }

            let Some(captures) = match_pattern(&route.path, &path) else {
                continue;
            };
            let Some(collection) = collection else {
                continue;
            };
            let item = collection.items.iter().find(|item| {
                captures
                    .iter()
                    .all(|(name, value)| item_field(item, name).as_deref() == Some(value.as_str()))
            });
            if let Some(item) = item {
                return Ok(Some(Rendered {
                    path: path.clone(),
                    html: self.render_page_html(
                        &renderer,
                        route,
                        controller,
                        Some(collection),
                        Some(item),
                        &path,
                    )?,
                }));
            }
        }
        Ok(None)
    }

    /// Render one page of a route with its own context.
    #[allow(clippy::too_many_arguments)]
    fn render_page_html(
        &self,
        renderer: &Renderer,
        route: &RouteDef,
        controller: &Controller,
        collection: Option<&Collection>,
        item: Option<&Item>,
        path: &str,
    ) -> Result<String> {
        let context = self.context(renderer, route, controller, collection, item, path)?;
        renderer.render(&controller.template, &context)
    }

    fn site_json(&self, base: &str) -> Value {
        json!({
            "title": self.config.title,
            "description": self.config.description,
            "lang": self.config.lang,
            "base_url": base,
            "url": "/",
        })
    }

    fn nav_json(&self, base: &str, active: Option<&str>) -> Vec<Value> {
        self.config
            .nav_routes()
            .map(|route| {
                json!({
                    "title": route.title.clone().unwrap_or_else(|| titleize(&route.controller)),
                    "path": route.path,
                    "url": join_url(base, &route.path),
                    "active": Some(route.path.as_str()) == active,
                })
            })
            .collect()
    }

    fn item_json(&self, item: &Item, path: &str) -> Value {
        let mut data = item.data.clone();
        data.insert("slug".into(), json!(item.slug));
        // Site-relative url: templates pass it through `url()`.
        data.insert("url".into(), json!(path));
        data.entry("title")
            .or_insert_with(|| json!(titleize(&item.slug)));
        data.insert("summary".into(), json!(item.summary()));
        Value::Object(data)
    }

    #[allow(clippy::too_many_arguments)]
    fn context(
        &self,
        renderer: &Renderer,
        route: &RouteDef,
        controller: &Controller,
        collection: Option<&Collection>,
        item: Option<&Item>,
        rendered_path: &str,
    ) -> Result<Value> {
        let base = renderer.base_url();
        let title = item
            .and_then(|item| item.text("title"))
            .or_else(|| route.title.clone())
            .unwrap_or_else(|| self.config.title.clone());
        let description = route
            .description
            .clone()
            .or_else(|| item.and_then(|item| item.text("summary")))
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| self.config.description.clone());

        let items: Vec<Value> = match collection {
            Some(collection) => collection
                .items
                .iter()
                .map(|item| {
                    let path = collection.item_path(item);
                    self.item_json(item, &path)
                })
                .collect(),
            None => Vec::new(),
        };

        // A detail page renders the Markdown body of its entry; a page can also
        // render a Markdown file named by `content` in its controller.
        let content_html = match controller.content.as_ref() {
            Some(rel) => {
                let path = self.root.join(rel);
                if path.is_file() {
                    read_markdown(&path)?
                } else {
                    String::new()
                }
            }
            None => item.map(|item| item.html.clone()).unwrap_or_default(),
        };

        let collection_json = collection.map(|collection| {
            json!({
                "name": collection.name,
                "title": collection.model.title.clone().unwrap_or_else(|| titleize(&collection.name)),
                "count": collection.items.len(),
            })
        });

        Ok(json!({
            "site": self.site_json(base),
            "page": {
                "title": title,
                "description": description,
                "path": rendered_path,
                "url": join_url(base, rendered_path),
            },
            "nav": self.nav_json(base, Some(route.path.as_str())),
            "items": items,
            "item": item.map(|item| self.item_json(item, rendered_path)).unwrap_or(Value::Null),
            "collection": collection_json.unwrap_or(Value::Null),
            "content_html": content_html,
        }))
    }
}

/// Fill the parameters of a route with the values of one entry.
/// Returns the missing parameter name when a value is absent.
pub fn bind_path(route: &str, item: &Item) -> std::result::Result<String, String> {
    let mut path = route.to_string();
    for param in route_params(route) {
        let value = item_field(item, &param).ok_or_else(|| param.clone())?;
        path = path.replace(&format!(":{param}"), &value);
    }
    Ok(path)
}

/// Parameters of a route: `/posts/:slug` -> `["slug"]`.
pub fn route_params(path: &str) -> Vec<String> {
    path.split('/')
        .filter_map(|segment| segment.strip_prefix(':').map(|name| name.to_string()))
        .collect()
}

/// Read one front matter field, with `slug` always available.
pub fn item_field(item: &Item, name: &str) -> Option<String> {
    if name == "slug" {
        return Some(item.slug.clone());
    }
    item.text(name)
}

/// Map a route path to its file inside `dist/`: `/posts/x` -> `posts/x/index.html`.
pub fn output_path(route_path: &str) -> Result<PathBuf> {
    let path = route_path
        .split(['?', '#'])
        .next()
        .unwrap_or("/")
        .trim_matches('/');
    if path.is_empty() {
        return Ok(PathBuf::from("index.html"));
    }
    let mut out = PathBuf::new();
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(Error::msg(format!(
                "invalid route path `{route_path}`: it must stay inside the site"
            )));
        }
        out.push(segment);
    }
    out.push("index.html");
    Ok(out)
}

fn normalize_request(path: &str) -> String {
    let path = path.split(['?', '#']).next().unwrap_or("/");
    let mut out = path.to_string();
    if !out.starts_with('/') {
        out.insert(0, '/');
    }
    while out.len() > 1 && out.ends_with('/') {
        out.pop();
    }
    out
}

/// Match `/posts/:slug` against `/posts/welcome` -> `[("slug", "welcome")]`.
fn match_pattern(pattern: &str, path: &str) -> Option<Vec<(String, String)>> {
    let pattern_segments: Vec<&str> = pattern.trim_matches('/').split('/').collect();
    let path_segments: Vec<&str> = path.trim_matches('/').split('/').collect();
    if pattern_segments.len() != path_segments.len() {
        return None;
    }
    let mut captures = Vec::new();
    for (pattern_segment, path_segment) in pattern_segments.iter().zip(path_segments.iter()) {
        if let Some(name) = pattern_segment.strip_prefix(':') {
            if path_segment.is_empty() {
                return None;
            }
            captures.push((name.to_string(), (*path_segment).to_string()));
        } else if pattern_segment != path_segment {
            return None;
        }
    }
    Some(captures)
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    for entry in WalkDir::new(from)
        .into_iter()
        .filter_map(|entry| entry.ok())
    {
        let rel = entry.path().strip_prefix(from).map_err(Error::from)?;
        if rel.as_os_str().is_empty() {
            continue;
        }
        let target = to.join(rel);
        if entry.file_type().is_dir() {
            std::fs::create_dir_all(&target)?;
        } else {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

fn toml_files(dir: &Path) -> Result<Vec<(String, PathBuf)>> {
    let mut out = Vec::new();
    if !dir.is_dir() {
        return Ok(out);
    }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("toml") {
            continue;
        }
        let name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default()
            .to_string();
        out.push((name, path));
    }
    out.sort();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_map_to_clean_urls() {
        assert_eq!(output_path("/").unwrap(), PathBuf::from("index.html"));
        assert_eq!(
            output_path("/about").unwrap(),
            PathBuf::from("about/index.html")
        );
        assert_eq!(
            output_path("/posts/my-post/").unwrap(),
            PathBuf::from("posts/my-post/index.html")
        );
        assert!(output_path("/../etc").is_err());
    }

    #[test]
    fn params_and_patterns() {
        assert_eq!(route_params("/posts/:slug"), vec!["slug".to_string()]);
        assert!(route_params("/about").is_empty());
        let captures = match_pattern("/posts/:slug", "/posts/welcome").unwrap();
        assert_eq!(captures, vec![("slug".to_string(), "welcome".to_string())]);
        assert!(match_pattern("/posts/:slug", "/posts/welcome/edit").is_none());
    }
}
