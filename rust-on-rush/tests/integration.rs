//! End-to-end tests: `rush init`, `url()` resolution and `rush build`.

use rush::site::Site;
use rush::{join_url, scaffold};
use std::fs;
use std::path::Path;
use tempfile::TempDir;

fn new_site(name: &str) -> (TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    scaffold::init(dir.path(), name, false).unwrap();
    let root = dir.path().join(name);
    (dir, root)
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

#[test]
fn init_creates_the_full_convention_layout() {
    let (dir, root) = new_site("demo-site");

    for path in [
        "config/routes.toml",
        "app/controllers/home.toml",
        "app/controllers/posts_show.toml",
        "app/models/posts.toml",
        "app/views/layouts/application.html",
        "app/views/partials/nav.html",
        "app/views/pages/home.html",
        "app/views/pages/about.html",
        "app/views/pages/posts.html",
        "app/views/pages/posts_show.html",
        "content/posts/welcome.md",
        "public/assets/style.css",
        "dist",
        ".github/workflows/deploy.yml",
        ".gitlab-ci.yml",
        ".gitignore",
        "README.md",
    ] {
        assert!(root.join(path).exists(), "init did not create `{path}`");
    }

    let routes = read(&root.join("config/routes.toml"));
    assert!(routes.contains("title = \"Demo Site\""), "{routes}");
    assert!(routes.contains("base_url = \"/\""));
    assert!(routes.contains("path = \"/posts/:slug\""));

    // Refuses to write into a non-empty directory without --force.
    assert!(scaffold::init(dir.path(), "demo-site", false).is_err());
    // --force writes again without error.
    scaffold::init(dir.path(), "demo-site", true).unwrap();
}

#[test]
fn url_helper_resolves_root_and_subpath() {
    assert_eq!(join_url("/", "/assets/style.css"), "/assets/style.css");
    assert_eq!(
        join_url("/meu-repo", "/assets/style.css"),
        "/meu-repo/assets/style.css"
    );
    assert_eq!(join_url("/meu-repo", "/about"), "/meu-repo/about");
    assert_eq!(join_url("/meu-repo/", "/"), "/meu-repo/");
    assert_eq!(
        join_url("/meu-repo", "/posts/welcome"),
        "/meu-repo/posts/welcome"
    );
    assert_eq!(
        join_url("/meu-repo", "https://example.com"),
        "https://example.com"
    );

    // The same helper is wired into templates.
    let (_dir, root) = new_site("urls");
    let site = Site::load(&root).unwrap();
    site.build(Some("/meu-repo")).unwrap();
    let home = read(&root.join("dist/index.html"));
    assert!(
        home.contains("href=\"/meu-repo/assets/style.css\""),
        "{home}"
    );
    assert!(home.contains("href=\"/meu-repo/about\""), "{home}");
    assert!(home.contains("href=\"/meu-repo/posts/welcome\""), "{home}");
    assert!(!home.contains("href=\"/assets/style.css\""), "{home}");
}

#[test]
fn build_exports_clean_urls_assets_and_404() {
    let (_dir, root) = new_site("demo");
    let site = Site::load(&root).unwrap();
    let report = site.build(None).unwrap();
    assert!(
        report.warnings.is_empty(),
        "warnings: {:?}",
        report.warnings
    );
    assert_eq!(report.base_url, "/");

    for path in [
        "dist/index.html",
        "dist/about/index.html",
        "dist/posts/index.html",
        "dist/posts/welcome/index.html",
        "dist/posts/base-url-and-you/index.html",
        "dist/404.html",
        "dist/.nojekyll",
        "dist/assets/style.css",
        "dist/assets/app.js",
    ] {
        assert!(root.join(path).is_file(), "build did not write `{path}`");
    }

    let home = read(&root.join("dist/index.html"));
    assert!(home.contains("<title>Home · Demo</title>"), "{home}");
    assert!(home.contains("href=\"/posts/welcome\""), "{home}");

    let post = read(&root.join("dist/posts/welcome/index.html"));
    assert!(post.contains("<h1>Welcome to Demo</h1>"), "{post}");
    assert!(post.contains("The file name becomes the url"), "{post}");
    assert!(
        post.contains("<h2>What you get</h2>"),
        "markdown is not rendered: {post}"
    );

    let not_found = read(&root.join("dist/404.html"));
    assert!(not_found.contains("Page not found"), "{not_found}");
}

#[test]
fn build_replaces_dist_and_drops_removed_content() {
    let (_dir, root) = new_site("site");
    let site = Site::load(&root).unwrap();
    site.build(None).unwrap();

    // Remove an entry and leave an old file behind, then build again.
    fs::remove_file(root.join("content/posts/base-url-and-you.md")).unwrap();
    fs::write(root.join("dist/stale.html"), "old").unwrap();
    site.build(None).unwrap();

    assert!(
        !root.join("dist/stale.html").exists(),
        "stale file survived"
    );
    assert!(
        !root.join("dist/posts/base-url-and-you").exists(),
        "removed entry survived"
    );
    assert!(root.join("dist/posts/welcome/index.html").is_file());
}

#[test]
fn draft_entries_are_skipped_by_build_but_previewed() {
    let (_dir, root) = new_site("drafts");
    fs::write(
        root.join("content/posts/secret.md"),
        "---\ntitle: \"Secret\"\ndate: \"2026-02-01\"\ndraft: true\n---\n\nNot yet.\n",
    )
    .unwrap();

    let site = Site::load(&root).unwrap();
    let report = site.build(None).unwrap();
    assert!(
        !root.join("dist/posts/secret").exists(),
        "a draft was exported"
    );
    assert!(
        report.warnings.iter().any(|w| w.contains("draft")),
        "no warning: {:?}",
        report.warnings
    );

    let page = site.render_page("/posts/secret", "/").unwrap();
    let page = page.expect("draft route should render in serve");
    assert!(page.html.contains("Not yet."), "{}", page.html);
}

#[test]
fn url_config_writes_sitemap_and_robots() {
    let (_dir, root) = new_site("seo");
    let routes_path = root.join("config/routes.toml");
    let routes = read(&routes_path);
    fs::write(
        &routes_path,
        format!("url = \"https://example.com/site/\"\n{routes}"),
    )
    .unwrap();

    let site = Site::load(&root).unwrap();
    let report = site.build(None).unwrap();
    assert!(report.files.iter().any(|f| f == "sitemap.xml"));
    assert!(report.files.iter().any(|f| f == "robots.txt"));

    let sitemap = read(&root.join("dist/sitemap.xml"));
    assert!(
        sitemap.contains("<loc>https://example.com/site/</loc>"),
        "{sitemap}"
    );
    assert!(
        sitemap.contains("https://example.com/site/posts/welcome</loc>"),
        "{sitemap}"
    );

    let robots = read(&root.join("dist/robots.txt"));
    assert!(
        robots.contains("Sitemap: https://example.com/site/sitemap.xml"),
        "{robots}"
    );
}

#[test]
fn generate_page_creates_controller_view_and_route() {
    let (_dir, root) = new_site("site");
    let files = scaffold::generate_page(&root, "contact", false).unwrap();
    assert!(files.iter().any(|f| f == "app/controllers/contact.toml"));
    assert!(root.join("app/controllers/contact.toml").is_file());
    assert!(root.join("app/views/pages/contact.html").is_file());

    let routes = read(&root.join("config/routes.toml"));
    assert!(routes.contains("path = \"/contact\""), "{routes}");
    assert!(routes.contains("controller = \"contact\""), "{routes}");
    assert!(routes.contains("title = \"Contact\""), "{routes}");

    // Running it twice fails without --force.
    assert!(scaffold::generate_page(&root, "contact", false).is_err());

    let site = Site::load(&root).unwrap();
    site.build(None).unwrap();
    assert!(root.join("dist/contact/index.html").is_file());
    let page = read(&root.join("dist/contact/index.html"));
    assert!(page.contains("<h1>Contact</h1>"), "{page}");
}

#[test]
fn generate_collection_creates_model_content_and_routes() {
    let (_dir, root) = new_site("site");
    scaffold::generate_collection(&root, "notes", false).unwrap();

    for path in [
        "app/models/notes.toml",
        "app/controllers/notes_index.toml",
        "app/controllers/notes_show.toml",
        "app/views/pages/notes.html",
        "app/views/pages/notes_show.html",
        "content/notes/first-notes.md",
    ] {
        assert!(root.join(path).is_file(), "missing `{path}`");
    }

    let site = Site::load(&root).unwrap();
    let report = site.build(None).unwrap();
    assert!(
        report.warnings.is_empty(),
        "warnings: {:?}",
        report.warnings
    );
    assert!(root.join("dist/notes/index.html").is_file());
    assert!(root.join("dist/notes/first-notes/index.html").is_file());

    let index = read(&root.join("dist/notes/index.html"));
    assert!(index.contains("href=\"/notes/first-notes\""), "{index}");
}

#[test]
fn dynamic_only_routes_warn_and_are_not_exported() {
    let (_dir, root) = new_site("site");
    fs::write(
        root.join("app/controllers/search.toml"),
        "template = \"pages/posts.html\"\ncollection = \"posts\"\ndynamic_only = true\n",
    )
    .unwrap();
    scaffold::append_route(&root, "/search", "search", "Search", false).unwrap();

    let site = Site::load(&root).unwrap();
    let report = site.build(None).unwrap();
    assert!(!root.join("dist/search/index.html").exists());
    assert!(
        report.warnings.iter().any(|w| w.contains("dynamic_only")),
        "no warning: {:?}",
        report.warnings
    );
}

#[test]
fn parameter_route_without_collection_is_reported() {
    let (_dir, root) = new_site("site");
    fs::write(
        root.join("app/controllers/broken.toml"),
        "template = \"pages/about.html\"\ncontent = \"content/pages/about.md\"\n",
    )
    .unwrap();
    scaffold::append_route(&root, "/broken/:slug", "broken", "Broken", false).unwrap();

    let site = Site::load(&root).unwrap();
    let report = site.build(None).unwrap();
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.contains("cannot be exported statically")),
        "no warning: {:?}",
        report.warnings
    );
}

fn add_posts(root: &Path, count: usize) {
    for number in 0..count {
        fs::write(
            root.join(format!("content/posts/post-{number}.md")),
            format!(
                "---\ntitle: \"Post {number}\"\ndate: \"2026-03-0{}\"\ntags: [rust, web]\n---\n\nBody {number}.\n",
                number + 1
            ),
        )
        .unwrap();
    }
}

#[test]
fn pagination_splits_a_list_into_pages() {
    let (_dir, root) = new_site("paged");
    fs::remove_file(root.join("content/posts/welcome.md")).unwrap();
    add_posts(&root, 3);
    let model = root.join("app/models/posts.toml");
    fs::write(&model, format!("{}per_page = 2\n", read(&model))).unwrap();
    fs::write(
        root.join("app/views/pages/posts.html"),
        "<html><body>page {{ pagination.page }}/{{ pagination.count }} \
         {% for post in items %}{{ post.title }} {% endfor %}\
         {% if pagination.next %}<a href=\"{{ url(pagination.next) }}\">next</a>{% endif %}</body></html>",
    )
    .unwrap();

    let report = Site::load(&root).unwrap().build(None).unwrap();
    assert!(report
        .files
        .contains(&"posts/page/2/index.html".to_string()));
    let first = read(&root.join("dist/posts/index.html"));
    let second = read(&root.join("dist/posts/page/2/index.html"));
    assert!(first.contains("page 1/2"), "{first}");
    assert!(second.contains("page 2/2"), "{second}");
    assert!(!first.contains("Post 0"), "{first}");
    assert!(second.contains("Post 0"), "{second}");
    assert!(first.contains("/posts/page/2"), "{first}");
}

#[test]
fn tag_index_and_tag_pages_are_generated() {
    let (_dir, root) = new_site("tags");
    add_posts(&root, 1);
    let model = root.join("app/models/posts.toml");
    fs::write(&model, format!("{}tags = \"/tags\"\n", read(&model))).unwrap();
    fs::write(
        root.join("app/views/pages/tags.html"),
        "<html><body>{% for tag in tags %}{{ tag.name }}:{{ tag.count }}{% endfor %}</body></html>",
    )
    .unwrap();
    fs::write(
        root.join("app/views/pages/tag.html"),
        "<html><body>{{ tag }}{% for post in items %}{{ post.title }}{% endfor %}</body></html>",
    )
    .unwrap();

    let report = Site::load(&root).unwrap().build(None).unwrap();
    assert!(report.files.contains(&"tags/index.html".to_string()));
    assert!(report.files.contains(&"tags/rust/index.html".to_string()));
    let index = read(&root.join("dist/tags/index.html"));
    assert!(index.contains("rust:1"), "{index}");
    let page = read(&root.join("dist/tags/rust/index.html"));
    assert!(page.contains("rust") && page.contains("Post 0"), "{page}");
}

#[test]
fn slugs_follow_folders_and_front_matter() {
    let (_dir, root) = new_site("slugs");
    fs::create_dir_all(root.join("content/posts/notes")).unwrap();
    fs::write(
        root.join("content/posts/notes/hello.md"),
        "---\ntitle: \"Hello\"\ndate: \"2026-04-01\"\n---\n\nHi.\n",
    )
    .unwrap();
    fs::write(
        root.join("content/posts/renamed.md"),
        "---\ntitle: \"Renamed\"\nslug: \"custom\"\ndate: \"2026-04-02\"\n---\n\nHi.\n",
    )
    .unwrap();

    Site::load(&root).unwrap().build(None).unwrap();
    assert!(root.join("dist/posts/notes/hello/index.html").is_file());
    assert!(root.join("dist/posts/custom/index.html").is_file());
    assert!(!root.join("dist/posts/renamed").exists());
}

#[test]
fn feed_uses_absolute_links() {
    let (_dir, root) = new_site("feed");
    add_posts(&root, 1);
    let model = root.join("app/models/posts.toml");
    fs::write(&model, format!("{}feed = true\n", read(&model))).unwrap();
    let routes = root.join("config/routes.toml");
    fs::write(
        &routes,
        format!("url = \"https://example.com/site\"\n{}", read(&routes)),
    )
    .unwrap();

    let report = Site::load(&root).unwrap().build(None).unwrap();
    assert!(report.files.contains(&"feed.xml".to_string()));
    let feed = read(&root.join("dist/feed.xml"));
    assert!(feed.contains("<feed"), "{feed}");
    assert!(
        feed.contains("https://example.com/site/posts/post-0"),
        "{feed}"
    );
}

#[test]
fn build_reuses_unchanged_files_and_drops_stale_ones() {
    let (_dir, root) = new_site("incremental");
    Site::load(&root).unwrap().build(None).unwrap();
    let stale = root.join("dist/old-page/index.html");
    fs::create_dir_all(stale.parent().unwrap()).unwrap();
    fs::write(&stale, "old").unwrap();
    let keep = root.join("dist/about/index.html");
    let before = fs::metadata(&keep).unwrap().modified().unwrap();

    let report = Site::load(&root).unwrap().build(None).unwrap();
    assert!(!stale.exists(), "a stale file survived the build");
    assert_eq!(
        fs::metadata(&keep).unwrap().modified().unwrap(),
        before,
        "an unchanged page was rewritten"
    );
    assert!(report.files.contains(&"about/index.html".to_string()));
}

#[test]
fn entries_render_in_their_own_language() {
    let (_dir, root) = new_site("i18n");
    let routes = root.join("config/routes.toml");
    fs::write(
        &routes,
        format!(
            "languages = [\"en\", \"pt\"]\ndefault_language = \"en\"\ncontent_language = \"en\"\n{}",
            read(&routes)
        ),
    )
    .unwrap();
    fs::write(
        root.join("content/posts/hello.md"),
        "---\ntitle: \"Hello\"\ndate: \"2026-05-01\"\n---\n\nEnglish body.\n",
    )
    .unwrap();
    fs::write(
        root.join("content/posts/hello.pt.md"),
        "---\ntitle: \"Olá\"\ndate: \"2026-05-01\"\n---\n\nCorpo em português.\n",
    )
    .unwrap();
    fs::write(
        root.join("content/posts/plain.md"),
        "---\ntitle: \"Plain\"\ndate: \"2026-05-02\"\n---\n\nBase body.\n",
    )
    .unwrap();
    fs::write(
        root.join("content/posts/plain.de.md"),
        "---\ntitle: \"Schlicht\"\ndate: \"2026-05-02\"\n---\n\nDeutscher Text.\n",
    )
    .unwrap();

    let report = Site::load(&root).unwrap().build(None).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let en = read(&root.join("dist/posts/hello/index.html"));
    let pt = read(&root.join("dist/pt/posts/hello/index.html"));
    assert!(en.contains("English body.") && !en.contains("Olá"), "{en}");
    assert!(
        pt.contains("Corpo em português.") && !pt.contains("Hello"),
        "{pt}"
    );
    let fallback = read(&root.join("dist/pt/posts/plain/index.html"));
    assert!(
        fallback.contains("Base body.") && !fallback.contains("Deutscher Text."),
        "{fallback}"
    );
}
