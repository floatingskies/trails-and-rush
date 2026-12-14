//! Load a site, render its routes and export `dist/`.

use crate::config::{titleize, Controller, Model, RouteDef, SiteConfig};
use crate::content::{item_tags, markdown_to_html, read_markdown, split_front_matter, Item};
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

/// One page of a list route: a chunk of a collection, a tag or a tag index.
#[derive(Default, Clone)]
pub struct ListPage {
    pub path: String,
    pub items: Vec<Item>,
    pub template: String,
    pub page: usize,
    pub page_count: usize,
    pub page_urls: Vec<String>,
    pub prev_url: Option<String>,
    pub next_url: Option<String>,
    pub tag: Option<String>,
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
    /// Entries with `draft: true` are skipped unless `include_drafts` is set,
    /// which `rush serve` does so previews show work in progress.
    pub fn collections(
        &self,
        include_drafts: bool,
        lang: &str,
    ) -> Result<(BTreeMap<String, Collection>, Vec<String>)> {
        let language = lang;
        let mut out = BTreeMap::new();
        let mut warnings = Vec::new();
        for (name, model) in &self.models {
            let dir = self.root.join(model.source(name));
            let mut items = Vec::new();
            let mut drafts = 0usize;
            let mut variants: BTreeMap<String, BTreeMap<String, Item>> = BTreeMap::new();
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
                    let raw = std::fs::read_to_string(&file)?;
                    let (data, body) = split_front_matter(&raw)
                        .map_err(|e| Error::msg(format!("{}: {e}", file.display())))?;
                    let declared = data
                        .get("slug")
                        .and_then(|value| value.as_str())
                        .map(|value| value.trim().to_string())
                        .filter(|value| !value.is_empty());
                    let (slug, file_lang) = match declared {
                        Some(slug) => (slug, self.config.content_language.clone()),
                        None => {
                            let (slug, file_lang) = split_entry_language(
                                &entry_slug(&file, &dir),
                                &self.config.language_list(),
                            );
                            let file_lang = if file_lang.is_empty() {
                                self.config.content_language.clone()
                            } else {
                                file_lang
                            };
                            (slug, file_lang)
                        }
                    };
                    variants.entry(slug.clone()).or_default().insert(
                        file_lang,
                        Item {
                            slug,
                            data,
                            html: markdown_to_html(&body),
                            ..Item::default()
                        },
                    );
                }

                for by_lang in variants.into_values() {
                    let Some(mut item) = by_lang
                        .get(language)
                        .or_else(|| by_lang.get(&self.config.content_language))
                        .or_else(|| by_lang.values().next())
                        .cloned()
                    else {
                        continue;
                    };
                    if item.is_draft() && !include_drafts {
                        drafts += 1;
                        continue;
                    }
                    item.languages = by_lang.keys().cloned().collect();
                    items.push(item);
                }
            } else {
                warnings.push(format!(
                    "collection `{name}`: content directory `{}` does not exist",
                    model.source(name)
                ));
            }
            if drafts > 0 {
                let word = if drafts == 1 { "entry" } else { "entries" };
                warnings.push(format!(
                    "collection `{name}`: skipped {drafts} draft {word} (`draft: true`); \
                     `rush serve` still shows them"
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

    /// Render every route, once per configured language. The default language
    /// keeps the plain paths; the others live under `/<lang>`.
    pub fn render_all(&self, base_url: &str) -> Result<(Vec<Rendered>, Vec<String>)> {
        let base = normalize_base(base_url);
        let (_, mut warnings) = self.collections(false, &self.config.default_language)?;
        let mut pages: Vec<Rendered> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();

        for lang in self.config.language_list() {
            let (collections, _) = self.collections(false, &lang)?;
            let strings = self.strings_for(&lang);
            let renderer = Renderer::new(&self.root.join("app/views"), &base, &strings)?;
            let prefix = self.config.prefix(&lang);
            let mut lang_warnings: Vec<String> = Vec::new();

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
                    for info in self.list_pages(collection, route, controller, &prefix) {
                        if info.template != controller.template
                            && !renderer.has_template(&info.template)
                        {
                            lang_warnings.push(format!(
                                "no `app/views/{}` for the tag pages of `{}` — skipped",
                                info.template, route.path
                            ));
                            continue;
                        }
                        let out = info.path.clone();
                        let logical = out
                            .strip_prefix(prefix.as_str())
                            .unwrap_or(&out)
                            .to_string();
                        let html = self.render_page_html(
                            &renderer,
                            route,
                            controller,
                            collection,
                            None,
                            &out,
                            &logical,
                            &lang,
                            Some(&info),
                        )?;
                        if seen.insert(out.clone()) {
                            pages.push(Rendered { path: out, html });
                        } else {
                            lang_warnings.push(format!("duplicate output path `{out}` ignored"));
                        }
                    }
                    continue;
                }

                let Some(collection) = collection else {
                    lang_warnings.push(format!(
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
                            lang_warnings.push(format!(
                            "skipped `{}`: entry `{}` has no `{param}` value in its front matter",
                            route.path, item.slug
                        ));
                            continue;
                        }
                    };
                    let out = format!("{prefix}{path}");
                    let html = self.render_page_html(
                        &renderer,
                        route,
                        controller,
                        Some(collection),
                        Some(item),
                        &out,
                        &path,
                        &lang,
                        None,
                    )?;
                    if seen.insert(out.clone()) {
                        pages.push(Rendered { path: out, html });
                    } else {
                        lang_warnings.push(format!("duplicate output path `{out}` ignored"));
                    }
                }
            }

            if lang == self.config.default_language {
                warnings.append(&mut lang_warnings);
            }
        }

        Ok((pages, warnings))
    }

    /// Translations of one language, filled in from the default language.
    pub fn strings_for(&self, lang: &str) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        if self.config.default_language != lang {
            out.extend(self.read_locale(&self.config.default_language));
        }
        out.extend(self.read_locale(lang));
        out
    }

    fn read_locale(&self, lang: &str) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        let path = self.root.join(format!("config/locales/{lang}.toml"));
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(value) = text.parse::<toml::Value>() {
                flatten_locale("", &value, &mut out);
            }
        }
        out
    }

    /// Split `/pt/guide` into `("pt", "/guide")`. Unprefixed paths use the
    /// default language.
    fn split_language(&self, path: &str) -> (String, String) {
        let path = normalize_request(path);
        let mut segments = path.trim_matches('/').splitn(2, '/');
        let first = segments.next().unwrap_or("");
        let rest = segments.next().unwrap_or("");
        let languages = self.config.language_list();
        if first != self.config.default_language && languages.iter().any(|l| l == first) {
            (first.to_string(), format!("/{rest}"))
        } else {
            (self.config.default_language.clone(), path)
        }
    }

    /// Build the whole static site into `dist/`.
    pub fn build(&self, base_url: Option<&str>) -> Result<BuildReport> {
        let base = normalize_base(base_url.unwrap_or(&self.config.base_url));
        let (pages, mut warnings) = self.render_all(&base)?;

        let dist = self.root.join("dist");
        std::fs::create_dir_all(&dist)?;

        let mut files = Vec::new();
        let mut written: HashSet<PathBuf> = HashSet::new();

        let public = self.root.join("public");
        if public.is_dir() {
            for entry in WalkDir::new(&public)
                .into_iter()
                .filter_map(|entry| entry.ok())
                .filter(|entry| entry.file_type().is_file())
            {
                let rel = entry
                    .path()
                    .strip_prefix(&public)
                    .map_err(Error::from)?
                    .to_path_buf();
                written.insert(rel.clone());
                write_if_changed(&dist.join(&rel), &std::fs::read(entry.path())?)?;
            }
        }

        for page in &pages {
            let rel = output_path(&page.path)?;
            write_if_changed(&dist.join(&rel), page.html.as_bytes())?;
            written.insert(rel.clone());
            files.push(rel.to_string_lossy().replace('\\', "/"));
        }

        // GitHub Pages and GitLab Pages both serve /404.html for unknown urls.
        write_if_changed(&dist.join("404.html"), self.render_404(&base)?.as_bytes())?;
        written.insert(PathBuf::from("404.html"));
        files.push("404.html".to_string());

        // GitHub Pages runs Jekyll unless this file exists; Jekyll would drop
        // files and directories that start with an underscore.
        write_if_changed(&dist.join(".nojekyll"), b"")?;
        written.insert(PathBuf::from(".nojekyll"));

        // A sitemap and a robots.txt need the absolute address of the site.
        // Without `url` in config/routes.toml there is nothing honest to write.
        if let Some(url) = self
            .config
            .url
            .as_deref()
            .map(|url| url.trim_end_matches('/'))
            .filter(|url| !url.is_empty())
        {
            write_if_changed(
                &dist.join("sitemap.xml"),
                self.render_sitemap(url, &pages).as_bytes(),
            )?;
            written.insert(PathBuf::from("sitemap.xml"));
            files.push("sitemap.xml".to_string());
            write_if_changed(
                &dist.join("robots.txt"),
                format!("User-agent: *\nAllow: /\n\nSitemap: {url}/sitemap.xml\n").as_bytes(),
            )?;
            written.insert(PathBuf::from("robots.txt"));
            files.push("robots.txt".to_string());

            if let Some(feed) = self.feed_collection()? {
                write_if_changed(
                    &dist.join("feed.xml"),
                    self.render_feed(url, &feed).as_bytes(),
                )?;
                written.insert(PathBuf::from("feed.xml"));
                files.push("feed.xml".to_string());
            }
        }

        // Remove files this build did not write, then prune empty folders.
        for entry in WalkDir::new(&dist).contents_first(true) {
            let entry = entry.map_err(|e| Error::msg(e.to_string()))?;
            let rel = entry.path().strip_prefix(&dist).map_err(Error::from)?;
            if entry.file_type().is_file() {
                if !written.contains(rel) {
                    std::fs::remove_file(entry.path())?;
                }
            } else if entry.file_type().is_dir()
                && !rel.as_os_str().is_empty()
                && std::fs::read_dir(entry.path())?.next().is_none()
            {
                std::fs::remove_dir(entry.path())?;
            }
        }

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

    /// Sitemap of every exported page, using the absolute site address.
    fn render_sitemap(&self, absolute: &str, pages: &[Rendered]) -> String {
        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
        );
        let mut sorted: Vec<&Rendered> = pages.iter().collect();
        sorted.sort_by(|a, b| a.path.cmp(&b.path));
        for page in sorted {
            out.push_str(&format!(
                "  <url><loc>{}</loc></url>\n",
                escape(&format!("{absolute}{}", page.path))
            ));
        }
        out.push_str("</urlset>\n");
        out
    }

    /// First collection marked `feed = true`, if any.
    fn feed_collection(&self) -> Result<Option<Collection>> {
        let (collections, _) = self.collections(false, &self.config.default_language)?;
        Ok(collections
            .into_values()
            .find(|collection| collection.model.feed && !collection.items.is_empty()))
    }

    /// Atom feed of the newest entries, with absolute links.
    fn render_feed(&self, absolute: &str, collection: &Collection) -> String {
        let items: Vec<&Item> = collection.items.iter().take(20).collect();
        let updated = items
            .first()
            .map(|item| feed_timestamp(item.text("date").as_deref()))
            .unwrap_or_else(|| feed_timestamp(None));
        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
             <feed xmlns=\"http://www.w3.org/2005/Atom\">\n",
        );
        out.push_str(&format!(
            "  <title>{}</title>\n",
            escape(&self.config.title)
        ));
        out.push_str(&format!("  <link href=\"{}/\"/>\n", escape(absolute)));
        out.push_str(&format!(
            "  <link rel=\"self\" href=\"{}/feed.xml\"/>\n",
            escape(absolute)
        ));
        out.push_str(&format!("  <id>{}/</id>\n", escape(absolute)));
        out.push_str(&format!(
            "  <subtitle>{}</subtitle>\n",
            escape(&self.config.description)
        ));
        out.push_str(&format!("  <updated>{updated}</updated>\n"));
        for item in items {
            let link = format!("{absolute}{}", collection.item_path(item));
            let title = item.text("title").unwrap_or_else(|| titleize(&item.slug));
            out.push_str("  <entry>\n");
            out.push_str(&format!("    <title>{}</title>\n", escape(&title)));
            out.push_str(&format!("    <link href=\"{}\"/>\n", escape(&link)));
            out.push_str(&format!("    <id>{}</id>\n", escape(&link)));
            out.push_str(&format!(
                "    <updated>{}</updated>\n",
                feed_timestamp(item.text("date").as_deref())
            ));
            out.push_str(&format!(
                "    <summary>{}</summary>\n",
                escape(&item.summary())
            ));
            out.push_str("  </entry>\n");
        }
        out.push_str("</feed>\n");
        out
    }

    /// Render the 404 page, using `app/views/pages/404.html` when it exists.
    pub fn render_404(&self, base_url: &str) -> Result<String> {
        let base = normalize_base(base_url);
        let lang = self.config.default_language.clone();
        let renderer = Renderer::new(
            &self.root.join("app/views"),
            &base,
            &self.strings_for(&lang),
        )?;
        let context = json!({
            "lang": lang,
            "content_lang": self.config.content_language,
            "translated": lang == self.config.content_language,
            "languages": self.languages_json("/404", &lang),
            "site": self.site_json(&base, &lang),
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
        let (lang, path) = self.split_language(request_path);
        let renderer = Renderer::new(
            &self.root.join("app/views"),
            &base,
            &self.strings_for(&lang),
        )?;
        let (collections, _) = self.collections(true, &lang)?;
        let path = normalize_request(&path);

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
                let prefix = self.config.prefix(&lang);
                for info in self.list_pages(collection, route, controller, &prefix) {
                    if normalize_request(&info.path) != path {
                        continue;
                    }
                    if info.template != controller.template
                        && !renderer.has_template(&info.template)
                    {
                        continue;
                    }
                    let out = normalize_request(request_path);
                    let logical = info
                        .path
                        .strip_prefix(prefix.as_str())
                        .unwrap_or(&info.path)
                        .to_string();
                    return Ok(Some(Rendered {
                        path: out.clone(),
                        html: self.render_page_html(
                            &renderer,
                            route,
                            controller,
                            collection,
                            None,
                            &out,
                            &logical,
                            &lang,
                            Some(&info),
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
                        &normalize_request(request_path),
                        &path,
                        &lang,
                        None,
                    )?,
                }));
            }
        }
        Ok(None)
    }

    /// Every page a list route exports: its chunks and its tag pages.
    fn list_pages(
        &self,
        collection: Option<&Collection>,
        route: &RouteDef,
        controller: &Controller,
        prefix: &str,
    ) -> Vec<ListPage> {
        let base_path = format!("{prefix}{}", route.path);
        let Some(collection) = collection else {
            return vec![ListPage {
                path: base_path,
                template: controller.template.clone(),
                page: 1,
                page_count: 1,
                ..ListPage::default()
            }];
        };

        let model = &collection.model;
        let items = &collection.items;
        let per_page = model.per_page.unwrap_or(0);
        let chunks: Vec<&[Item]> = if per_page > 0 && items.len() > per_page {
            items.chunks(per_page).collect()
        } else {
            vec![items.as_slice()]
        };
        let count = chunks.len().max(1);
        let urls: Vec<String> = (1..=count)
            .map(|number| {
                if number == 1 {
                    base_path.clone()
                } else {
                    format!("{base_path}/page/{number}")
                }
            })
            .collect();
        let groups = if model.tags.is_some() {
            tag_groups(collection)
        } else {
            Vec::new()
        };

        let mut pages: Vec<ListPage> = Vec::new();
        for (index, chunk) in chunks.iter().enumerate() {
            let number = index + 1;
            pages.push(ListPage {
                path: urls[index].clone(),
                items: chunk.to_vec(),
                template: controller.template.clone(),
                page: number,
                page_count: count,
                page_urls: urls.clone(),
                prev_url: if number > 1 {
                    Some(urls[index - 1].clone())
                } else {
                    None
                },
                next_url: if number < count {
                    Some(urls[index + 1].clone())
                } else {
                    None
                },
                tag: None,
            });
        }

        if let Some(tag_root) = model.tags.as_deref().filter(|_| !groups.is_empty()) {
            let tag_prefix = format!("{prefix}{tag_root}");
            pages.push(ListPage {
                path: tag_prefix.clone(),
                template: "pages/tags.html".to_string(),
                page: 1,
                page_count: 1,
                ..ListPage::default()
            });
            for (name, slug, entries) in groups {
                pages.push(ListPage {
                    path: format!("{tag_prefix}/{slug}"),
                    items: entries,
                    template: "pages/tag.html".to_string(),
                    page: 1,
                    page_count: 1,
                    tag: Some(name),
                    ..ListPage::default()
                });
            }
        }
        pages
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
        rendered_path: &str,
        logical_path: &str,
        lang: &str,
        page_info: Option<&ListPage>,
    ) -> Result<String> {
        let context = self.context(
            renderer,
            route,
            controller,
            collection,
            item,
            rendered_path,
            logical_path,
            lang,
            page_info,
        )?;
        let template = page_info
            .map(|info| info.template.as_str())
            .unwrap_or(controller.template.as_str());
        renderer.render(template, &context)
    }

    fn site_json(&self, base: &str, lang: &str) -> Value {
        json!({
            "title": self.config.title,
            "description": self.config.description,
            "lang": lang,
            "content_language": self.config.content_language,
            "base_url": base,
            "url": self.config.url.as_deref().unwrap_or("").trim_end_matches('/'),
        })
    }

    /// One entry per language, linked to the same page in that language.
    fn languages_json(&self, logical_path: &str, current: &str) -> Vec<Value> {
        self.config
            .language_list()
            .iter()
            .map(|code| {
                let url = format!("{}{}", self.config.prefix(code), logical_path);
                json!({
                    "code": code,
                    "label": crate::config::language_label(code),
                    "url": url,
                    "path": url,
                    "active": code == current,
                })
            })
            .collect()
    }

    fn nav_json(&self, base: &str, active: Option<&str>) -> Vec<Value> {
        self.nav_for(base, active, "")
    }

    fn nav_for(&self, base: &str, active: Option<&str>, prefix: &str) -> Vec<Value> {
        self.config
            .nav_routes()
            .map(|route| {
                let path = format!("{prefix}{}", route.path);
                json!({
                    "title": route.title.clone().unwrap_or_else(|| titleize(&route.controller)),
                    "path": path,
                    "path_plain": route.path,
                    "url": join_url(base, &path),
                    "active": Some(route.path.as_str()) == active,
                })
            })
            .collect()
    }

    fn item_json(&self, item: &Item, path: &str, lang: &str) -> Value {
        let mut data = item.data.clone();
        data.insert("slug".into(), json!(item.slug));
        // Site-relative url: templates pass it through `url()`.
        data.insert("url".into(), json!(path));
        data.entry("title")
            .or_insert_with(|| json!(titleize(&item.slug)));
        data.insert("summary".into(), json!(item.summary()));
        data.insert("translated".into(), json!(item.languages.contains(lang)));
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
        logical_path: &str,
        lang: &str,
        page_info: Option<&ListPage>,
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

        let empty: Vec<Item> = Vec::new();
        let selected: &[Item] = match page_info {
            Some(info) => &info.items,
            None => collection.map(|c| c.items.as_slice()).unwrap_or(&empty),
        };
        let items: Vec<Value> = match collection {
            Some(collection) => selected
                .iter()
                .map(|item| {
                    let path = collection.item_path(item);
                    self.item_json(item, &path, lang)
                })
                .collect(),
            None => Vec::new(),
        };

        let prefix = self.config.prefix(lang);
        let tags: Vec<Value> = match collection {
            Some(collection) if collection.model.tags.is_some() => {
                let tag_root = collection.model.tags.clone().unwrap_or_default();
                tag_groups(collection)
                    .into_iter()
                    .map(|(name, slug, entries)| {
                        json!({
                            "name": name,
                            "slug": slug,
                            "url": format!("{prefix}{tag_root}/{slug}"),
                            "count": entries.len(),
                        })
                    })
                    .collect()
            }
            _ => Vec::new(),
        };

        let pagination = match page_info {
            Some(info) => json!({
                "page": info.page,
                "count": info.page_count,
                "paths": info.page_urls,
                "prev": info.prev_url,
                "next": info.next_url,
            }),
            None => Value::Null,
        };
        let feed_url = if self.models.values().any(|model| model.feed) {
            format!("{prefix}/feed.xml")
        } else {
            String::new()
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
            "lang": lang,
            "content_lang": self.config.content_language,
            "translated": lang == self.config.content_language
                || item.is_some_and(|item| item.languages.contains(lang)),
            "languages": self.languages_json(logical_path, lang),
            "site": self.site_json(base, lang),
            "page": {
                "title": title,
                "description": description,
                "path": rendered_path,
                "path_plain": logical_path,
                "url": join_url(base, rendered_path),
            },
            "nav": self.nav_for(base, Some(route.path.as_str()), &self.config.prefix(lang)),
            "items": items,
            "item": item.map(|item| self.item_json(item, rendered_path, lang)).unwrap_or(Value::Null),
            "collection": collection_json.unwrap_or(Value::Null),
            "content_html": content_html,
            "pagination": pagination,
            "tags": tags,
            "tag": page_info.and_then(|info| info.tag.clone()),
            "feed_url": feed_url,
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

fn flatten_locale(prefix: &str, value: &toml::Value, out: &mut BTreeMap<String, String>) {
    match value {
        toml::Value::Table(table) => {
            for (key, child) in table {
                let next = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                flatten_locale(&next, child, out);
            }
        }
        toml::Value::String(text) => {
            out.insert(prefix.to_string(), text.clone());
        }
        other => {
            out.insert(prefix.to_string(), other.to_string());
        }
    }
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

/// Write a file only when its bytes differ, so `build` stays incremental.
fn write_if_changed(target: &Path, data: &[u8]) -> Result<bool> {
    if let Ok(existing) = std::fs::read(target) {
        if existing == data {
            return Ok(false);
        }
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(target, data)?;
    Ok(true)
}

/// Split `hello.en` into `("hello", "en")`. Only a known language code at the
/// end of the slug counts, so `release-1.2` keeps its dot.
fn split_entry_language(slug: &str, languages: &[String]) -> (String, String) {
    match slug.rsplit_once('.') {
        Some((head, tail)) if !head.is_empty() && languages.iter().any(|code| code == tail) => {
            (head.to_string(), tail.to_string())
        }
        _ => (slug.to_string(), String::new()),
    }
}

/// Slug of an entry: its path inside the content folder, without `.md`.
///
/// `content/posts/notes/hello.md` becomes `notes/hello`, so subfolders group
/// entries without a second collection.
fn entry_slug(path: &Path, directory: &Path) -> String {
    let relative = path.strip_prefix(directory).unwrap_or(path);
    relative
        .with_extension("")
        .to_string_lossy()
        .replace('\\', "/")
}

/// Lowercase text with Latin diacritics folded to ASCII: `Café` -> `cafe`.
///
/// The Python port keeps the same table in `ascii_fold`, so both ports build
/// the same tag urls.
fn ascii_fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars().flat_map(char::to_lowercase) {
        match ch {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => out.push('a'),
            'æ' => out.push_str("ae"),
            'ç' | 'ć' | 'č' => out.push('c'),
            'ď' | 'đ' => out.push('d'),
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => out.push('e'),
            'ğ' | 'ĝ' => out.push('g'),
            'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' => out.push('i'),
            'ł' => out.push('l'),
            'ñ' | 'ń' | 'ň' => out.push('n'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => out.push('o'),
            'œ' => out.push_str("oe"),
            'ř' => out.push('r'),
            'ś' | 'š' => out.push('s'),
            'ß' => out.push_str("ss"),
            'ť' => out.push('t'),
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => out.push('u'),
            'ý' | 'ÿ' => out.push('y'),
            'ź' | 'ž' | 'ż' => out.push('z'),
            other => out.push(other),
        }
    }
    out
}

/// Url-safe form of a tag: lowercase ASCII words joined by hyphens.
fn tag_slug(name: &str) -> String {
    let mut out = String::new();
    for ch in ascii_fold(name).chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "tag".to_string()
    } else {
        trimmed
    }
}

/// Tags of a collection in first-seen order: `(name, slug, entries)`.
fn tag_groups(collection: &Collection) -> Vec<(String, String, Vec<Item>)> {
    let mut order: Vec<String> = Vec::new();
    let mut grouped: BTreeMap<String, Vec<Item>> = BTreeMap::new();
    for item in &collection.items {
        for tag in item_tags(item) {
            if !grouped.contains_key(&tag) {
                order.push(tag.clone());
            }
            grouped.entry(tag).or_default().push(item.clone());
        }
    }

    let mut used: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for tag in order {
        let base = tag_slug(&tag);
        let mut candidate = base.clone();
        let mut number = 2;
        while used.contains(&candidate) {
            candidate = format!("{base}-{number}");
            number += 1;
        }
        used.insert(candidate.clone());
        let items = grouped.remove(&tag).unwrap_or_default();
        out.push((tag, candidate, items));
    }
    out
}

/// Front matter date as an RFC 3339 stamp, or a safe fallback.
fn feed_timestamp(date: Option<&str>) -> String {
    let fallback = "1970-01-01T00:00:00Z".to_string();
    let Some(date) = date else {
        return fallback;
    };
    let value = date.trim();
    if value.len() == 10 {
        return format!("{value}T00:00:00Z");
    }
    if value.contains('T') {
        return if value.ends_with('Z') {
            value.to_string()
        } else {
            format!("{value}Z")
        };
    }
    fallback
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
    fn languages_render_prefixed_pages_with_translations() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("config/locales")).unwrap();
        std::fs::create_dir_all(root.join("app/controllers")).unwrap();
        std::fs::create_dir_all(root.join("app/views")).unwrap();
        std::fs::write(
            root.join("config/routes.toml"),
            "title = \"T\"\nlanguages = [\"en\", \"pt\"]\ndefault_language = \"en\"\n\
             [[routes]]\npath = \"/\"\ncontroller = \"home\"\n",
        )
        .unwrap();
        std::fs::write(root.join("config/locales/en.toml"), "greet = \"Hello\"\n").unwrap();
        std::fs::write(root.join("config/locales/pt.toml"), "greet = \"Olá\"\n").unwrap();
        std::fs::write(
            root.join("app/controllers/home.toml"),
            "template = \"home.html\"\n",
        )
        .unwrap();
        std::fs::write(
            root.join("app/views/home.html"),
            "<html lang=\"{{ lang }}\">{{ t('greet') }}</html>",
        )
        .unwrap();

        let site = Site::load(root).unwrap();
        let report = site.build(None).unwrap();
        assert!(report.files.contains(&"pt/index.html".to_string()));
        let pt = std::fs::read_to_string(root.join("dist/pt/index.html")).unwrap();
        assert!(pt.contains("Olá"), "{pt}");
        assert!(pt.contains("lang=\"pt\""), "{pt}");
        let en = std::fs::read_to_string(root.join("dist/index.html")).unwrap();
        assert!(en.contains("Hello"), "{en}");
    }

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
    fn tag_slugs_fold_accents_like_the_python_port() {
        assert_eq!(tag_slug("Café"), "cafe");
        assert_eq!(tag_slug("Ação"), "acao");
        assert_eq!(tag_slug("São Paulo"), "sao-paulo");
        assert_eq!(tag_slug("Ström & Übung"), "strom-ubung");
        assert_eq!(tag_slug("日本語"), "tag");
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
