//! `rush init`, `rush generate page` and `rush generate collection`.
//!
//! The generated project is a plain directory tree; there is no database and no
//! hidden state. `init` writes the same files every time, so a scaffold can be
//! reviewed with `git diff`.

use crate::config::titleize;
use crate::{Error, Result};
use std::path::Path;

pub struct ScaffoldFile {
    pub path: &'static str,
    pub content: &'static str,
}

macro_rules! file {
    ($path:literal) => {
        ScaffoldFile {
            path: $path,
            content: include_str!(concat!("../scaffold/", $path)),
        }
    };
}

/// Every file written by `rush init`.
pub const FILES: &[ScaffoldFile] = &[
    file!("config/routes.toml"),
    file!("app/controllers/home.toml"),
    file!("app/controllers/about.toml"),
    file!("app/controllers/posts_index.toml"),
    file!("app/controllers/posts_show.toml"),
    file!("app/models/posts.toml"),
    file!("app/views/layouts/application.html"),
    file!("app/views/partials/nav.html"),
    file!("app/views/partials/footer.html"),
    file!("app/views/pages/home.html"),
    file!("app/views/pages/about.html"),
    file!("app/views/pages/posts.html"),
    file!("app/views/pages/posts_show.html"),
    file!("app/views/pages/404.html"),
    file!("content/posts/welcome.md"),
    file!("content/posts/base-url-and-you.md"),
    file!("content/pages/about.md"),
    file!("public/assets/style.css"),
    file!("public/assets/app.js"),
    file!(".github/workflows/deploy.yml"),
    file!(".gitlab-ci.yml"),
    file!(".gitignore"),
    file!("README.md"),
];

/// Create a new site in `parent/name`.
pub fn init(parent: &Path, name: &str, force: bool) -> Result<Vec<String>> {
    validate_name(name)?;
    let root = parent.join(name);
    if root.exists() && !force {
        let empty = std::fs::read_dir(&root)?.next().is_none();
        if !empty {
            return Err(Error::msg(format!(
                "`{}` already exists and is not empty (use --force to write into it)",
                root.display()
            )));
        }
    }
    let title = titleize(name);
    let mut created = Vec::new();
    for scaffold in FILES {
        let target = root.join(scaffold.path);
        if target.exists() && !force {
            continue;
        }
        if let Some(dir) = target.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let content = scaffold
            .content
            .replace("__SITE_NAME__", name)
            .replace("__SITE_TITLE__", &title);
        std::fs::write(&target, content)?;
        created.push(scaffold.path.to_string());
    }
    std::fs::create_dir_all(root.join("dist"))?;
    created.sort();
    Ok(created)
}

/// `generate page about` -> controller + view + route.
pub fn generate_page(root: &Path, name: &str, force: bool) -> Result<Vec<String>> {
    validate_name(name)?;
    require_site(root)?;
    let controller = root.join("app/controllers").join(format!("{name}.toml"));
    let view = root.join("app/views/pages").join(format!("{name}.html"));
    for path in [&controller, &view] {
        if path.exists() && !force {
            return Err(Error::msg(format!(
                "`{}` already exists (use --force to overwrite)",
                path.display()
            )));
        }
    }
    let title = titleize(name);
    write_file(
        &controller,
        &format!(
            "# Controller for the route `/{name}`.\n\
             # `template` is relative to `app/views/`.\n\
             template = \"pages/{name}.html\"\n"
        ),
    )?;
    write_file(
        &view,
        &PAGE_VIEW
            .replace("__TITLE__", &title)
            .replace("__NAME__", name),
    )?;
    append_route(root, &format!("/{name}"), name, &title, true)?;

    Ok(vec![
        format!("app/controllers/{name}.toml"),
        format!("app/views/pages/{name}.html"),
        "config/routes.toml".to_string(),
    ])
}

/// `generate collection notes` -> model, entries, index/show views, controllers, routes.
pub fn generate_collection(root: &Path, name: &str, force: bool) -> Result<Vec<String>> {
    validate_name(name)?;
    require_site(root)?;
    let title = titleize(name);
    let targets = [
        root.join("app/models").join(format!("{name}.toml")),
        root.join("app/controllers")
            .join(format!("{name}_index.toml")),
        root.join("app/controllers")
            .join(format!("{name}_show.toml")),
        root.join("app/views/pages").join(format!("{name}.html")),
        root.join("app/views/pages")
            .join(format!("{name}_show.html")),
        root.join("content")
            .join(name)
            .join(format!("first-{name}.md")),
    ];
    for path in &targets {
        if path.exists() && !force {
            return Err(Error::msg(format!(
                "`{}` already exists (use --force to overwrite)",
                path.display()
            )));
        }
    }

    write_file(
        &targets[0],
        &format!(
            "# Collection model `{name}`.\n\
             # Entries: content/{name}/*.md (Markdown with YAML front matter).\n\
             \n\
             source = \"content/{name}\"\n\
             route = \"/{name}/:slug\"\n\
             sort_by = \"date\"\n\
             order = \"desc\"\n\
             title = \"{title}\"\n"
        ),
    )?;
    write_file(
        &targets[1],
        &format!(
            "# Lists every entry of the `{name}` collection.\n\
             template = \"pages/{name}.html\"\n\
             collection = \"{name}\"\n"
        ),
    )?;
    write_file(
        &targets[2],
        &format!(
            "# Renders one entry of the `{name}` collection: /{name}/:slug\n\
             template = \"pages/{name}_show.html\"\n\
             collection = \"{name}\"\n"
        ),
    )?;
    write_file(
        &targets[3],
        &COLLECTION_INDEX
            .replace("__TITLE__", &title)
            .replace("__NAME__", name),
    )?;
    write_file(&targets[4], COLLECTION_SHOW)?;
    write_file(
        &targets[5],
        &format!(
            "---\n\
             title: \"First {title} entry\"\n\
             date: \"2026-01-01\"\n\
             summary: \"Replace this entry with your own content.\"\n\
             ---\n\
             \n\
             This file lives in `content/{name}/`. The file name becomes the url:\n\
             `/{name}/first-{name}`.\n\
             \n\
             Add front matter keys and use them in `app/views/pages/{name}_show.html`.\n"
        ),
    )?;

    append_route(
        root,
        &format!("/{name}"),
        &format!("{name}_index"),
        &title,
        true,
    )?;
    append_route(
        root,
        &format!("/{name}/:slug"),
        &format!("{name}_show"),
        &title,
        false,
    )?;

    let mut created: Vec<String> = targets
        .iter()
        .map(|path| {
            path.strip_prefix(root)
                .unwrap_or(path)
                .to_string_lossy()
                .to_string()
        })
        .collect();
    created.push("config/routes.toml".to_string());
    Ok(created)
}

/// Append a `[[routes]]` block unless the path is already routed.
pub fn append_route(
    root: &Path,
    path: &str,
    controller: &str,
    title: &str,
    nav: bool,
) -> Result<bool> {
    let routes_path = root.join("config/routes.toml");
    let text = std::fs::read_to_string(&routes_path)?;
    let config: crate::config::SiteConfig =
        toml::from_str(&text).map_err(|e| Error::msg(format!("config/routes.toml: {e}")))?;
    if config.routes.iter().any(|route| route.path == path) {
        return Ok(false);
    }
    let escaped = title.replace('"', "\\\"");
    let block = format!(
        "\n[[routes]]\npath = \"{path}\"\ncontroller = \"{controller}\"\ntitle = \"{escaped}\"\nnav = {nav}\n"
    );
    let mut updated = text;
    if !updated.ends_with('\n') {
        updated.push('\n');
    }
    updated.push_str(&block);
    std::fs::write(&routes_path, updated)?;
    Ok(true)
}

/// File names and route segments allowed for generated code.
pub fn validate_name(name: &str) -> Result<()> {
    let valid = !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
        && name
            .chars()
            .next()
            .map(|ch| ch.is_ascii_alphabetic() || ch == '_')
            .unwrap_or(false);
    if valid {
        Ok(())
    } else {
        Err(Error::msg(format!(
            "invalid name `{name}`: use letters, digits, `-` or `_`, starting with a letter"
        )))
    }
}

fn require_site(root: &Path) -> Result<()> {
    if root.join("config/routes.toml").is_file() {
        return Ok(());
    }
    Err(Error::msg(
        "this directory is not a Rush site (no config/routes.toml). Run `rush init <name>` first.",
    ))
}

fn write_file(path: &Path, content: &str) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, content)?;
    Ok(())
}

const PAGE_VIEW: &str = "{% extends \"layouts/application.html\" %}\n\n\
{% block content %}\n\
  <h1>__TITLE__</h1>\n\
  <p>Generated by <code>rush generate page</code>. Edit it in\n\
  <code>app/views/pages/__NAME__.html</code>.</p>\n\
{% endblock %}\n";

const COLLECTION_INDEX: &str = "{% extends \"layouts/application.html\" %}\n\n\
{% block content %}\n\
  <h1>{{ collection.title }}</h1>\n\
  <ul class=\"post-list\">\n\
    {% for entry in items %}\n\
    <li>\n\
      <a href=\"{{ url(entry.url) }}\">{{ entry.title }}</a>\n\
      {% if entry.date %}<time>{{ entry.date }}</time>{% endif %}\n\
    </li>\n\
    {% else %}\n\
    <li>No entries yet. Add Markdown files to <code>content/__NAME__/</code>.</li>\n\
    {% endfor %}\n\
  </ul>\n\
{% endblock %}\n";

const COLLECTION_SHOW: &str = "{% extends \"layouts/application.html\" %}\n\n\
{% block content %}\n\
  <article>\n\
    <h1>{{ item.title }}</h1>\n\
    {% if item.date %}<p class=\"meta\"><time>{{ item.date }}</time></p>{% endif %}\n\
    <div class=\"prose\">{{ content_html | safe }}</div>\n\
  </article>\n\
{% endblock %}\n";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_validated() {
        assert!(validate_name("about").is_ok());
        assert!(validate_name("contact-us").is_ok());
        assert!(validate_name("notes_2026").is_ok());
        assert!(validate_name("../etc").is_err());
        assert!(validate_name("a b").is_err());
        assert!(validate_name("").is_err());
    }
}
